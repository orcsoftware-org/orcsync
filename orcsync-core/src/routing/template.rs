use super::{RoutingRule, CURRENT_ROUTING_TEMPLATE_VERSION};
use crate::domain::{
    ContentDigest, CoreError, ErrorCode, MissingMetadataPolicy, NaiveTimestampPolicy,
};
use chrono::Datelike;

const MAX_TEMPLATE_LENGTH: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TemplateToken {
    Literal(String),
    Placeholder(PlaceholderKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlaceholderKind {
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
    pub(super) fn requires_timestamp(&self) -> bool {
        matches!(
            self,
            Self::Yyyy | Self::Mm | Self::Dd | Self::YyyyMm | Self::YyyyMmDd
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct RenderArgs<'a> {
    pub file_name: &'a str,
    pub stem: &'a str,
    pub ext: &'a str,
    pub rel_dir: &'a str,
    pub category: &'a str,
    pub dt: Option<chrono::DateTime<chrono_tz::Tz>>,
    pub digest: &'a ContentDigest,
    pub peer_name: &'a str,
    pub peer_id: &'a str,
    pub sync_name: &'a str,
    pub sync_id: &'a str,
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

pub(super) fn parse_template_tokens(template: &str) -> Result<Vec<TemplateToken>, CoreError> {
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

pub(super) fn render_tokens(
    tokens: &[TemplateToken],
    args: &RenderArgs<'_>,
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
                    PlaceholderKind::Filename => out.push_str(args.file_name),
                    PlaceholderKind::Stem => out.push_str(args.stem),
                    PlaceholderKind::Ext => out.push_str(args.ext),
                    PlaceholderKind::RelDir => {
                        if args.rel_dir.is_empty() && out.is_empty() {
                            skip_leading_slash_after_empty_rel_dir = true;
                        } else {
                            out.push_str(args.rel_dir);
                        }
                    }
                    PlaceholderKind::Category => out.push_str(args.category),
                    PlaceholderKind::Digest8 => out.push_str(args.digest.short_suffix(8)),
                    PlaceholderKind::PeerName => out.push_str(args.peer_name),
                    PlaceholderKind::PeerId => out.push_str(args.peer_id),
                    PlaceholderKind::SyncName => out.push_str(args.sync_name),
                    PlaceholderKind::SyncId => out.push_str(args.sync_id),
                    PlaceholderKind::Yyyy => {
                        let d = args.dt.ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::InvalidMetadata,
                                "Timestamp required for {yyyy}",
                            )
                        })?;
                        out.push_str(&format!("{:04}", d.year()));
                    }
                    PlaceholderKind::Mm => {
                        let d = args.dt.ok_or_else(|| {
                            CoreError::new(ErrorCode::InvalidMetadata, "Timestamp required for {mm}")
                        })?;
                        out.push_str(&format!("{:02}", d.month()));
                    }
                    PlaceholderKind::Dd => {
                        let d = args.dt.ok_or_else(|| {
                            CoreError::new(ErrorCode::InvalidMetadata, "Timestamp required for {dd}")
                        })?;
                        out.push_str(&format!("{:02}", d.day()));
                    }
                    PlaceholderKind::YyyyMm => {
                        let d = args.dt.ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::InvalidMetadata,
                                "Timestamp required for {yyyy_mm}",
                            )
                        })?;
                        out.push_str(&format!("{:04}-{:02}", d.year(), d.month()));
                    }
                    PlaceholderKind::YyyyMmDd => {
                        let d = args.dt.ok_or_else(|| {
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
