use crate::domain::{
    CoreError, ExtractedMetadata, MetadataFieldValue, MetadataProvenance, NaiveTimestampPolicy,
    PreservedTimestamp,
};
use crate::platform::{CancellationFlag, SourceEntryDescriptor};
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use std::collections::BTreeMap;

pub const CURRENT_EXTRACTOR_VERSION: u32 = 1;
pub const MAX_METADATA_INSPECTION_BYTES: usize = 256 * 1024;
const MAX_IFD_ENTRIES: usize = 256;
const MP4_EPOCH_OFFSET_SECS: i64 = 2_082_844_800; // Seconds between 1904-01-01 and 1970-01-01

/// Extracts metadata from a bounded byte slice and merges with source descriptor metadata (Section 9).
/// Never panics or fails the scan on malformed media headers; records warnings instead.
pub fn extract_metadata_bounded(
    descriptor: &SourceEntryDescriptor,
    header_bytes: &[u8],
    cancel: &CancellationFlag,
) -> Result<ExtractedMetadata, CoreError> {
    cancel.check()?;
    let bounded = if header_bytes.len() > MAX_METADATA_INSPECTION_BYTES {
        &header_bytes[..MAX_METADATA_INSPECTION_BYTES]
    } else {
        header_bytes
    };

    let mut fields: BTreeMap<String, MetadataFieldValue> = descriptor.provider_metadata.clone();
    if !fields.contains_key("fs.mtime") {
        if let Some(ref ts) = descriptor.modified_at {
            fields.insert(
                "fs.mtime".to_string(),
                MetadataFieldValue {
                    provenance: MetadataProvenance::FilesystemMtime,
                    extractor_version: CURRENT_EXTRACTOR_VERSION,
                    timestamp: Some(ts.clone()),
                    text: None,
                },
            );
        }
    }
    if !fields.contains_key("fs.created") {
        if let Some(ref ts) = descriptor.created_at {
            fields.insert(
                "fs.created".to_string(),
                MetadataFieldValue {
                    provenance: MetadataProvenance::FilesystemCreated,
                    extractor_version: CURRENT_EXTRACTOR_VERSION,
                    timestamp: Some(ts.clone()),
                    text: None,
                },
            );
        }
    }

    let mut warnings = Vec::new();
    let mut detected_mime = None;
    let mut container_format = None;

    if bounded.starts_with(&[0xFF, 0xD8, 0xFF]) {
        detected_mime = Some("image/jpeg".to_string());
        container_format = Some("jpeg".to_string());
        parse_jpeg_exif(bounded, &mut fields, &mut warnings, cancel)?;
    } else if bounded.starts_with(b"\x89PNG\r\n\x1a\n") {
        detected_mime = Some("image/png".to_string());
        container_format = Some("png".to_string());
        parse_png_chunks(bounded, &mut fields, &mut warnings, cancel)?;
    } else if bounded.len() >= 12 && &bounded[4..8] == b"ftyp" {
        let brand = std::str::from_utf8(&bounded[8..12]).unwrap_or("isom").trim();
        let (mime, fmt) = match brand {
            "heic" | "heix" | "mif1" => ("image/heic", "heic"),
            "qt" => ("video/quicktime", "mov"),
            _ => ("video/mp4", "mp4"),
        };
        detected_mime = Some(mime.to_string());
        container_format = Some(fmt.to_string());
        parse_isobmff_boxes(bounded, &mut fields, &mut warnings, cancel)?;
    }

    Ok(ExtractedMetadata {
        extractor_version: CURRENT_EXTRACTOR_VERSION,
        detected_mime,
        container_format,
        fields,
        extraction_warnings: warnings,
    })
}

fn parse_jpeg_exif(
    data: &[u8],
    fields: &mut BTreeMap<String, MetadataFieldValue>,
    warnings: &mut Vec<String>,
    cancel: &CancellationFlag,
) -> Result<(), CoreError> {
    let mut pos = 2usize;
    let mut segments_checked = 0usize;
    while pos + 4 <= data.len() && segments_checked < 64 {
        cancel.check()?;
        segments_checked += 1;
        if data[pos] != 0xFF {
            warnings.push("Malformed JPEG marker byte".to_string());
            break;
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;
        // SOS or EOI ends header markers
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if pos + 2 > data.len() {
            warnings.push("Truncated JPEG segment length".to_string());
            break;
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        let Some(seg_end) = pos.checked_add(seg_len) else {
            warnings.push("JPEG segment length overflow".to_string());
            break;
        };
        if seg_len < 2 || seg_end > data.len() {
            warnings.push("Invalid or truncated JPEG segment payload".to_string());
            break;
        }
        let payload = &data[pos + 2..seg_end];
        if marker == 0xE1 && payload.starts_with(b"Exif\0\0") {
            let tiff = &payload[6..];
            parse_tiff_exif(tiff, fields, warnings)?;
            break;
        }
        pos = seg_end;
    }
    Ok(())
}

fn parse_tiff_exif(
    tiff: &[u8],
    fields: &mut BTreeMap<String, MetadataFieldValue>,
    warnings: &mut Vec<String>,
) -> Result<(), CoreError> {
    if tiff.len() < 8 {
        warnings.push("Truncated TIFF header in EXIF".to_string());
        return Ok(());
    }
    let little_endian = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => {
            warnings.push("Invalid TIFF byte order in EXIF".to_string());
            return Ok(());
        }
    };
    let magic = read_u16(tiff, 2, little_endian).unwrap_or(0);
    if magic != 42 {
        warnings.push("Invalid TIFF magic number in EXIF".to_string());
        return Ok(());
    }
    let Some(ifd0_offset) = read_u32(tiff, 4, little_endian) else {
        return Ok(());
    };

    let mut date_time_original: Option<String> = None;
    let mut date_time_fallback: Option<String> = None;
    let mut offset_time_original: Option<String> = None;
    let mut camera_model: Option<String> = None;
    let mut exif_sub_ifd_offset: Option<usize> = None;

    parse_ifd_entries(
        tiff,
        ifd0_offset as usize,
        little_endian,
        &mut date_time_original,
        &mut date_time_fallback,
        &mut offset_time_original,
        &mut camera_model,
        &mut exif_sub_ifd_offset,
        warnings,
    );

    if let Some(sub_offset) = exif_sub_ifd_offset {
        let mut dummy = None;
        parse_ifd_entries(
            tiff,
            sub_offset,
            little_endian,
            &mut date_time_original,
            &mut date_time_fallback,
            &mut offset_time_original,
            &mut camera_model,
            &mut dummy,
            warnings,
        );
    }

    if let Some(model) = camera_model {
        let trimmed = model.trim_matches(char::from(0)).trim().to_string();
        if !trimmed.is_empty() {
            fields.insert(
                "exif.camera_model".to_string(),
                MetadataFieldValue {
                    provenance: MetadataProvenance::ExifCameraModel,
                    extractor_version: CURRENT_EXTRACTOR_VERSION,
                    timestamp: None,
                    text: Some(trimmed),
                },
            );
        }
    }

    if let Some(raw_dt) = date_time_original.or(date_time_fallback) {
        match parse_exif_datetime(&raw_dt, offset_time_original.as_deref()) {
            Some(ts) => {
                fields.insert(
                    "exif.capture_time".to_string(),
                    MetadataFieldValue {
                        provenance: MetadataProvenance::ExifCaptureTime,
                        extractor_version: CURRENT_EXTRACTOR_VERSION,
                        timestamp: Some(ts),
                        text: None,
                    },
                );
            }
            None => warnings.push("Malformed EXIF capture timestamp".to_string()),
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn parse_ifd_entries(
    tiff: &[u8],
    offset: usize,
    le: bool,
    date_time_original: &mut Option<String>,
    date_time_fallback: &mut Option<String>,
    offset_time_original: &mut Option<String>,
    camera_model: &mut Option<String>,
    exif_sub_ifd_offset: &mut Option<usize>,
    warnings: &mut Vec<String>,
) {
    let Some(count) = read_u16(tiff, offset, le) else {
        warnings.push("Truncated EXIF IFD entry count".to_string());
        return;
    };
    let bounded_count = (count as usize).min(MAX_IFD_ENTRIES);
    for i in 0..bounded_count {
        let Some(entry_pos) = offset
            .checked_add(2)
            .and_then(|v| i.checked_mul(12).and_then(|o| v.checked_add(o)))
        else {
            warnings.push("EXIF IFD entry offset overflow".to_string());
            break;
        };
        let Some(entry_end) = entry_pos.checked_add(12) else {
            warnings.push("EXIF IFD entry end overflow".to_string());
            break;
        };
        if entry_end > tiff.len() {
            warnings.push("Truncated EXIF IFD entry".to_string());
            break;
        }
        let Some(tag) = read_u16(tiff, entry_pos, le) else {
            break;
        };
        let Some(field_type) = read_u16(tiff, entry_pos + 2, le) else {
            break;
        };
        let Some(num_values) = read_u32(tiff, entry_pos + 4, le) else {
            break;
        };
        let Some(val_offset) = read_u32(tiff, entry_pos + 8, le) else {
            break;
        };

        // Tag 0x8769 = ExifOffset (LONG = 4)
        if tag == 0x8769 && (field_type == 4 || field_type == 3) {
            *exif_sub_ifd_offset = Some(val_offset as usize);
            continue;
        }

        // ASCII strings (type 2)
        if field_type == 2 {
            let len = (num_values as usize).min(128);
            let bytes_slice = if len <= 4 {
                tiff.get(entry_pos + 8..entry_pos + 8 + len)
            } else {
                let start = val_offset as usize;
                match start.checked_add(len).filter(|&end| end <= tiff.len()) {
                    Some(end) => Some(&tiff[start..end]),
                    None => {
                        warnings.push("Out-of-bounds EXIF ASCII value offset".to_string());
                        None
                    }
                }
            };
            if let Some(raw_bytes) = bytes_slice {
                let s = String::from_utf8_lossy(raw_bytes)
                    .trim_matches('\0')
                    .trim()
                    .to_string();
                match tag {
                    0x9003 => *date_time_original = Some(s),
                    0x0132 => *date_time_fallback = Some(s),
                    0x9011 | 0x9010 => *offset_time_original = Some(s),
                    0x0110 => *camera_model = Some(s),
                    _ => {}
                }
            }
        }
    }
}

fn parse_exif_datetime(raw_dt: &str, raw_offset: Option<&str>) -> Option<PreservedTimestamp> {
    // EXIF format is typically "YYYY:MM:DD HH:MM:SS" or ISO "YYYY-MM-DD HH:MM:SS"
    let cleaned = raw_dt.trim_matches('\0').trim();
    // Guard against non-ASCII / UTF-8 replacement chars before byte-index slicing (ADR-0010 D6).
    if cleaned.len() < 19 || !cleaned.is_ascii() {
        return None;
    }
    let date_part = &cleaned[0..10].replace(':', "-");
    let time_part = &cleaned[11..19];
    let iso_naive = format!("{date_part}T{time_part}");
    let naive = NaiveDateTime::parse_from_str(&iso_naive, "%Y-%m-%dT%H:%M:%S").ok()?;

    if let Some(off_str) = raw_offset {
        let trimmed_off = off_str.trim_matches('\0').trim();
        if !trimmed_off.is_empty() {
            let full_rfc3339 = format!("{iso_naive}{trimmed_off}");
            if let Ok(with_off) = DateTime::parse_from_rfc3339(&full_rfc3339) {
                return Some(PreservedTimestamp::WithOffset(with_off));
            }
        }
    }
    // Missing timezone offset MUST NOT be guessed silently (Section 9)
    Some(PreservedTimestamp::NaiveIso(
        naive.format("%Y-%m-%dT%H:%M:%S").to_string(),
    ))
}

fn parse_png_chunks(
    data: &[u8],
    fields: &mut BTreeMap<String, MetadataFieldValue>,
    warnings: &mut Vec<String>,
    cancel: &CancellationFlag,
) -> Result<(), CoreError> {
    let mut pos = 8usize;
    let mut chunks_seen = 0usize;
    while pos + 12 <= data.len() && chunks_seen < 64 {
        cancel.check()?;
        chunks_seen += 1;
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
            as usize;
        let chunk_type = &data[pos + 4..pos + 8];
        let payload_start = pos + 8;
        let Some(payload_end) = payload_start.checked_add(len) else {
            warnings.push("PNG chunk length overflow".to_string());
            break;
        };
        if payload_end + 4 > data.len() {
            break;
        }
        let payload = &data[payload_start..payload_end];
        if chunk_type == b"eXIf" {
            parse_tiff_exif(payload, fields, warnings)?;
        } else if chunk_type == b"tIME" && payload.len() == 7 {
            let year = u16::from_be_bytes([payload[0], payload[1]]) as i32;
            let month = payload[2] as u32;
            let day = payload[3] as u32;
            let hour = payload[4] as u32;
            let min = payload[5] as u32;
            let sec = payload[6] as u32;
            if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
                if let Some(dt) = d.and_hms_opt(hour, min, sec) {
                    let utc_dt = Utc.from_utc_datetime(&dt);
                    fields.insert(
                        "media.creation_time".to_string(),
                        MetadataFieldValue {
                            provenance: MetadataProvenance::MediaContainerCreationTime,
                            extractor_version: CURRENT_EXTRACTOR_VERSION,
                            timestamp: Some(PreservedTimestamp::from_utc(utc_dt)),
                            text: None,
                        },
                    );
                }
            }
        } else if chunk_type == b"IEND" {
            break;
        }
        pos = payload_end + 4;
    }
    Ok(())
}

fn parse_isobmff_boxes(
    data: &[u8],
    fields: &mut BTreeMap<String, MetadataFieldValue>,
    warnings: &mut Vec<String>,
    cancel: &CancellationFlag,
) -> Result<(), CoreError> {
    let mut pos = 0usize;
    let mut boxes_seen = 0usize;
    while pos + 8 <= data.len() && boxes_seen < 64 {
        cancel.check()?;
        boxes_seen += 1;
        let size =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let box_type = &data[pos + 4..pos + 8];
        let Some(box_end) = pos.checked_add(size) else {
            break;
        };
        if size < 8 || box_end > data.len() {
            break;
        }
        let payload = &data[pos + 8..box_end];
        if box_type == b"moov" {
            parse_moov_children(payload, fields, warnings)?;
            break;
        }
        pos = box_end;
    }
    Ok(())
}

fn parse_moov_children(
    moov: &[u8],
    fields: &mut BTreeMap<String, MetadataFieldValue>,
    warnings: &mut Vec<String>,
) -> Result<(), CoreError> {
    let mut pos = 0usize;
    while pos + 8 <= moov.len() {
        let size =
            u32::from_be_bytes([moov[pos], moov[pos + 1], moov[pos + 2], moov[pos + 3]]) as usize;
        let box_type = &moov[pos + 4..pos + 8];
        let Some(box_end) = pos.checked_add(size) else {
            warnings.push("Box size overflow inside moov".to_string());
            break;
        };
        if size < 8 || box_end > moov.len() {
            warnings.push("Truncated box inside moov".to_string());
            break;
        }
        let payload = &moov[pos + 8..box_end];
        if box_type == b"mvhd" && payload.len() >= 16 {
            let version = payload[0];
            let creation_secs = if version == 0 {
                u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as i64
            } else if version == 1 && payload.len() >= 20 {
                u64::from_be_bytes([
                    payload[4],
                    payload[5],
                    payload[6],
                    payload[7],
                    payload[8],
                    payload[9],
                    payload[10],
                    payload[11],
                ]) as i64
            } else {
                0
            };
            if creation_secs > MP4_EPOCH_OFFSET_SECS {
                let unix_secs = creation_secs - MP4_EPOCH_OFFSET_SECS;
                if let Some(dt) = DateTime::<Utc>::from_timestamp(unix_secs, 0) {
                    fields.insert(
                        "media.creation_time".to_string(),
                        MetadataFieldValue {
                            provenance: MetadataProvenance::MediaContainerCreationTime,
                            extractor_version: CURRENT_EXTRACTOR_VERSION,
                            timestamp: Some(PreservedTimestamp::from_utc(dt)),
                            text: None,
                        },
                    );
                }
            }
            break;
        }
        pos = box_end;
    }
    Ok(())
}

fn read_u16(buf: &[u8], offset: usize, le: bool) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = buf.get(offset..end)?;
    Some(if le {
        u16::from_le_bytes([slice[0], slice[1]])
    } else {
        u16::from_be_bytes([slice[0], slice[1]])
    })
}

fn read_u32(buf: &[u8], offset: usize, le: bool) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = buf.get(offset..end)?;
    Some(if le {
        u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
    } else {
        u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]])
    })
}

/// Resolves a `PreservedTimestamp` into calendar date/time in `routing_timezone`, applying the contract's `NaiveTimestampPolicy` (Section 9).
pub fn resolve_timestamp_in_calendar_zone(
    timestamp: &PreservedTimestamp,
    naive_policy: &NaiveTimestampPolicy,
    routing_timezone: &str,
) -> Result<Option<DateTime<Tz>>, CoreError> {
    let target_tz: Tz = routing_timezone.parse().map_err(|_| {
        CoreError::new(
            crate::domain::ErrorCode::ValidationError,
            format!("Invalid IANA calendar timezone: {routing_timezone}"),
        )
    })?;

    match timestamp {
        PreservedTimestamp::WithOffset(dt_fixed) => Ok(Some(dt_fixed.with_timezone(&target_tz))),
        PreservedTimestamp::NaiveIso(raw) => {
            let naive = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S").map_err(|_| {
                CoreError::new(
                    crate::domain::ErrorCode::InvalidMetadata,
                    format!("Invalid naive ISO timestamp: {raw}"),
                )
            })?;
            match naive_policy {
                NaiveTimestampPolicy::TreatAsMissing => Ok(None),
                NaiveTimestampPolicy::AssumeUtc => {
                    let utc_dt: DateTime<FixedOffset> = Utc.from_utc_datetime(&naive).into();
                    Ok(Some(utc_dt.with_timezone(&target_tz)))
                }
                NaiveTimestampPolicy::AssumeTimezone(assumed_tz_name) => {
                    let assumed_tz: Tz = assumed_tz_name.parse().map_err(|_| {
                        CoreError::new(
                            crate::domain::ErrorCode::ValidationError,
                            format!("Invalid assumed timezone: {assumed_tz_name}"),
                        )
                    })?;
                    let localized = assumed_tz
                        .from_local_datetime(&naive)
                        .earliest()
                        .ok_or_else(|| {
                            CoreError::new(
                                crate::domain::ErrorCode::InvalidMetadata,
                                "Naive timestamp does not map to a valid local time in assumed zone",
                            )
                        })?;
                    Ok(Some(localized.with_timezone(&target_tz)))
                }
            }
        }
    }
}
