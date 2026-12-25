use crate::domain::{
    CaseSensitivity, ContentDigest, CoreError, ErrorCode, TargetNamingPolicy,
    UnicodeNormalizationPolicy,
};
use crate::platform::{validate_relative_logical_path, RESERVED_INTERNAL_NAMESPACE};
use unicode_normalization::UnicodeNormalization;

const MAX_CONTEXT_COMPONENT_BYTES: usize = 64;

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

/// Formats a sortable `_YYYYMMDDHHMMSS` collision suffix in `calendar_timezone` (fallback UTC).
pub fn format_collision_timestamp_suffix(
    ts: chrono::DateTime<chrono::Utc>,
    calendar_timezone: &str,
) -> String {
    let tz: chrono_tz::Tz = calendar_timezone.parse().unwrap_or(chrono_tz::UTC);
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

pub(super) fn split_stem_and_ext(file_name: &str) -> (&str, &str) {
    match file_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => (stem, ext),
        _ => (file_name, ""),
    }
}

pub(super) fn short_stable_id(raw: Option<&str>, default_fallback: &str) -> String {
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
