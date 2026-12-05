#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The client-side storage records: exact round-trip, tolerance for a legacy
//! record that still carries the account (it moved to `AccountFile`) and for
//! a newer client's extra keys, and a decode error when the target itself is
//! missing.

use openbutler_protocol::{
    ACCOUNT_FILE_VERSION, AccountFile, BACKEND_TARGET_VERSION, BackendTarget,
};
use serde_json::json;

#[test]
fn backend_target_round_trips_with_camel_case_keys() {
    let target = BackendTarget::new("100.64.0.5", 45280, "laptop", "2026-11-27T09:00:00.000Z");
    assert_eq!(target.version, BACKEND_TARGET_VERSION);

    let value = serde_json::to_value(&target).expect("serializes");
    assert_eq!(
        value,
        json!({
            "version": 1,
            "host": "100.64.0.5",
            "port": 45280,
            "device": "laptop",
            "savedAt": "2026-11-27T09:00:00.000Z",
        })
    );

    let parsed: BackendTarget = serde_json::from_value(value).expect("parses");
    assert_eq!(parsed, target);
}

#[test]
fn a_legacy_record_that_still_carries_the_account_parses() {
    // The username moved out to `AccountFile`; an old backend.json keeps
    // loading (the unknown key is ignored) so no migration is forced.
    let parsed: BackendTarget = serde_json::from_value(json!({
        "version": 1,
        "host": "100.64.0.5",
        "port": 45280,
        "username": "owner",
        "device": "phone",
        "savedAt": "2026-11-27T09:00:00.000Z",
    }))
    .expect("a legacy record must not refuse the target");
    assert_eq!(parsed.host, "100.64.0.5");
    assert_eq!(parsed.device, "phone");
}

#[test]
fn unknown_keys_from_a_newer_client_are_ignored() {
    let parsed: BackendTarget = serde_json::from_value(json!({
        "version": 1,
        "host": "100.64.0.5",
        "port": 45280,
        "device": "phone",
        "savedAt": "2026-11-27T09:00:00.000Z",
        "futureField": { "anything": true },
    }))
    .expect("unknown keys must not refuse the record");
    assert_eq!(parsed.host, "100.64.0.5");
    assert_eq!(parsed.device, "phone");
}

#[test]
fn a_record_without_a_target_is_a_decode_error() {
    let error = serde_json::from_value::<BackendTarget>(json!({
        "version": 1,
        "device": "phone",
        "savedAt": "2026-11-27T09:00:00.000Z",
    }))
    .expect_err("a missing host must not parse");
    assert!(
        error.to_string().contains("host"),
        "the error names the missing field: {error}"
    );
}

#[test]
fn account_file_round_trips_with_camel_case_keys() {
    let account = AccountFile::new("owner", "2026-11-27T09:00:00.000Z");
    assert_eq!(account.version, ACCOUNT_FILE_VERSION);

    let value = serde_json::to_value(&account).expect("serializes");
    assert_eq!(
        value,
        json!({
            "version": 1,
            "username": "owner",
            "savedAt": "2026-11-27T09:00:00.000Z",
        })
    );

    let parsed: AccountFile = serde_json::from_value(value).expect("parses");
    assert_eq!(parsed, account);
}
