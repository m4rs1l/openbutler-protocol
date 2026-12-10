//! The observability family's payload pins: every refusal sentence the
//! daemon has always answered, the defaults each surface takes, and
//! the split points where stamp/order validation deliberately stays
//! daemon-side so the original check order survives byte for byte.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::eventlog::LogLevel;
use openbutler_protocol::payloads::Payload;
use openbutler_protocol::payloads::observability::{
    AuditQueryPayload, EventsRetryPayload, LedgerActionsPayload, LedgerEventsPayload,
    LedgerPrunePayload, LogsQueryPayload, LogsSetLevelPayload, LogsTailPayload, UsageReportPayload,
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

// --- ledger feeds (lenient clamp passthrough) -----------------------------

#[test]
fn ledger_feeds_keep_the_raw_limit_for_the_daemons_clamp() {
    let parsed = LedgerEventsPayload::parse(&payload(json!({ "limit": 100.0 }))).unwrap();
    assert_eq!(
        parsed.limit,
        Some(json!(100.0)),
        "the clamp lives daemon-side; the wire value passes through untouched"
    );
    let parsed = LedgerEventsPayload::parse(&payload(json!({ "limit": "lots" }))).unwrap();
    assert_eq!(
        parsed.limit,
        Some(json!("lots")),
        "even a bad shape passes through"
    );
    let parsed = LedgerEventsPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.limit, None);
    let parsed = LedgerActionsPayload::parse(&payload(json!({ "limit": 5 }))).unwrap();
    assert_eq!(parsed.limit, Some(json!(5)));
}

#[test]
fn events_retry_id_sentence() {
    assert_eq!(
        sentence::<EventsRetryPayload>(json!({})),
        "eventId must be a non-empty string under 64 bytes."
    );
}

#[test]
fn ledger_prune_kind_then_duration_then_apply() {
    assert_eq!(
        sentence::<LedgerPrunePayload>(json!({})),
        "kind must be events or actions."
    );
    assert_eq!(
        sentence::<LedgerPrunePayload>(json!({ "kind": "everything" })),
        "kind must be events or actions."
    );
    assert_eq!(
        sentence::<LedgerPrunePayload>(json!({ "kind": "events" })),
        "Invalid duration \"\". Use a value like 30d, 12h, 90m, or 2w."
    );
    assert_eq!(
        sentence::<LedgerPrunePayload>(json!({ "kind": "events", "olderThan": "30d", "apply": 1 })),
        "apply must be a boolean."
    );
    let parsed = LedgerPrunePayload::parse(&payload(
        json!({ "kind": "actions", "olderThan": "12h", "apply": true }),
    ))
    .unwrap();
    assert_eq!(parsed.kind, "actions");
    assert_eq!(
        parsed.milliseconds,
        12 * 3_600_000,
        "derived, not a wire field"
    );
}

// --- usage.report ----------------------------------------------------------

#[test]
fn usage_days_and_filters() {
    assert_eq!(
        sentence::<UsageReportPayload>(json!({ "days": 0 })),
        "days must be a whole number between 1 and 3650."
    );
    assert_eq!(
        sentence::<UsageReportPayload>(json!({ "days": 100.5 })),
        "days must be a whole number between 1 and 3650."
    );
    assert_eq!(
        sentence::<UsageReportPayload>(json!({ "session": 42 })),
        "session must be a non-empty string under 512 bytes."
    );
    let parsed = UsageReportPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.days, 30, "DEFAULT_DAYS");
    let parsed = UsageReportPayload::parse(&payload(json!({ "days": 7, "model": "m" }))).unwrap();
    assert_eq!(parsed.days, 7);
    assert_eq!(parsed.model.as_deref(), Some("m"));
}

// --- logs.query ------------------------------------------------------------

#[test]
fn query_limit_strings_and_level() {
    assert_eq!(
        sentence::<LogsQueryPayload>(json!({ "limit": 0 })),
        "limit must be a whole number between 1 and 1000."
    );
    assert_eq!(
        sentence::<LogsQueryPayload>(json!({ "limit": 100.0 })),
        "limit must be a whole number between 1 and 1000.",
        "as_u64 semantics: integral floats are refused here"
    );
    assert_eq!(
        sentence::<LogsQueryPayload>(json!({ "event": "" })),
        "event must be a non-empty string under 128 bytes."
    );
    assert_eq!(
        sentence::<LogsQueryPayload>(json!({ "level": "shout" })),
        "level must be error, warn, info, debug, or trace."
    );
    let parsed = LogsQueryPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.limit, 20, "DEFAULT_LIMIT");
    assert_eq!(parsed.level, None);
    let parsed =
        LogsQueryPayload::parse(&payload(json!({ "level": "warn", "category": "agent" }))).unwrap();
    assert_eq!(parsed.level, Some(LogLevel::Warn));
}

#[test]
fn query_stamp_and_order_validation_stays_daemon_side() {
    // The original order is limit → strings → level → since → until →
    // order; `parse` owns the first three and refuses nothing later.
    let parsed = LogsQueryPayload::parse(&payload(json!({
        "since": "not-a-stamp",
        "order": "sideways"
    })))
    .unwrap();
    assert_eq!(parsed.since.as_deref(), Some("not-a-stamp"));
    assert_eq!(parsed.order.as_deref(), Some("sideways"));
}

// --- logs.set-level --------------------------------------------------------

#[test]
fn set_level_category_level_and_the_empty_combo() {
    // An absent category is fine; the level is what a bare payload is
    // missing — the daemon's `set_level` answers with the level
    // refusal before any combo check.
    assert_eq!(
        sentence::<LogsSetLevelPayload>(json!({})),
        "level must be error, warn, info, debug, or trace."
    );
    assert_eq!(
        sentence::<LogsSetLevelPayload>(json!({ "category": "Agent.X" })),
        "category must be a single lowercase segment under 64 bytes, without a dot."
    );
    assert_eq!(
        sentence::<LogsSetLevelPayload>(json!({ "category": "agent" })),
        "level must be error, warn, info, debug, or trace."
    );
    assert_eq!(
        sentence::<LogsSetLevelPayload>(json!({ "level": "shout" })),
        "level must be error, warn, info, debug, or trace."
    );
    let parsed =
        LogsSetLevelPayload::parse(&payload(json!({ "category": "agent", "level": "debug" })))
            .unwrap();
    assert_eq!(parsed.category.as_deref(), Some("agent"));
    assert_eq!(parsed.level, Some(LogLevel::Debug));
    // A null level clears a category's threshold — only with a category.
    let parsed =
        LogsSetLevelPayload::parse(&payload(json!({ "category": "agent", "level": null })))
            .unwrap();
    assert_eq!(parsed.level, None);
}

// --- logs.tail -------------------------------------------------------------

#[test]
fn tail_lines_sentence_and_the_lenient_rest() {
    assert_eq!(
        sentence::<LogsTailPayload>(json!({ "lines": 0 })),
        "lines must be a whole number between 1 and 100000."
    );
    assert_eq!(
        sentence::<LogsTailPayload>(json!({ "lines": "many" })),
        "lines must be a whole number between 1 and 100000."
    );
    let parsed = LogsTailPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.lines, 100, "the tail default");
    // file/level/event/format validate daemon-side (the platform path
    // check and the logging level live there); parse extracts them
    // leniently for the schema.
    let parsed = LogsTailPayload::parse(&payload(json!({
        "file": 42,
        "level": "loud",
        "event": 1,
        "format": "csv"
    })))
    .unwrap();
    assert_eq!(parsed.file, None, "wrong type extracts as absent");
    assert_eq!(parsed.level.as_deref(), Some("loud"));
}

// --- audit.query -----------------------------------------------------------

#[test]
fn audit_limit_and_text_filters_before_the_stamps() {
    assert_eq!(
        sentence::<AuditQueryPayload>(json!({ "limit": 0 })),
        "limit must be a whole number between 1 and 1000."
    );
    assert_eq!(
        sentence::<AuditQueryPayload>(json!({ "limit": 100.0 })),
        "limit must be a whole number between 1 and 1000."
    );
    assert_eq!(
        sentence::<AuditQueryPayload>(json!({ "event": "" })),
        "event must be a non-empty string under 128 bytes."
    );
    assert_eq!(
        sentence::<AuditQueryPayload>(json!({ "actor": "x".repeat(129) })),
        "actor must be a non-empty string under 128 bytes."
    );
    let parsed = AuditQueryPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.limit, 20, "the audit default");
    // since/until/order validate after the text filters, daemon-side.
    let parsed = AuditQueryPayload::parse(&payload(json!({
        "since": "yesterday",
        "order": "sideways"
    })))
    .unwrap();
    assert_eq!(parsed.since.as_deref(), Some("yesterday"));
    assert_eq!(parsed.order.as_deref(), Some("sideways"));
}
