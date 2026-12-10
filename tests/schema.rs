//! The checked-in schema artifact must match what the crate generates,
//! byte for byte, and the generator must be deterministic — a stale
//! `schema/openbutler.schema.json` fails here before any SDK consumes it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

/// Reads the checked-in artifact; a missing file reads as empty, which
/// `schema_is_current` then reports as a mismatch.
fn checked_in() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schema/openbutler.schema.json"
    ))
    .unwrap_or_default()
}

#[test]
fn schema_is_current() {
    let generated = openbutler_protocol::schema::schema_json();
    assert_eq!(
        generated,
        checked_in(),
        "schema/openbutler.schema.json is stale — regenerate it"
    );
    assert_eq!(
        generated,
        openbutler_protocol::schema::schema_json(),
        "schema_json must be deterministic"
    );
}

/// The artifact must carry real content: a wire version, the full action
/// catalog, and the wire type definitions — an empty export that matches
/// itself byte for byte would otherwise pass `schema_is_current`.
#[test]
fn schema_artifact_is_substantive() {
    let artifact: serde_json::Value =
        serde_json::from_str(&openbutler_protocol::schema::schema_json()).unwrap_or_default();
    assert_eq!(
        artifact["wireVersion"].as_u64(),
        Some(u64::from(openbutler_protocol::DAEMON_PROTOCOL_VERSION))
    );
    let action_count = artifact["actions"].as_array().map_or(0, Vec::len);
    assert_eq!(action_count, openbutler_protocol::ACTIONS.len());
    assert!(
        artifact["definitions"].get("DaemonRequest").is_some(),
        "wire types must land in definitions"
    );
}

/// Every action entry names its payload definition, and every named
/// definition exists — the SDK generates per-action request types from
/// exactly these two facts.
#[test]
fn every_action_entry_carries_an_existing_payload_schema() {
    let artifact: serde_json::Value =
        serde_json::from_str(&openbutler_protocol::schema::schema_json()).unwrap_or_default();
    let definitions = artifact["definitions"].as_object().unwrap();
    let actions = artifact["actions"].as_array().unwrap();
    assert_eq!(actions.len(), openbutler_protocol::ACTIONS.len());
    for entry in actions {
        let payload_schema = entry
            .get("payloadSchema")
            .and_then(|value| value.as_str())
            .unwrap_or_else(|| panic!("{} misses payloadSchema", entry["name"]));
        assert!(
            definitions.contains_key(payload_schema),
            "payload definition {payload_schema} must be exported"
        );
    }
}

/// Regenerates the checked-in artifact. Run explicitly:
/// `cargo test --test schema regenerate_schema -- --ignored`
#[test]
#[ignore = "writes schema/openbutler.schema.json; run only on purpose"]
fn regenerate_schema() {
    let text = openbutler_protocol::schema::schema_json();
    let written = std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/schema/openbutler.schema.json"),
        text,
    );
    assert!(written.is_ok(), "schema write failed: {written:?}");
}
