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
