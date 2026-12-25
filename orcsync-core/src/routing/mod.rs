mod naming;
mod template;
#[cfg(test)]
mod tests;

use crate::domain::{
    ContentDigest, CoreError, ExtractedMetadata, MissingMetadataPolicy, NaiveTimestampPolicy,
    TargetNamingPolicy,
};
use crate::metadata::resolve_timestamp_in_calendar_zone;
use crate::persistence::FileTypeMappingRecord;
use crate::platform::validate_relative_logical_path;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use naming::{
    allocate_collision_safe_path, allocate_timestamp_collision_path,
    format_collision_timestamp_suffix, normalize_and_validate_target_path,
    paths_equivalent_under_policy, sanitize_context_component,
};
pub use template::{
    routing_rule_uses_peer_name, validate_routing_rule, validate_template_syntax,
};

use naming::{short_stable_id, split_stem_and_ext};
use template::{parse_template_tokens, render_tokens, RenderArgs, TemplateToken};

pub const CURRENT_ROUTING_TEMPLATE_VERSION: u32 = 2;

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
    let peer_name_safe = sanitize_context_component(input.context.peer_name, &peer_id_short);
    let sync_name_safe = sanitize_context_component(input.context.sync_name, &sync_id_short);

    let tokens = parse_template_tokens(&rule.template)?;
    let needs_ts = tokens.iter().any(|t| match t {
        TemplateToken::Placeholder(p) => p.requires_timestamp(),
        TemplateToken::Literal(_) => false,
    });

    // Attempt to resolve primary and fallback timestamp fields
    let (resolved_dt, selected_field, used_field_fallback) =
        resolve_best_timestamp(rule, input.metadata)?;

    let base_render = RenderArgs {
        file_name,
        stem,
        ext,
        rel_dir,
        category: &category,
        dt: resolved_dt,
        digest: input.content_digest,
        peer_name: &peer_name_safe,
        peer_id: &peer_id_short,
        sync_name: &sync_name_safe,
        sync_id: &sync_id_short,
    };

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
                let raw_path = render_tokens(&fb_tokens, &RenderArgs { dt: None, ..base_render })?;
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
                            let raw_path =
                                render_tokens(&tokens, &RenderArgs { dt: Some(dt), ..base_render })?;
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

    let raw_path = render_tokens(&tokens, &base_render)?;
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

/// Resolves the best routing timestamp for `metadata` under `rule` as UTC (ADR-0006 D1).
pub fn resolve_routing_timestamp_utc(
    rule: &RoutingRule,
    metadata: &ExtractedMetadata,
) -> Option<chrono::DateTime<chrono::Utc>> {
    resolve_best_timestamp(rule, metadata)
        .ok()
        .and_then(|(dt, _, _)| dt.map(|d| d.with_timezone(&chrono::Utc)))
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
