//! The pilot typed payloads parse the same wire JSON the daemon has
//! always accepted, keep the exact refusal sentences, and ignore keys
//! they do not declare (the envelope's `clientName` rides along).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::payloads::{Payload, identity::DeviceRevokePayload};
use serde_json::{Value, json};

/// A `json!` literal in the object container `Payload::parse` reads.
fn payload(value: Value) -> serde_json::Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn device_revoke_parses_wire_shape() {
    let parsed = DeviceRevokePayload::parse(&payload(json!({ "sessionId": "abc" }))).unwrap();
    assert_eq!(parsed.session_id, "abc");
}

#[test]
fn device_revoke_missing_session_keeps_exact_sentence() {
    let error = DeviceRevokePayload::parse(&payload(json!({}))).unwrap_err();
    assert_eq!(
        error.to_string(),
        "sessionId must be a non-empty string under 64 bytes."
    );
}

#[test]
fn device_revoke_ignores_unknown_keys() {
    let parsed = DeviceRevokePayload::parse(&payload(
        json!({ "sessionId": "abc", "clientName": "web", "extra": 1 }),
    ))
    .unwrap();
    assert_eq!(parsed.session_id, "abc");
}
