use crate::domain::{
    CaseSensitivity, ContentDigest, CoreError, ErrorCode, ExtractedMetadata,
    MissingMetadataPolicy, NaiveTimestampPolicy, TargetNamingPolicy, UnicodeNormalizationPolicy,
};
use crate::metadata::resolve_timestamp_in_calendar_zone;
use crate::persistence::FileTypeMappingRecord;
use crate::platform::{validate_relative_logical_path, RESERVED_INTERNAL_NAMESPACE};
use chrono::Datelike;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

pub const CURRENT_ROUTING_TEMPLATE_VERSION: u32 = 2;
const MAX_TEMPLATE_LENGTH: usize = 512;
const MAX_CONTEXT_COMPONENT_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct RoutingRule {
    pub template_version: u32,
    /// Example: `"{category}/{yyyy}-{mm}/{filename}"`
    pub template: String,
    /// Primary timestamp field name, e.g. `"exif.capture_time"`
    pub primary_timestamp_field: String,
    /// Secondary fallback timestamp fields in priority order, e.g. `["media.creation_time", "fs.mtime"]`
    pub fallback_timestamp_fields: Vec<String>,
    pub naive_timestamp_policy: NaiveTimestampPolicy,
    /// IANA timezone name for calendar component formatting, e.g. `"UTC"` or `"Europe/Berlin"`
    pub calendar_timezone: String,
    pub missing_metadata_policy: MissingMetadataPolicy,
    /// Optional extension-to-category overrides (lowercase extension without dot -> category name)
    pub category_overrides: BTreeMap<String, String>,
}

impl Default for RoutingRule {
    fn default() -> Self {
        Self {
            template_version: CURRENT_ROUTING_TEMPLATE_VERSION,
            template: "{rel_dir}/{filename}".to_string(),
            primary_timestamp_field: "exif.capture_time".to_string(),
            fallback_timestamp_fields: vec![
                "media.creation_time".to_string(),
                "fs.mtime".to_string(),
                "fs.created".to_string(),
            ],
            naive_timestamp_policy: NaiveTimestampPolicy::AssumeUtc,
            calendar_timezone: "UTC".to_string(),
            missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                "UNSORTED/{rel_dir}/{filename}".to_string(),
            ),
            category_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RoutingDecision {
    Routed {
        routed_relative_path: String,
        used_fallback: bool,
        selected_timestamp_field: Option<String>,
        explanation: String,
    },
    Deferred {
        reason: String,
    },
    Rejected {
        reason: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct RoutingContext<'a> {
    pub peer_name: Option<&'a str>,
    pub peer_id: Option<&'a str>,
    pub sync_name: Option<&'a str>,
    pub sync_id: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct RoutingInput<'a> {
    pub source_relative_path: &'a str,
    pub content_digest: &'a ContentDigest,
    pub metadata: &'a ExtractedMetadata,
    pub stable_entry_disambiguator: Option<&'a str>,
    pub context: RoutingContext<'a>,
    pub file_type_mappings: &'a [FileTypeMappingRecord],
}

/// Validates a routing rule and its template syntax without evaluating an entry.
pub fn validate_routing_rule(rule: &RoutingRule) -> Result<(), CoreError> {
    if rule.template_version != 1 && rule.template_version != CURRENT_ROUTING_TEMPLATE_VERSION {
        return Err(CoreError::new(
            ErrorCode::UnsupportedCapability,
            format!("Unsupported routing template version: {}", rule.template_version),
        ));
    }
    let _: chrono_tz::Tz = rule.calendar_timezone.parse().map_err(|_| {
        CoreError::new(
            ErrorCode::ValidationError,
            format!("Invalid calendar timezone: {}", rule.calendar_timezone),
        )
    })?;
    if let NaiveTimestampPolicy::AssumeTimezone(ref tz) = rule.naive_timestamp_policy {
        let _: chrono_tz::Tz = tz.parse().map_err(|_| {
            CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid naive assumed timezone: {tz}"),
            )
        })?;
    }
    validate_template_syntax(&rule.template)?;
    if let MissingMetadataPolicy::RouteToFallbackDir(ref fb_tpl) = rule.missing_metadata_policy {
        validate_template_syntax(fb_tpl)?;
    }
    Ok(())
}

pub fn validate_template_syntax(template: &str) -> Result<(), CoreError> {
    if template.is_empty() || template.len() > MAX_TEMPLATE_LENGTH {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Template must be non-empty and within 512 bytes",
        ));
    }
    if template.starts_with('/') || template.starts_with('\\') || template.contains('\\') {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Template must produce a relative path with '/' separators",
        ));
    }
    if template.contains("..") || template.contains('$') || template.contains('`') {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Template contains forbidden traversal or shell tokens",
        ));
    }

    let tokens = parse_template_tokens(template)?;
    if tokens.is_empty() {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Template produced no tokens",
        ));
    }
    Ok(())
}

/// Returns `true` if the routing rule's primary template, category overrides, or fallback dir
/// references the `{peer_name}` placeholder (ADR-0006 D3).
pub fn routing_rule_uses_peer_name(rule: &RoutingRule) -> bool {
    let uses = |tpl: &str| {
        parse_template_tokens(tpl)
            .map(|tokens| {
                tokens
                    .iter()
                    .any(|t| matches!(t, TemplateToken::Placeholder(PlaceholderKind::PeerName)))
            })
            .unwrap_or(false)
    };
    if uses(&rule.template) {
        return true;
    }
    if rule.category_overrides.values().any(|t| uses(t)) {
        return true;
    }
    if let MissingMetadataPolicy::RouteToFallbackDir(ref fallback) = rule.missing_metadata_policy {
        if uses(fallback) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateToken {
    Literal(String),
    Placeholder(PlaceholderKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaceholderKind {
    Filename,
    Stem,
    Ext,
    RelDir,
    Category,
    Yyyy,
    Mm,
    Dd,
    YyyyMm,
    YyyyMmDd,
    Digest8,
    PeerName,
    PeerId,
    SyncName,
    SyncId,
}

impl PlaceholderKind {
    fn requires_timestamp(&self) -> bool {
        matches!(
            self,
            Self::Yyyy | Self::Mm | Self::Dd | Self::YyyyMm | Self::YyyyMmDd
        )
    }
}

fn parse_template_tokens(template: &str) -> Result<Vec<TemplateToken>, CoreError> {
    let mut tokens = Vec::new();
    let mut literal = String::new();
    let mut chars = template.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '{' {
            if !literal.is_empty() {
                tokens.push(TemplateToken::Literal(std::mem::take(&mut literal)));
            }
            let mut name = String::new();
            let mut closed = false;
            for nc in chars.by_ref() {
                if nc == '}' {
                    closed = true;
                    break;
                }
                name.push(nc);
            }
            if !closed {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Unclosed '{' in routing template",
                ));
            }
            let kind = match name.as_str() {
                "filename" => PlaceholderKind::Filename,
                "stem" => PlaceholderKind::Stem,
                "ext" => PlaceholderKind::Ext,
                "rel_dir" => PlaceholderKind::RelDir,
                "category" => PlaceholderKind::Category,
                "yyyy" => PlaceholderKind::Yyyy,
                "mm" => PlaceholderKind::Mm,
                "dd" => PlaceholderKind::Dd,
                "yyyy_mm" => PlaceholderKind::YyyyMm,
                "yyyy_mm_dd" => PlaceholderKind::YyyyMmDd,
                "digest8" => PlaceholderKind::Digest8,
                "peer_name" => PlaceholderKind::PeerName,
                "peer_id" => PlaceholderKind::PeerId,
                "sync_name" => PlaceholderKind::SyncName,
                "sync_id" => PlaceholderKind::SyncId,
                other => {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Unsupported routing template placeholder: {{{other}}}"),
                    ))
                }
            };
            tokens.push(TemplateToken::Placeholder(kind));
        } else if c == '}' {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Unmatched '}' in routing template",
            ));
        } else {
            literal.push(c);
        }
    }
    if !literal.is_empty() {
        tokens.push(TemplateToken::Literal(literal));
    }
    Ok(tokens)
}

/// Evaluates routing for an entry and validates the resulting path against the target naming policy (Section 9).
pub fn evaluate_routing(
    rule: &RoutingRule,
    naming_policy: &TargetNamingPolicy,
    input: &RoutingInput<'_>,
) -> Result<RoutingDecision, CoreError> {
    validate_routing_rule(rule)?;
    validate_relative_logical_path(input.source_relative_path)?;

    let (rel_dir, file_name) = match input.source_relative_path.rsplit_once('/') {
        Some((dir, name)) => (dir, name),
        None => ("", input.source_relative_path),
    };
    let (stem, ext) = split_stem_and_ext(file_name);
    let category = classify_category(
        ext,
        input.metadata,
        &rule.category_overrides,
        input.file_type_mappings,
    );
    let peer_id_short = short_stable_id(input.context.peer_id, "peer");
    let sync_id_short = short_stable_id(input.context.sync_id, "sync");
    let peer_name_safe =
        sanitize_context_component(input.context.peer_name, &peer_id_short);
    let sync_name_safe =
        sanitize_context_component(input.context.sync_name, &sync_id_short);

    let tokens = parse_template_tokens(&rule.template)?;
    let needs_ts = tokens.iter().any(|t| match t {
        TemplateToken::Placeholder(p) => p.requires_timestamp(),
        TemplateToken::Literal(_) => false,
    });

    // Attempt to resolve primary and fallback timestamp fields
    let (resolved_dt, selected_field, used_field_fallback) =
        resolve_best_timestamp(rule, input.metadata)?;

    if needs_ts && resolved_dt.is_none() {
        match &rule.missing_metadata_policy {
            MissingMetadataPolicy::DeferWithReason(reason) => {
                return Ok(RoutingDecision::Deferred {
                    reason: format!("Deferred due to missing timestamp metadata: {reason}"),
                });
            }
            MissingMetadataPolicy::RejectWithReason(reason) => {
                return Ok(RoutingDecision::Rejected {
                    reason: format!("Rejected due to missing timestamp metadata: {reason}"),
                });
            }
            MissingMetadataPolicy::RouteToFallbackDir(fallback_template) => {
                let fb_tokens = parse_template_tokens(fallback_template)?;
                let raw_path = render_tokens(
                    &fb_tokens,
                    file_name,
                    stem,
                    ext,
                    rel_dir,
                    &category,
                    None,
                    input.content_digest,
                    &peer_name_safe,
                    &peer_id_short,
                    &sync_name_safe,
                    &sync_id_short,
                )?;
                let normalized = normalize_and_validate_target_path(&raw_path, naming_policy)?;
                return Ok(RoutingDecision::Routed {
                    routed_relative_path: normalized,
                    used_fallback: true,
                    selected_timestamp_field: None,
                    explanation:
                        "Primary and fallback timestamps missing; routed via fallback directory template"
                            .to_string(),
                });
            }
            MissingMetadataPolicy::UseFallbackField(extra_field) => {
                if let Some(val) = input.metadata.fields.get(extra_field) {
                    if let Some(ref ts) = val.timestamp {
                        if let Some(dt) = resolve_timestamp_in_calendar_zone(
                            ts,
                            &rule.naive_timestamp_policy,
                            &rule.calendar_timezone,
                        )? {
                            let raw_path = render_tokens(
                                &tokens,
                                file_name,
                                stem,
                                ext,
                                rel_dir,
                                &category,
                                Some(dt),
                                input.content_digest,
                                &peer_name_safe,
                                &peer_id_short,
                                &sync_name_safe,
                                &sync_id_short,
                            )?;
                            let normalized =
                                normalize_and_validate_target_path(&raw_path, naming_policy)?;
                            return Ok(RoutingDecision::Routed {
                                routed_relative_path: normalized,
                                used_fallback: true,
                                selected_timestamp_field: Some(extra_field.clone()),
                                explanation: format!(
                                    "Routed using explicit fallback metadata field '{extra_field}'"
                                ),
                            });
                        }
                    }
                }
                return Ok(RoutingDecision::Deferred {
                    reason: format!(
                        "Explicit fallback field '{extra_field}' was also missing or had no valid timestamp"
                    ),
                });
            }
        }
    }

    let raw_path = render_tokens(
        &tokens,
        file_name,
        stem,
        ext,
        rel_dir,
        &category,
        resolved_dt,
        input.content_digest,
        &peer_name_safe,
        &peer_id_short,
        &sync_name_safe,
        &sync_id_short,
    )?;
    let normalized = normalize_and_validate_target_path(&raw_path, naming_policy)?;

    let explanation = match (&selected_field, used_field_fallback) {
        (Some(f), false) => format!("Routed using primary timestamp field '{f}'"),
        (Some(f), true) => format!("Routed using fallback timestamp field '{f}'"),
        (None, _) => "Routed without timestamp placeholders".to_string(),
    };

    Ok(RoutingDecision::Routed {
        routed_relative_path: normalized,
        used_fallback: used_field_fallback,
        selected_timestamp_field: selected_field,
        explanation,
    })
}

/// Resolves collision when another entry with different content already occupies `base_routed_path` (Section 9).
/// Step 1: Appends content digest suffix (`<stem>__<digest8>.<ext>`).
/// Step 2: If still colliding, appends stable entry disambiguator (`<stem>__<digest8>__<entry_id>.<ext>`).
pub fn allocate_collision_safe_path<F>(
    base_routed_path: &str,
    content_digest: &ContentDigest,
    stable_entry_id: &str,
    naming_policy: &TargetNamingPolicy,
    mut is_conflicting_with_different_content: F,
) -> Result<String, CoreError>
where
    F: FnMut(&str) -> bool,
{
    let canonical_base = normalize_and_validate_target_path(base_routed_path, naming_policy)?;
    if !is_conflicting_with_different_content(&canonical_base) {
        return Ok(canonical_base);
    }

    let digest_suffix = content_digest.short_suffix(8);
    let candidate_1 = append_suffix_before_ext(&canonical_base, &format!("__{digest_suffix}"));
    let valid_1 = normalize_and_validate_target_path(&candidate_1, naming_policy)?;
    if !is_conflicting_with_different_content(&valid_1) {
        return Ok(valid_1);
    }

    let clean_entry: String = stable_entry_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(16)
        .collect();
    let candidate_2 = append_suffix_before_ext(
        &canonical_base,
        &format!("__{digest_suffix}__{clean_entry}"),
    );
    let valid_2 = normalize_and_validate_target_path(&candidate_2, naming_policy)?;
    if !is_conflicting_with_different_content(&valid_2) {
        return Ok(valid_2);
    }

    Err(CoreError::new(
        ErrorCode::Conflict,
        "Unable to allocate collision-free path after digest and entry-id disambiguation",
    ))
}

/// Resolves the best routing timestamp for `metadata` under `rule` as UTC (ADR-0006 D1).
pub fn resolve_routing_timestamp_utc(
    rule: &RoutingRule,
    metadata: &ExtractedMetadata,
) -> Option<chrono::DateTime<chrono::Utc>> {
    resolve_best_timestamp(rule, metadata)
        .ok()
        .and_then(|(dt, _, _)| dt.map(|d| d.with_timezone(&chrono::Utc)))
}

/// Formats a sortable `_YYYYMMDDHHMMSS` collision suffix in `calendar_timezone` (fallback UTC).
pub fn format_collision_timestamp_suffix(
    ts: chrono::DateTime<chrono::Utc>,
    calendar_timezone: &str,
) -> String {
    let tz: chrono_tz::Tz = calendar_timezone
        .parse()
        .unwrap_or(chrono_tz::UTC);
    format!("_{}", ts.with_timezone(&tz).format("%Y%m%d%H%M%S"))
}

/// Allocates a collision-free path using sortable `_YYYYMMDDHHMMSS` suffixes (ADR-0006 D1).
/// - If `base_routed_path` is unoccupied, returns it as-is.
/// - Otherwise tries `<stem>_YYYYMMDDHHMMSS.<ext>`, then `_YYYYMMDDHHMMSS_2`..`_99`.
/// - Falls back to `__<digest8>` / `__<digest8>__<entry_id>` only if all 99 same-second slots collide.
pub fn allocate_timestamp_collision_path<F>(
    base_routed_path: &str,
    timestamp: chrono::DateTime<chrono::Utc>,
    calendar_timezone: &str,
    content_digest: &ContentDigest,
    stable_entry_id: &str,
    naming_policy: &TargetNamingPolicy,
    mut is_occupied: F,
) -> Result<String, CoreError>
where
    F: FnMut(&str) -> bool,
{
    let canonical_base = normalize_and_validate_target_path(base_routed_path, naming_policy)?;
    if !is_occupied(&canonical_base) {
        return Ok(canonical_base);
    }

    let ts_suffix = format_collision_timestamp_suffix(timestamp, calendar_timezone);
    let cand_0 = append_suffix_before_ext(&canonical_base, &ts_suffix);
    let valid_0 = normalize_and_validate_target_path(&cand_0, naming_policy)?;
    if !is_occupied(&valid_0) {
        return Ok(valid_0);
    }

    for n in 2..=99u32 {
        let cand = append_suffix_before_ext(&canonical_base, &format!("{ts_suffix}_{n}"));
        let valid = normalize_and_validate_target_path(&cand, naming_policy)?;
        if !is_occupied(&valid) {
            return Ok(valid);
        }
    }

    allocate_collision_safe_path(
        &canonical_base,
        content_digest,
        stable_entry_id,
        naming_policy,
        is_occupied,
    )
}

/// Compares two paths for equivalence under the target's case and Unicode normalization policy.
pub fn paths_equivalent_under_policy(a: &str, b: &str, policy: &TargetNamingPolicy) -> bool {
    let norm_a = apply_unicode_policy(a, policy.unicode_normalization);
    let norm_b = apply_unicode_policy(b, policy.unicode_normalization);
    match policy.case_sensitivity {
        CaseSensitivity::CaseSensitive => norm_a == norm_b,
        CaseSensitivity::CaseInsensitivePreserving | CaseSensitivity::CaseInsensitive => {
            norm_a.to_lowercase() == norm_b.to_lowercase()
        }
    }
}

/// Normalizes and validates a candidate relative target path against `TargetNamingPolicy` (Section 9).
pub fn normalize_and_validate_target_path(
    raw_path: &str,
    policy: &TargetNamingPolicy,
) -> Result<String, CoreError> {
    if raw_path.is_empty()
        || raw_path.starts_with('/')
        || raw_path.starts_with('\\')
        || raw_path.contains('\\')
    {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Routed target path must be relative and use '/' separators",
        ));
    }
    // Collapse consecutive slashes that can happen when `{rel_dir}` is empty
    let collapsed = collapse_slashes(raw_path);
    let normalized = apply_unicode_policy(&collapsed, policy.unicode_normalization);
    let final_str = match policy.case_sensitivity {
        CaseSensitivity::CaseInsensitive => normalized.to_lowercase(),
        CaseSensitivity::CaseSensitive | CaseSensitivity::CaseInsensitivePreserving => normalized,
    };

    validate_relative_logical_path(&final_str)?;

    if final_str.len() > policy.max_relative_path_bytes {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!(
                "Routed path length ({}) exceeds target policy max ({})",
                final_str.len(),
                policy.max_relative_path_bytes
            ),
        ));
    }

    for component in final_str.split('/') {
        if component.len() > policy.max_component_bytes {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Path component '{}' exceeds max component bytes ({})",
                    component, policy.max_component_bytes
                ),
            ));
        }
        if component.eq_ignore_ascii_case(RESERVED_INTERNAL_NAMESPACE) {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Path component uses reserved internal namespace",
            ));
        }
        if policy.reject_trailing_dots_and_spaces
            && (component.ends_with('.') || component.ends_with(' '))
        {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Path component ends with trailing dot or space (portable naming violation)",
            ));
        }
        // Forbidden cross-platform characters (<, >, :, ", |, ?, *, control chars)
        if component.chars().any(|c| {
            matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) < 0x20
        }) {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Path component contains forbidden control or special character",
            ));
        }
        if policy.reject_windows_reserved_names && is_windows_reserved_name(component) {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Path component '{component}' is a platform-reserved device name"),
            ));
        }
    }

    Ok(final_str)
}

fn is_windows_reserved_name(component: &str) -> bool {
    let base = component.split('.').next().unwrap_or(component);
    let upper = base.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn apply_unicode_policy(input: &str, policy: UnicodeNormalizationPolicy) -> String {
    match policy {
        UnicodeNormalizationPolicy::Preserve => input.to_string(),
        UnicodeNormalizationPolicy::Nfc => input.nfc().collect(),
        UnicodeNormalizationPolicy::Nfd => input.nfd().collect(),
    }
}

fn collapse_slashes(input: &str) -> String {
    input
        .split('/')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn append_suffix_before_ext(path: &str, suffix: &str) -> String {
    let (dir_prefix, file_name) = match path.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, path),
    };
    let (stem, ext) = split_stem_and_ext(file_name);
    let new_file_name = if ext.is_empty() {
        format!("{stem}{suffix}")
    } else {
        format!("{stem}{suffix}.{ext}")
    };
    match dir_prefix {
        Some(d) => format!("{d}/{new_file_name}"),
        None => new_file_name,
    }
}

fn split_stem_and_ext(file_name: &str) -> (&str, &str) {
    match file_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => (stem, ext),
        _ => (file_name, ""),
    }
}

fn short_stable_id(raw: Option<&str>, default_fallback: &str) -> String {
    if let Some(s) = raw {
        let stripped = s
            .strip_prefix("dev_")
            .or_else(|| s.strip_prefix("ctr_"))
            .unwrap_or(s);
        let clean: String = stripped
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .take(8)
            .collect();
        if !clean.is_empty() {
            return clean;
        }
    }
    default_fallback.to_string()
}

/// Deterministic path-component sanitizer for dynamic `{peer_name}` and `{sync_name}` template values (Section 9).
pub fn sanitize_context_component(raw: Option<&str>, fallback: &str) -> String {
    let Some(input) = raw else {
        return fallback.to_string();
    };
    let mut sanitized = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '/'
            || ch == '\\'
            || ch == '\0'
            || ch.is_control()
            || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        {
            sanitized.push('_');
        } else {
            sanitized.push(ch);
        }
    }
    while sanitized.contains("..") {
        sanitized = sanitized.replace("..", "_");
    }
    let trimmed = sanitized
        .trim_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string();
    let mut bounded = String::new();
    for ch in trimmed.chars() {
        if bounded.len() + ch.len_utf8() > MAX_CONTEXT_COMPONENT_BYTES {
            break;
        }
        bounded.push(ch);
    }
    let bounded = bounded
        .trim_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string();
    if bounded.is_empty() || bounded.chars().all(|c| c == '_') {
        return fallback.to_string();
    }
    if is_windows_reserved_name(&bounded) {
        return format!("_{bounded}");
    }
    bounded
}

fn classify_category(
    ext: &str,
    metadata: &ExtractedMetadata,
    overrides: &BTreeMap<String, String>,
    registry: &[FileTypeMappingRecord],
) -> String {
    let lower_ext = ext.to_ascii_lowercase();
    if let Some(custom) = overrides.get(&lower_ext) {
        return custom.clone();
    }

    let mime_opt: Option<String> = metadata
        .detected_mime
        .as_deref()
        .or_else(|| {
            metadata
                .fields
                .get("mime_type")
                .and_then(|f| f.text.as_deref())
        })
        .map(|m| m.trim().to_ascii_lowercase())
        .filter(|m| !m.is_empty());

    if !registry.is_empty() {
        // 1. Exact extension match
        if !lower_ext.is_empty() {
            for entry in registry.iter().filter(|r| !r.is_system_fallback) {
                if entry.extensions.iter().any(|e| e == &lower_ext) {
                    return entry.category_name.clone();
                }
            }
        }
        // 2. Exact MIME match
        if let Some(ref mime) = mime_opt {
            for entry in registry.iter().filter(|r| !r.is_system_fallback) {
                if entry.mime_types.iter().any(|m| m == mime) {
                    return entry.category_name.clone();
                }
            }
            // 3. Wildcard MIME prefix match (e.g. "image/*")
            if let Some((major, _)) = mime.split_once('/') {
                let wildcard = format!("{major}/*");
                for entry in registry.iter().filter(|r| !r.is_system_fallback) {
                    if entry.mime_types.iter().any(|m| m == &wildcard) {
                        return entry.category_name.clone();
                    }
                }
            }
        }
        return registry
            .iter()
            .find(|r| r.is_system_fallback)
            .map(|r| r.category_name.clone())
            .unwrap_or_else(|| "OTHER".to_string());
    }

    if let Some(ref fmt) = metadata.container_format {
        match fmt.as_str() {
            "jpeg" | "png" | "heic" => return "PHOTO".to_string(),
            "mp4" | "mov" => return "VIDEO".to_string(),
            _ => {}
        }
    }
    match lower_ext.as_str() {
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "webp" | "gif" | "raw" | "cr2" | "cr3"
        | "nef" | "arw" | "dng" => "PHOTO".to_string(),
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "3gp" => "VIDEO".to_string(),
        "mp3" | "flac" | "wav" | "aac" | "m4a" | "ogg" | "opus" => "AUDIO".to_string(),
        "pdf" | "doc" | "docx" | "txt" | "md" | "xls" | "xlsx" | "csv" | "ppt" | "pptx"
        | "odt" => "DOCUMENT".to_string(),
        _ => "OTHER".to_string(),
    }
}

fn resolve_best_timestamp(
    rule: &RoutingRule,
    metadata: &ExtractedMetadata,
) -> Result<(Option<chrono::DateTime<chrono_tz::Tz>>, Option<String>, bool), CoreError> {
    if let Some(val) = metadata.fields.get(&rule.primary_timestamp_field) {
        if let Some(ref ts) = val.timestamp {
            if let Some(dt) = resolve_timestamp_in_calendar_zone(
                ts,
                &rule.naive_timestamp_policy,
                &rule.calendar_timezone,
            )? {
                return Ok((Some(dt), Some(rule.primary_timestamp_field.clone()), false));
            }
        }
    }

    for fb_field in &rule.fallback_timestamp_fields {
        if let Some(val) = metadata.fields.get(fb_field) {
            if let Some(ref ts) = val.timestamp {
                if let Some(dt) = resolve_timestamp_in_calendar_zone(
                    ts,
                    &rule.naive_timestamp_policy,
                    &rule.calendar_timezone,
                )? {
                    return Ok((Some(dt), Some(fb_field.clone()), true));
                }
            }
        }
    }

    Ok((None, None, false))
}

#[allow(clippy::too_many_arguments)]
fn render_tokens(
    tokens: &[TemplateToken],
    file_name: &str,
    stem: &str,
    ext: &str,
    rel_dir: &str,
    category: &str,
    dt: Option<chrono::DateTime<chrono_tz::Tz>>,
    digest: &ContentDigest,
    peer_name: &str,
    peer_id: &str,
    sync_name: &str,
    sync_id: &str,
) -> Result<String, CoreError> {
    let mut out = String::new();
    let mut skip_leading_slash_after_empty_rel_dir = false;
    for tok in tokens {
        match tok {
            TemplateToken::Literal(lit) => {
                if skip_leading_slash_after_empty_rel_dir {
                    skip_leading_slash_after_empty_rel_dir = false;
                    out.push_str(lit.trim_start_matches('/'));
                } else {
                    out.push_str(lit);
                }
            }
            TemplateToken::Placeholder(ph) => {
                skip_leading_slash_after_empty_rel_dir = false;
                match ph {
                    PlaceholderKind::Filename => out.push_str(file_name),
                    PlaceholderKind::Stem => out.push_str(stem),
                    PlaceholderKind::Ext => out.push_str(ext),
                    PlaceholderKind::RelDir => {
                        if rel_dir.is_empty() && out.is_empty() {
                            skip_leading_slash_after_empty_rel_dir = true;
                        } else {
                            out.push_str(rel_dir);
                        }
                    }
                    PlaceholderKind::Category => out.push_str(category),
                    PlaceholderKind::Digest8 => out.push_str(digest.short_suffix(8)),
                    PlaceholderKind::PeerName => out.push_str(peer_name),
                    PlaceholderKind::PeerId => out.push_str(peer_id),
                    PlaceholderKind::SyncName => out.push_str(sync_name),
                    PlaceholderKind::SyncId => out.push_str(sync_id),
                    PlaceholderKind::Yyyy => {
                        let d = dt.ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::InvalidMetadata,
                                "Timestamp required for {yyyy}",
                            )
                        })?;
                        out.push_str(&format!("{:04}", d.year()));
                    }
                    PlaceholderKind::Mm => {
                        let d = dt.ok_or_else(|| {
                            CoreError::new(ErrorCode::InvalidMetadata, "Timestamp required for {mm}")
                        })?;
                        out.push_str(&format!("{:02}", d.month()));
                    }
                    PlaceholderKind::Dd => {
                        let d = dt.ok_or_else(|| {
                            CoreError::new(ErrorCode::InvalidMetadata, "Timestamp required for {dd}")
                        })?;
                        out.push_str(&format!("{:02}", d.day()));
                    }
                    PlaceholderKind::YyyyMm => {
                        let d = dt.ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::InvalidMetadata,
                                "Timestamp required for {yyyy_mm}",
                            )
                        })?;
                        out.push_str(&format!("{:04}-{:02}", d.year(), d.month()));
                    }
                    PlaceholderKind::YyyyMmDd => {
                        let d = dt.ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::InvalidMetadata,
                                "Timestamp required for {yyyy_mm_dd}",
                            )
                        })?;
                        out.push_str(&format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()));
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        MetadataFieldValue, MetadataProvenance, MissingMetadataPolicy, NaiveTimestampPolicy,
        PreservedTimestamp,
    };
    use chrono::DateTime;

    fn sample_digest(seed: &[u8]) -> ContentDigest {
        ContentDigest::blake3_from_bytes(seed)
    }

    #[test]
    fn default_rule_keeps_original_folder_structure() {
        let meta = ExtractedMetadata::default();
        let rule = RoutingRule::default();
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"keep-folders");

        let nested = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "DCIM/Trips/IMG_1234.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();
        assert!(matches!(
            nested,
            RoutingDecision::Routed { ref routed_relative_path, .. }
            if routed_relative_path == "DCIM/Trips/IMG_1234.jpg"
        ));

        let root_file = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "notes.txt",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();
        assert!(matches!(
            root_file,
            RoutingDecision::Routed { ref routed_relative_path, .. }
            if routed_relative_path == "notes.txt"
        ));
    }

    #[test]
    fn routes_photo_with_exif_capture_time_and_offset() {
        let mut meta = ExtractedMetadata::default();
        let dt = DateTime::parse_from_rfc3339("2026-11-01T00:30:00+02:00").unwrap();
        meta.fields.insert(
            "exif.capture_time".to_string(),
            MetadataFieldValue {
                provenance: MetadataProvenance::ExifCaptureTime,
                extractor_version: 1,
                timestamp: Some(PreservedTimestamp::WithOffset(dt)),
                text: None,
            },
        );

        let mut rule = RoutingRule {
            template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
            missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                "{category}/UNSORTED/{filename}".to_string(),
            ),
            ..RoutingRule::default()
        };
        // In UTC, 2026-11-01T00:30:00+02:00 is 2026-10-31T22:30:00Z!
        rule.calendar_timezone = "UTC".to_string();
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"photo1");

        let res = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "DCIM/IMG_1234.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: Some("arc_1"),
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();

        assert_eq!(
            res,
            RoutingDecision::Routed {
                routed_relative_path: "PHOTO/2026-10/IMG_1234.jpg".to_string(),
                used_fallback: false,
                selected_timestamp_field: Some("exif.capture_time".to_string()),
                explanation: "Routed using primary timestamp field 'exif.capture_time'".to_string(),
            }
        );

        // When calendar_timezone is Europe/Helsinki (+02:00), it routes to 2026-11
        rule.calendar_timezone = "Europe/Helsinki".to_string();
        let res_local = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "DCIM/IMG_1234.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: Some("arc_1"),
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();
        if let RoutingDecision::Routed {
            routed_relative_path,
            ..
        } = res_local
        {
            assert_eq!(routed_relative_path, "PHOTO/2026-11/IMG_1234.jpg");
        } else {
            panic!("Expected Routed decision");
        }
    }

    #[test]
    fn naive_timestamp_respects_contract_policy() {
        let mut meta = ExtractedMetadata::default();
        meta.fields.insert(
            "exif.capture_time".to_string(),
            MetadataFieldValue {
                provenance: MetadataProvenance::ExifCaptureTime,
                extractor_version: 1,
                timestamp: Some(PreservedTimestamp::NaiveIso(
                    "2026-06-15T14:20:00".to_string(),
                )),
                text: None,
            },
        );

        let rule = RoutingRule {
            template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
            naive_timestamp_policy: NaiveTimestampPolicy::TreatAsMissing,
            missing_metadata_policy: MissingMetadataPolicy::DeferWithReason(
                "Offset required".to_string(),
            ),
            ..RoutingRule::default()
        };
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"naive");

        let res = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "IMG_9999.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();

        assert!(matches!(res, RoutingDecision::Deferred { .. }));
    }

    #[test]
    fn missing_metadata_fallback_directory_and_rejection_policies() {
        let meta = ExtractedMetadata::default();
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"nometa");

        let rule_fallback_dir = RoutingRule {
            template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
            missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                "{category}/UNSORTED/{filename}".to_string(),
            ),
            ..RoutingRule::default()
        };
        let res = evaluate_routing(
            &rule_fallback_dir,
            &policy,
            &RoutingInput {
                source_relative_path: "clip.mp4",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();
        assert_eq!(
            res,
            RoutingDecision::Routed {
                routed_relative_path: "VIDEO/UNSORTED/clip.mp4".to_string(),
                used_fallback: true,
                selected_timestamp_field: None,
                explanation:
                    "Primary and fallback timestamps missing; routed via fallback directory template"
                        .to_string(),
            }
        );

        let rule_reject = RoutingRule {
            template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
            missing_metadata_policy: MissingMetadataPolicy::RejectWithReason(
                "Strict archive policy".to_string(),
            ),
            ..RoutingRule::default()
        };
        let res_rej = evaluate_routing(
            &rule_reject,
            &policy,
            &RoutingInput {
                source_relative_path: "clip.mp4",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &[],
            },
        )
        .unwrap();
        assert!(matches!(res_rej, RoutingDecision::Rejected { .. }));
    }

    #[test]
    fn collision_allocation_uses_digest_and_entry_id_without_data_loss() {
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"different-content");
        let prefix = digest.short_suffix(8);

        // No conflict
        let p0 = allocate_collision_safe_path(
            "PHOTO/2026-11/IMG_1234.jpg",
            &digest,
            "arc_entry_42",
            &policy,
            |_| false,
        )
        .unwrap();
        assert_eq!(p0, "PHOTO/2026-11/IMG_1234.jpg");

        // Conflict on base path -> falls back to digest suffix
        let p1 = allocate_collision_safe_path(
            "PHOTO/2026-11/IMG_1234.jpg",
            &digest,
            "arc_entry_42",
            &policy,
            |cand| cand == "PHOTO/2026-11/IMG_1234.jpg",
        )
        .unwrap();
        assert_eq!(p1, format!("PHOTO/2026-11/IMG_1234__{prefix}.jpg"));

        // Conflict on both base and digest suffix -> falls back to digest + stable entry id
        let p2 = allocate_collision_safe_path(
            "PHOTO/2026-11/IMG_1234.jpg",
            &digest,
            "arc_entry_42",
            &policy,
            |cand| {
                cand == "PHOTO/2026-11/IMG_1234.jpg"
                    || cand == format!("PHOTO/2026-11/IMG_1234__{prefix}.jpg")
            },
        )
        .unwrap();
        assert_eq!(
            p2,
            format!("PHOTO/2026-11/IMG_1234__{prefix}__arc_entry_42.jpg")
        );
    }

    #[test]
    fn cross_platform_naming_rejects_reserved_traversal_and_normalizes_unicode() {
        let policy = TargetNamingPolicy::default();

        // Windows reserved names rejected
        assert!(normalize_and_validate_target_path("PHOTO/CON.jpg", &policy).is_err());
        assert!(normalize_and_validate_target_path("PHOTO/aux/file.txt", &policy).is_err());
        assert!(normalize_and_validate_target_path("PHOTO/LPT1.doc", &policy).is_err());

        // Traversal & absolute paths rejected
        assert!(normalize_and_validate_target_path("../secret.txt", &policy).is_err());
        assert!(normalize_and_validate_target_path("/etc/passwd", &policy).is_err());
        assert!(normalize_and_validate_target_path("PHOTO/.orcsync_internal/x", &policy).is_err());

        // Trailing dots and spaces rejected
        assert!(normalize_and_validate_target_path("PHOTO/bad./file.jpg", &policy).is_err());
        assert!(normalize_and_validate_target_path("PHOTO/file.jpg ", &policy).is_err());

        // NFD decomposed "e\u{0301}" normalized to NFC "\u{00e9}" and matched case-insensitively
        let nfd_path = "PHOTO/Caf\u{0065}\u{0301}.jpg";
        let normalized = normalize_and_validate_target_path(nfd_path, &policy).unwrap();
        assert_eq!(normalized, "PHOTO/Caf\u{00e9}.jpg");
        assert!(paths_equivalent_under_policy(
            nfd_path,
            "photo/caf\u{00e9}.JPG",
            &policy
        ));
    }

    #[test]
    fn v2_peer_sync_placeholders_work_in_folders_and_filenames_with_sanitization() {
        let mut meta = ExtractedMetadata::default();
        let dt = DateTime::parse_from_rfc3339("2026-11-15T12:00:00Z").unwrap();
        meta.fields.insert(
            "exif.capture_time".to_string(),
            MetadataFieldValue {
                provenance: MetadataProvenance::ExifCaptureTime,
                extractor_version: 1,
                timestamp: Some(PreservedTimestamp::WithOffset(dt)),
                text: None,
            },
        );
        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"peer-sync-test");

        // 1. Folder + filename stem suffix
        let rule = RoutingRule {
            template: "{sync_name}/{yyyy}-{mm}/{stem}_{peer_name}.{ext}".to_string(),
            ..RoutingRule::default()
        };
        let res = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "DCIM/IMG_0001.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext {
                    peer_name: Some("Anna Pixel"),
                    peer_id: Some("dev_abcdef123456"),
                    sync_name: Some("Vacation 2026"),
                    sync_id: Some("ctr_9876543210"),
                },
                file_type_mappings: &[],
            },
        )
        .unwrap();
        assert_eq!(
            res,
            RoutingDecision::Routed {
                routed_relative_path: "Vacation 2026/2026-11/IMG_0001_Anna Pixel.jpg".to_string(),
                used_fallback: false,
                selected_timestamp_field: Some("exif.capture_time".to_string()),
                explanation: "Routed using primary timestamp field 'exif.capture_time'".to_string(),
            }
        );

        // 2. Adversarial peer/sync names are sanitized safely & reserved names prefixed
        let rule_adv = RoutingRule {
            template: "{peer_name}/{sync_name}/{peer_id}_{sync_id}_{filename}".to_string(),
            ..RoutingRule::default()
        };
        let res_adv = evaluate_routing(
            &rule_adv,
            &policy,
            &RoutingInput {
                source_relative_path: "IMG_0001.jpg",
                content_digest: &digest,
                metadata: &meta,
                stable_entry_disambiguator: None,
                context: RoutingContext {
                    peer_name: Some("CON"),
                    peer_id: Some("dev_1234abcd99"),
                    sync_name: Some("../../evil:name*"),
                    sync_id: Some("ctr_feedbeef42"),
                },
                file_type_mappings: &[],
            },
        )
        .unwrap();
        if let RoutingDecision::Routed {
            routed_relative_path,
            ..
        } = res_adv
        {
            assert!(routed_relative_path.starts_with("_CON/"));
            assert!(!routed_relative_path.contains(".."));
            assert!(routed_relative_path.contains("1234abcd_feedbeef_IMG_0001.jpg"));
        } else {
            panic!("expected Routed, got {res_adv:?}");
        }
    }

    #[test]
    fn file_type_registry_precedence_extension_then_exact_mime_then_wildcard_mime() {
        let mut registry = crate::persistence::default_file_type_mappings();
        registry.push(FileTypeMappingRecord {
            category_name: "RAW".to_string(),
            extensions: vec!["cr3".to_string()],
            mime_types: vec!["image/x-canon-cr3".to_string()],
            is_system_fallback: false,
            sort_order: 5,
            updated_at: chrono::Utc::now(),
        });
        // Remove cr3 from PHOTO so RAW owns it cleanly
        if let Some(photo) = registry.iter_mut().find(|r| r.category_name == "PHOTO") {
            photo.extensions.retain(|e| e != "cr3");
        }

        let policy = TargetNamingPolicy::default();
        let digest = sample_digest(b"cat-test");
        let rule = RoutingRule {
            template: "{category}/{filename}".to_string(),
            ..RoutingRule::default()
        };

        // 1. Exact extension match -> RAW
        let res_ext = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "shot.cr3",
                content_digest: &digest,
                metadata: &ExtractedMetadata::default(),
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &registry,
            },
        )
        .unwrap();
        assert_eq!(
            res_ext,
            RoutingDecision::Routed {
                routed_relative_path: "RAW/shot.cr3".to_string(),
                used_fallback: false,
                selected_timestamp_field: None,
                explanation: "Routed without timestamp placeholders".to_string(),
            }
        );

        // 2. Exact MIME match beats wildcard image/* -> RAW
        let meta_exact_mime = ExtractedMetadata {
            detected_mime: Some("image/x-canon-cr3".to_string()),
            ..ExtractedMetadata::default()
        };
        let res_exact_mime = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "unknown.bin",
                content_digest: &digest,
                metadata: &meta_exact_mime,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &registry,
            },
        )
        .unwrap();
        assert_eq!(
            res_exact_mime,
            RoutingDecision::Routed {
                routed_relative_path: "RAW/unknown.bin".to_string(),
                used_fallback: false,
                selected_timestamp_field: None,
                explanation: "Routed without timestamp placeholders".to_string(),
            }
        );

        // 3. Wildcard MIME match (image/*) -> PHOTO
        let meta_wild = ExtractedMetadata {
            detected_mime: Some("image/tiff".to_string()),
            ..ExtractedMetadata::default()
        };
        let res_wild = evaluate_routing(
            &rule,
            &policy,
            &RoutingInput {
                source_relative_path: "scan.unknown",
                content_digest: &digest,
                metadata: &meta_wild,
                stable_entry_disambiguator: None,
                context: RoutingContext::default(),
                file_type_mappings: &registry,
            },
        )
        .unwrap();
        assert_eq!(
            res_wild,
            RoutingDecision::Routed {
                routed_relative_path: "PHOTO/scan.unknown".to_string(),
                used_fallback: false,
                selected_timestamp_field: None,
                explanation: "Routed without timestamp placeholders".to_string(),
            }
        );
    }
}

