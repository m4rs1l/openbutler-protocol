//! The identity/admin family's payload pins: the exact refusal
//! sentences the daemon has always answered, now produced by
//! `Payload::parse`, the duration grammar `sessions.prune` shares with
//! `ledger.prune`, and the loose shapes whose deep validation stays
//! with the code that owns it (settings.setup's wizard, the sandbox's
//! op ladder).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::payloads::Payload;
use openbutler_protocol::payloads::identity::{
    AgentComputerOp, BackupDeletePayload, BackupRestorePayload, KeysAddPayload,
    SessionsPrunePayload, SetAgentComputerPayload, SetBackupSchedulePayload, SetListenPayload,
    SetTrustedPathsPayload, SetUpdatePayload, SettingsSetupPayload, StatusPayload, StopPayload,
    UserAddPayload, UserPasswdPayload,
};
use serde_json::{Value, json};

/// A `json!` literal in the object container `Payload::parse` reads.
fn payload(value: Value) -> serde_json::Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn sentence<T: Payload>(value: Value) -> String {
    T::parse(&payload(value))
        .err()
        .unwrap_or_else(|| panic!("expected a refusal"))
        .to_string()
}

#[test]
fn status_actions_array_shape() {
    assert_eq!(
        sentence::<StatusPayload>(json!({ "actions": "all" })),
        "actions must be an array of action names."
    );
    assert_eq!(
        sentence::<StatusPayload>(json!({ "actions": ["ok", 1] })),
        "actions must be an array of action names."
    );
    let parsed = StatusPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.actions, None, "absent means no known-actions list");
    let parsed = StatusPayload::parse(&payload(json!({ "actions": null }))).unwrap();
    assert_eq!(parsed.actions, None, "null means no known-actions list");
    let parsed = StatusPayload::parse(&payload(json!({ "actions": ["a", "b"] }))).unwrap();
    assert_eq!(parsed.actions, Some(vec!["a".to_owned(), "b".to_owned()]));
}

// --- user.* ---------------------------------------------------------------

#[test]
fn user_add_order_and_sentences() {
    assert_eq!(
        sentence::<UserAddPayload>(json!({})),
        "username must be a non-empty string under 256 bytes."
    );
    assert_eq!(
        sentence::<UserAddPayload>(json!({ "username": "u" })),
        "password must be a non-empty string under 4096 bytes."
    );
    assert_eq!(
        sentence::<UserAddPayload>(json!({ "username": "u", "password": "p" })),
        "role must be a non-empty string under 64 bytes."
    );
    let parsed = UserAddPayload::parse(&payload(
        json!({ "username": "u", "password": "p", "role": "admin" }),
    ))
    .unwrap();
    assert_eq!(parsed.username, "u");
    assert_eq!(parsed.role, "admin");
}

#[test]
fn user_passwd_current_before_next() {
    assert_eq!(
        sentence::<UserPasswdPayload>(json!({})),
        "current must be a non-empty string under 4096 bytes."
    );
    assert_eq!(
        sentence::<UserPasswdPayload>(json!({ "current": "c" })),
        "next must be a non-empty string under 4096 bytes."
    );
}

// --- keys.* ---------------------------------------------------------------

#[test]
fn keys_add_provider_then_the_key_array() {
    assert_eq!(
        sentence::<KeysAddPayload>(json!({})),
        "provider must be a non-empty string under 128 bytes."
    );
    assert_eq!(
        sentence::<KeysAddPayload>(json!({ "provider": "p" })),
        "keys must be an array of strings."
    );
    assert_eq!(
        sentence::<KeysAddPayload>(json!({ "provider": "p", "keys": "x" })),
        "keys must be an array of strings."
    );
    let many: Vec<Value> = (0..33).map(|i| json!(format!("k{i}"))).collect();
    assert_eq!(
        sentence::<KeysAddPayload>(json!({ "provider": "p", "keys": many })),
        "keys must carry at most 32 entries."
    );
    assert_eq!(
        sentence::<KeysAddPayload>(json!({
            "provider": "p",
            "keys": ["a".repeat(8193)]
        })),
        "a key is longer than a credential can be."
    );
    let parsed =
        KeysAddPayload::parse(&payload(json!({ "provider": "p", "keys": [" k1 ", ""] }))).unwrap();
    assert_eq!(parsed.keys, vec![" k1 ".to_owned(), String::new()]);
}

// --- stop / sessions.prune ------------------------------------------------

#[test]
fn stop_restart_sentence_and_default() {
    assert_eq!(
        sentence::<StopPayload>(json!({ "restart": "yes" })),
        "restart must be a boolean."
    );
    let parsed = StopPayload::parse(&payload(json!({}))).unwrap();
    assert!(!parsed.restart, "absent means an ordinary stop");
}

#[test]
fn prune_duration_grammar_and_apply() {
    assert_eq!(
        sentence::<SessionsPrunePayload>(json!({ "olderThan": "abc" })),
        "Invalid duration \"abc\". Use a value like 30d, 12h, 90m, or 2w."
    );
    assert_eq!(
        sentence::<SessionsPrunePayload>(json!({})),
        "Invalid duration \"\". Use a value like 30d, 12h, 90m, or 2w."
    );
    assert_eq!(
        sentence::<SessionsPrunePayload>(json!({ "olderThan": "30d", "apply": "yes" })),
        "apply must be a boolean."
    );
    let parsed =
        SessionsPrunePayload::parse(&payload(json!({ "olderThan": " 2W ", "apply": true })))
            .unwrap();
    assert_eq!(parsed.older_than, " 2W ");
    assert!(parsed.apply, "the grammar trims and lowercases itself");
    assert!(
        openbutler_protocol::payload::parse_duration("2w").is_some(),
        "the shared grammar accepts the documented forms"
    );
}

// --- settings surfaces ----------------------------------------------------

#[test]
fn listen_shape_covers_missing_and_non_string() {
    assert_eq!(
        sentence::<SetListenPayload>(json!({})),
        "listen must be a host:port address or null."
    );
    assert_eq!(
        sentence::<SetListenPayload>(json!({ "listen": true })),
        "listen must be a host:port address or null."
    );
    let parsed = SetListenPayload::parse(&payload(json!({ "listen": null }))).unwrap();
    assert_eq!(parsed.listen, None, "null clears");
    let parsed = SetListenPayload::parse(&payload(json!({ "listen": "127.0.0.1:9" }))).unwrap();
    assert_eq!(parsed.listen.as_deref(), Some("127.0.0.1:9"));
}

#[test]
fn agent_computer_op_shape_covers_missing_unknown_and_non_string() {
    assert_eq!(
        sentence::<SetAgentComputerPayload>(json!({})),
        "op must be enable, disable, or remove."
    );
    assert_eq!(
        sentence::<SetAgentComputerPayload>(json!({ "op": "bogus" })),
        "op must be enable, disable, or remove."
    );
    assert_eq!(
        sentence::<SetAgentComputerPayload>(json!({ "op": true })),
        "op must be enable, disable, or remove."
    );
    for (word, expected) in [
        ("enable", AgentComputerOp::Enable),
        ("disable", AgentComputerOp::Disable),
        ("remove", AgentComputerOp::Remove),
    ] {
        let parsed = SetAgentComputerPayload::parse(&payload(json!({ "op": word }))).unwrap();
        assert_eq!(parsed.op, expected, "{word} parses");
    }
}

#[test]
fn backup_id_shape_covers_missing_empty_and_non_string() {
    for value in [json!({}), json!({ "id": "" }), json!({ "id": true })] {
        assert_eq!(
            sentence::<BackupDeletePayload>(value.clone()),
            "id must be a non-empty string under 64 bytes."
        );
        assert_eq!(
            sentence::<BackupRestorePayload>(value),
            "id must be a non-empty string under 64 bytes."
        );
    }
    let parsed =
        BackupDeletePayload::parse(&payload(json!({ "id": "20261211-053120-a3f9" }))).unwrap();
    assert_eq!(parsed.id, "20261211-053120-a3f9");
}

#[test]
fn backup_schedule_shape_covers_enabled_and_every_seconds() {
    assert_eq!(
        sentence::<SetBackupSchedulePayload>(json!({})),
        "enabled must be a boolean."
    );
    assert_eq!(
        sentence::<SetBackupSchedulePayload>(json!({ "enabled": true, "everySeconds": "daily" })),
        "everySeconds must be a whole number of seconds."
    );
    assert_eq!(
        sentence::<SetBackupSchedulePayload>(json!({ "enabled": true, "everySeconds": -5 })),
        "everySeconds must be a whole number of seconds."
    );
    let parsed = SetBackupSchedulePayload::parse(&payload(json!({ "enabled": true }))).unwrap();
    assert!(parsed.enabled);
    assert_eq!(
        parsed.every_seconds, None,
        "absent interval: the daemon default"
    );
    let parsed = SetBackupSchedulePayload::parse(&payload(
        json!({ "enabled": false, "everySeconds": 3600 }),
    ))
    .unwrap();
    assert!(!parsed.enabled);
    assert_eq!(parsed.every_seconds, Some(3600));
}

#[test]
fn update_enabled_is_required_boolean() {
    assert_eq!(
        sentence::<SetUpdatePayload>(json!({})),
        "enabled must be a boolean."
    );
}

#[test]
fn trusted_paths_three_sentences_and_null_clear() {
    assert_eq!(
        sentence::<SetTrustedPathsPayload>(json!({})),
        "paths must be a list of absolute paths or null."
    );
    assert_eq!(
        sentence::<SetTrustedPathsPayload>(json!({ "paths": "x" })),
        "paths must be a list of absolute paths or null."
    );
    assert_eq!(
        sentence::<SetTrustedPathsPayload>(json!({ "paths": [""] })),
        "paths entries must be non-empty."
    );
    assert_eq!(
        sentence::<SetTrustedPathsPayload>(json!({ "paths": ["relative/path"] })),
        "paths entries must be absolute (got \"relative/path\")."
    );
    let parsed = SetTrustedPathsPayload::parse(&payload(json!({ "paths": null }))).unwrap();
    assert!(parsed.paths.is_empty(), "null clears");
}

#[test]
fn settings_setup_is_shape_only_the_daemon_parses_deep() {
    let parsed = SettingsSetupPayload::parse(&payload(json!({
        "providers": [{ "id": "openrouter" }],
        "removeProviders": ["legacy"]
    })))
    .unwrap();
    assert!(parsed.providers.is_array());
    assert_eq!(parsed.remove_providers, ["legacy"]);
    let parsed = SettingsSetupPayload::parse(&payload(json!({}))).unwrap();
    assert!(parsed.providers.is_null(), "absent providers stay null");
    assert!(parsed.remove_providers.is_empty());
    assert_eq!(
        SettingsSetupPayload::parse(&payload(json!({ "removeProviders": "x" })))
            .expect_err("wrong shape refuses")
            .to_string(),
        "removeProviders must be an array of at most 32 provider ids."
    );
}

#[test]
fn sandbox_op_extracts_leniently() {
    let parsed =
        openbutler_protocol::payloads::identity::SandboxPayload::parse(&payload(json!({})))
            .unwrap();
    assert_eq!(parsed.op, "", "the ladder refuses unknown ops itself");
    let parsed = openbutler_protocol::payloads::identity::SandboxPayload::parse(&payload(json!({
        "op": "create"
    })))
    .unwrap();
    assert_eq!(parsed.op, "create");
}

// --- empty payloads -------------------------------------------------------

#[test]
fn empty_payload_actions_ignore_anything_they_are_given() {
    use openbutler_protocol::payloads::identity::{
        AboutReportPayload, AdminBackupPayload, AuthLogoutPayload, ConfigReportPayload,
        DaemonDisablePayload, DaemonEnablePayload, DaemonUpdatePayload, KeysListPayload,
        SettingsReloadPayload, StatusPayload, UserListPayload, WhoamiPayload,
    };
    let junk = payload(json!({ "whatever": [1, 2, 3] }));
    assert!(StatusPayload::parse(&junk).is_ok());
    assert!(WhoamiPayload::parse(&junk).is_ok());
    assert!(AboutReportPayload::parse(&junk).is_ok());
    assert!(ConfigReportPayload::parse(&junk).is_ok());
    assert!(KeysListPayload::parse(&junk).is_ok());
    assert!(UserListPayload::parse(&junk).is_ok());
    assert!(AuthLogoutPayload::parse(&junk).is_ok());
    assert!(AdminBackupPayload::parse(&junk).is_ok());
    assert!(DaemonEnablePayload::parse(&junk).is_ok());
    assert!(DaemonUpdatePayload::parse(&junk).is_ok());
    assert!(DaemonDisablePayload::parse(&junk).is_ok());
    assert!(SettingsReloadPayload::parse(&junk).is_ok());
}
