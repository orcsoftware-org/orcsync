use crate::domain::ContractState;

pub(super) fn is_android_app_private_path(path: &str) -> bool {
    let trimmed = path.trim();
    trimmed.starts_with("/data/user/") || trimmed.starts_with("/data/data/")
}

pub(super) fn source_collection_rank(
    bound_state: Option<bool>,
    indexed_files_count: usize,
    latest_generation: u64,
    captured_versions_count: usize,
) -> (u8, usize, u64, usize) {
    // Only live (non-revoked/rejected/expired) bindings outrank indexed file counts.
    let bound_rank = if bound_state == Some(true) { 1 } else { 0 };
    (
        bound_rank,
        indexed_files_count,
        latest_generation,
        captured_versions_count,
    )
}

pub(super) fn received_state_rank(state: ContractState) -> u8 {
    match state {
        ContractState::Active => 4,
        ContractState::Paused => 3,
        ContractState::TargetApproved => 2,
        ContractState::NeedsConfirmation => 1,
        _ => 0,
    }
}

/// Produces a canonical comparison key for a local folder path or Android SAF `content://` URI
/// so trailing slashes, redundant separators, percent-encoding case, and `/tree/X/document/X`

pub fn normalize_location_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if trimmed
        .get(..10)
        .map(|p| p.eq_ignore_ascii_case("content://"))
        .unwrap_or(false)
    {
        let after_scheme = &trimmed[10..];
        let (authority, raw_path) = match after_scheme.find('/') {
            Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
            None => (after_scheme, ""),
        };
        let raw_segs: Vec<String> = raw_path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| {
                let dec = percent_decode_lossy(s).replace('\\', "/");
                let cleaned: Vec<&str> = dec
                    .split('/')
                    .filter(|p| !p.is_empty() && *p != ".")
                    .collect();
                cleaned.join("/")
            })
            .filter(|s| !s.is_empty())
            .collect();
        // Collapse `/tree/<id>/document/<id>` when both IDs refer to the exact same folder.
        let collapsed: Vec<&str> = if raw_segs.len() == 4
            && raw_segs[0] == "tree"
            && raw_segs[2] == "document"
            && raw_segs[1] == raw_segs[3]
        {
            vec![raw_segs[0].as_str(), raw_segs[1].as_str()]
        } else {
            raw_segs.iter().map(String::as_str).collect()
        };
        let norm_path = if collapsed.is_empty() {
            String::new()
        } else {
            format!("/{}", collapsed.join("/"))
        };
        return format!("content://{}{}", authority.to_ascii_lowercase(), norm_path);
    }

    let unified = trimmed.replace('\\', "/");
    let is_abs_unix = unified.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    let mut drive_prefix: Option<String> = None;

    for (idx, seg) in unified.split('/').enumerate() {
        if idx == 0 && seg.len() == 2 && seg.as_bytes()[1] == b':' && seg.as_bytes()[0].is_ascii_alphabetic() {
            drive_prefix = Some(seg.to_ascii_uppercase());
            continue;
        }
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if let Some(last) = parts.last() {
                if *last != ".." {
                    parts.pop();
                    continue;
                }
            }
            if !is_abs_unix && drive_prefix.is_none() {
                parts.push("..");
            }
            continue;
        }
        parts.push(seg);
    }

    if let Some(drive) = drive_prefix {
        if parts.is_empty() {
            format!("{drive}/")
        } else {
            format!("{drive}/{}", parts.join("/"))
        }
    } else if is_abs_unix {
        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    } else {
        parts.join("/")
    }
}

fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Relationship between two local folder roots (ADR-0006 D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapKind {
    None,
    Equal,
    /// First root is an ancestor directory containing the second root.
    Ancestor,
    /// First root is a subdirectory inside the second root.
    Descendant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedComparableRoot {
    /// `(namespace_prefix, segments, case_insensitive)`
    /// For POSIX: `("/", ["home", "user", "Sync"], false)` (or Windows drive `"C:/"`, case_insensitive = true).
    /// For Android SAF with `<volume>:<path>`: `("saf:com.android.externalstorage.documents/primary", ["Sync", "Incoming"], true)`.
    Hierarchical {
        namespace: String,
        segments: Vec<String>,
        case_insensitive: bool,
    },
    /// Opaque SAF document ID without `<volume>:<path>` hierarchy (equality check only).
    OpaqueSaf(String),
}

fn canonicalize_posix_with_existing_ancestor(raw: &str) -> std::path::PathBuf {
    let p = std::path::Path::new(raw);
    if let Ok(canon) = std::fs::canonicalize(p) {
        return canon;
    }
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            missing_tail.push(name.to_os_string());
        }
        if parent.as_os_str().is_empty() {
            break;
        }
        if let Ok(mut canon) = std::fs::canonicalize(parent) {
            for seg in missing_tail.into_iter().rev() {
                canon.push(seg);
            }
            return canon;
        }
        cur = parent;
    }
    p.to_path_buf()
}

fn parse_saf_comparable(raw: &str) -> Option<ParsedComparableRoot> {
    let trimmed = raw.trim();
    if !trimmed
        .get(..10)
        .map(|p| p.eq_ignore_ascii_case("content://"))
        .unwrap_or(false)
    {
        return None;
    }
    let after_scheme = &trimmed[10..];
    let (authority, raw_path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, ""),
    };
    let authority_lc = authority.to_ascii_lowercase();
    let raw_segs: Vec<String> = raw_path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(percent_decode_lossy)
        .collect();

    // Prefer `/document/<id>` when present, else `/tree/<id>`.
    let doc_id = if let Some(pos) = raw_segs.iter().position(|s| s == "document") {
        raw_segs.get(pos + 1).cloned()
    } else if let Some(pos) = raw_segs.iter().position(|s| s == "tree") {
        raw_segs.get(pos + 1).cloned()
    } else {
        None
    }?;

    if let Some((volume, rel)) = doc_id.split_once(':') {
        let vol_lc = volume.trim().to_ascii_lowercase();
        let segs: Vec<String> = rel
            .replace('\\', "/")
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(str::to_string)
            .collect();
        return Some(ParsedComparableRoot::Hierarchical {
            namespace: format!("saf:{authority_lc}/{vol_lc}"),
            segments: segs,
            case_insensitive: true,
        });
    }

    Some(ParsedComparableRoot::OpaqueSaf(format!(
        "saf:{authority_lc}/{}",
        doc_id.trim()
    )))
}

/// Extracts a concise human-readable folder basename from a POSIX path, Windows path,
/// or Android SAF `content://` URI for UI/feed display.
pub(crate) fn folder_name_from_location(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "default_archive" {
        return None;
    }
    if let Some(ParsedComparableRoot::Hierarchical { segments, .. }) =
        parse_saf_comparable(trimmed)
    {
        return segments.into_iter().last().filter(|s| !s.is_empty());
    }
    let norm = normalize_location_key(trimmed);
    if norm.is_empty() || norm == "/" {
        return None;
    }
    norm.split('/')
        .rfind(|seg| {
            !seg.is_empty()
                && !(seg.len() == 2
                    && seg.as_bytes()[1] == b':'
                    && seg.as_bytes()[0].is_ascii_alphabetic())
        })
        .map(str::to_string)
}

fn parse_comparable_root(raw: &str) -> Option<ParsedComparableRoot> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed
        .get(..10)
        .map(|p| p.eq_ignore_ascii_case("content://"))
        .unwrap_or(false)
    {
        return parse_saf_comparable(trimmed);
    }

    let canon = canonicalize_posix_with_existing_ancestor(trimmed);
    let norm = normalize_location_key(&canon.to_string_lossy());
    if norm.is_empty() {
        return None;
    }

    let case_insensitive = cfg!(any(target_os = "windows", target_os = "macos"));
    if norm.len() >= 2 && norm.as_bytes()[1] == b':' && norm.as_bytes()[0].is_ascii_alphabetic() {
        let drive = norm[..2].to_ascii_uppercase();
        let rest = norm[2..].trim_start_matches('/');
        let segs: Vec<String> = rest
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(str::to_string)
            .collect();
        return Some(ParsedComparableRoot::Hierarchical {
            namespace: format!("drive:{drive}"),
            segments: segs,
            case_insensitive: true,
        });
    }

    if let Some(rest) = norm.strip_prefix('/') {
        let segs: Vec<String> = rest
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(str::to_string)
            .collect();
        return Some(ParsedComparableRoot::Hierarchical {
            namespace: "posix:/".to_string(),
            segments: segs,
            case_insensitive,
        });
    }

    let segs: Vec<String> = norm
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .map(str::to_string)
        .collect();
    Some(ParsedComparableRoot::Hierarchical {
        namespace: "rel:".to_string(),
        segments: segs,
        case_insensitive,
    })
}

/// Determines whether two local storage roots overlap (equal, ancestor, or descendant) across
/// both POSIX paths (resolving existing symlinks) and Android SAF `content://` tree URIs (ADR-0006 D4).
pub fn roots_overlap(root_a: &str, root_b: &str) -> OverlapKind {
    let (Some(a), Some(b)) = (parse_comparable_root(root_a), parse_comparable_root(root_b)) else {
        return OverlapKind::None;
    };
    match (a, b) {
        (ParsedComparableRoot::OpaqueSaf(ka), ParsedComparableRoot::OpaqueSaf(kb)) => {
            if ka == kb {
                OverlapKind::Equal
            } else {
                OverlapKind::None
            }
        }
        (
            ParsedComparableRoot::Hierarchical {
                namespace: ns_a,
                segments: segs_a,
                case_insensitive: ci_a,
            },
            ParsedComparableRoot::Hierarchical {
                namespace: ns_b,
                segments: segs_b,
                case_insensitive: ci_b,
            },
        ) => {
            if ns_a != ns_b {
                return OverlapKind::None;
            }
            let ci = ci_a || ci_b;
            let seg_eq = |x: &str, y: &str| {
                if ci {
                    x.eq_ignore_ascii_case(y)
                } else {
                    x == y
                }
            };
            let min_len = segs_a.len().min(segs_b.len());
            for i in 0..min_len {
                if !seg_eq(&segs_a[i], &segs_b[i]) {
                    return OverlapKind::None;
                }
            }
            if segs_a.len() == segs_b.len() {
                OverlapKind::Equal
            } else if segs_a.len() < segs_b.len() {
                OverlapKind::Ancestor
            } else {
                OverlapKind::Descendant
            }
        }
        _ => OverlapKind::None,
    }
}

/// Produces a canonical key for a concrete file at `(root, relative_path)` so provenance loop
/// checks match files identically even when source and receive roots are nested (ADR-0006 D4).
pub fn normalized_file_location_key(root: &str, relative_path: &str) -> Option<String> {
    let parsed = parse_comparable_root(root)?;
    let unified = relative_path.replace('\\', "/");
    let rel_segs: Vec<&str> = unified
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    match parsed {
        ParsedComparableRoot::Hierarchical {
            namespace,
            mut segments,
            case_insensitive,
        } => {
            for s in rel_segs {
                segments.push(s.to_string());
            }
            let joined = if case_insensitive {
                segments
                    .into_iter()
                    .map(|s| s.to_lowercase())
                    .collect::<Vec<_>>()
                    .join("/")
            } else {
                segments.join("/")
            };
            Some(format!("{namespace}/{joined}"))
        }
        ParsedComparableRoot::OpaqueSaf(base) => {
            let joined = rel_segs
                .into_iter()
                .map(|s| s.to_lowercase())
                .collect::<Vec<_>>()
                .join("/");
            Some(format!("{base}/{joined}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_roots_overlap_detects_equal_ancestor_descendant_and_sibling() {
        assert_eq!(
            roots_overlap("/tmp/orcsync_test_a", "/tmp/orcsync_test_a/"),
            OverlapKind::Equal
        );
        assert_eq!(
            roots_overlap("/tmp/orcsync_test_a", "/tmp/orcsync_test_a/sub/deep"),
            OverlapKind::Ancestor
        );
        assert_eq!(
            roots_overlap("/tmp/orcsync_test_a/sub", "/tmp/orcsync_test_a"),
            OverlapKind::Descendant
        );
        assert_eq!(
            roots_overlap("/tmp/orcsync_test_a", "/tmp/orcsync_test_ab"),
            OverlapKind::None
        );
    }

    #[test]
    fn saf_roots_overlap_detects_nested_and_cross_volume() {
        let base = "content://com.android.externalstorage.documents/tree/primary%3ASync%2FIncoming";
        let sub = "content://com.android.externalstorage.documents/tree/primary%3ASync%2FIncoming%2FPhotos";
        let sibling = "content://com.android.externalstorage.documents/tree/primary%3ASync%2FOutgoing";
        let sdcard = "content://com.android.externalstorage.documents/tree/1234-5678%3ASync%2FIncoming";

        assert_eq!(roots_overlap(base, base), OverlapKind::Equal);
        assert_eq!(roots_overlap(base, sub), OverlapKind::Ancestor);
        assert_eq!(roots_overlap(sub, base), OverlapKind::Descendant);
        assert_eq!(roots_overlap(base, sibling), OverlapKind::None);
        assert_eq!(roots_overlap(base, sdcard), OverlapKind::None);
    }

    #[test]
    fn nested_file_location_keys_match_across_parent_and_child_roots() {
        let k1 = normalized_file_location_key("/tmp/sync_root", "Incoming/photo.jpg");
        let k2 = normalized_file_location_key("/tmp/sync_root/Incoming", "photo.jpg");
        assert_eq!(k1, k2);

        let saf1 = normalized_file_location_key(
            "content://com.android.externalstorage.documents/tree/primary%3ASync",
            "Incoming/photo.jpg",
        );
        let saf2 = normalized_file_location_key(
            "content://com.android.externalstorage.documents/tree/primary%3ASync%2FIncoming",
            "photo.jpg",
        );
        assert_eq!(saf1, saf2);
    }
}
