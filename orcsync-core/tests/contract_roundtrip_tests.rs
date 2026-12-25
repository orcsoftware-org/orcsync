//! ADR-0004 Phase 1: Rust-side golden contract round-trip and exhaustiveness verification.
//!
//! Verifies that:
//! 1. Every request in `spec/contracts/management_golden.json` deserializes cleanly via real
//!    `serde_json::from_str::<ManagementRequest>`.
//! 2. Every response in `spec/contracts/management_golden.json` deserializes cleanly via real
//!    `serde_json::from_str::<ManagementResponse>`.
//! 3. Every `ManagementRequest` `cmd` tag and every `ManagementResponse` `status` tag defined in
//!    `spec/contracts/management.schema.json` has a corresponding golden fixture (zero uncovered variants).

use orcsync_core::management::{ManagementRequest, ManagementResponse, SequencedManagementEvent};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .join("spec")
        .join("contracts")
}

fn collect_tagged_const_values(def: &Value, tag_key: &str) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    if let Some(variants) = def.get("oneOf").or_else(|| def.get("anyOf")).and_then(|v| v.as_array()) {
        for variant in variants {
            if let Some(prop) = variant.get("properties").and_then(|p| p.get(tag_key)) {
                if let Some(c) = prop.get("const").and_then(|v| v.as_str()) {
                    tags.insert(c.to_string());
                } else if let Some(arr) = prop.get("enum").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            tags.insert(s.to_string());
                        }
                    }
                }
            }
        }
    }
    tags
}

#[test]
fn golden_requests_and_responses_roundtrip_and_cover_entire_schema() {
    let dir = contracts_dir();
    let schema_raw = std::fs::read_to_string(dir.join("management.schema.json"))
        .expect("management.schema.json must exist; run `cargo run --features contract-schema --bin export_contracts`");
    let golden_raw = std::fs::read_to_string(dir.join("management_golden.json"))
        .expect("management_golden.json must exist");

    let schema: Value = serde_json::from_str(&schema_raw).expect("valid schema JSON");
    let golden: Value = serde_json::from_str(&golden_raw).expect("valid golden JSON");

    let defs = schema
        .get("$defs")
        .or_else(|| schema.get("definitions"))
        .expect("schema must contain $defs or definitions");

    let schema_req_cmds = collect_tagged_const_values(
        defs.get("ManagementRequest").expect("ManagementRequest in schema"),
        "cmd",
    );
    let schema_resp_statuses = collect_tagged_const_values(
        defs.get("ManagementResponse").expect("ManagementResponse in schema"),
        "status",
    );

    assert!(
        schema_req_cmds.len() >= 70,
        "expected >= 70 ManagementRequest variants in schema, found {}",
        schema_req_cmds.len()
    );
    assert!(
        schema_resp_statuses.len() >= 50,
        "expected >= 50 ManagementResponse variants in schema, found {}",
        schema_resp_statuses.len()
    );

    let requests = golden["requests"]
        .as_array()
        .expect("golden requests array");
    let mut golden_req_cmds = BTreeSet::new();
    for item in requests {
        let cmd = item["cmd"].as_str().expect("request cmd").to_string();
        let raw = serde_json::to_string(item).unwrap();
        let parsed: ManagementRequest = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("Failed to deserialize golden request '{cmd}': {e}\n{raw}"));
        let reserialized = serde_json::to_value(&parsed).unwrap();
        assert_eq!(reserialized["cmd"].as_str(), Some(cmd.as_str()));
        golden_req_cmds.insert(cmd);
    }

    let responses = golden["responses"]
        .as_array()
        .expect("golden responses array");
    let mut golden_resp_statuses = BTreeSet::new();
    for item in responses {
        let status = item["status"].as_str().expect("response status").to_string();
        let raw = serde_json::to_string(item).unwrap();
        let parsed: ManagementResponse = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("Failed to deserialize golden response '{status}': {e}\n{raw}"));
        let reserialized = serde_json::to_value(&parsed).unwrap();
        assert_eq!(reserialized["status"].as_str(), Some(status.as_str()));
        golden_resp_statuses.insert(status);
    }

    let schema_event_types = collect_tagged_const_values(
        defs.get("CoreEventPayload").expect("CoreEventPayload in schema"),
        "type",
    );
    let events = golden["events"]
        .as_array()
        .expect("golden events array");
    let mut golden_event_types = BTreeSet::new();
    for item in events {
        let ev_type = item["payload"]["type"]
            .as_str()
            .expect("event payload type")
            .to_string();
        let raw = serde_json::to_string(item).unwrap();
        let parsed: SequencedManagementEvent = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!("Failed to deserialize golden event '{ev_type}': {e}\n{raw}")
        });
        let reserialized = serde_json::to_value(&parsed).unwrap();
        assert_eq!(
            reserialized["payload"]["type"].as_str(),
            Some(ev_type.as_str())
        );
        golden_event_types.insert(ev_type);
    }

    assert_eq!(
        golden_req_cmds, schema_req_cmds,
        "golden requests must cover 100% of ManagementRequest schema variants"
    );
    assert_eq!(
        golden_resp_statuses, schema_resp_statuses,
        "golden responses must cover 100% of ManagementResponse schema variants"
    );
    assert_eq!(
        golden_event_types, schema_event_types,
        "golden events must cover 100% of CoreEventPayload schema variants"
    );
}
