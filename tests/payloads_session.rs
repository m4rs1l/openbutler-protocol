//! Session-family payload pins: every refusal sentence the daemon has
//! always answered, now produced by `Payload::parse`, plus the lenient
//! fields whose validation deliberately stays in the daemon's branch
//! logic. The float pins matter: `require_integer` accepts integral
//! floats (`limit: 100.0`), while attach's hand-rolled `as_i64` window
//! refuses them (`entriesWindow: 100.0`) — both behaviors are the wire.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::payloads::Payload;
use openbutler_protocol::payloads::session::{
    AttachPayload, SessionAnswerPayload, SessionApprovePayload, SessionCommandPayload,
    SessionCompactPayload, SessionFindAttachmentPayload, SessionLoadPayload, SessionNewPayload,
    SessionQueuePayload, SessionSearchPayload, SessionSelectModelPayload, SessionSendPayload,
    SessionStopPayload,
};
use openbutler_protocol::runtime::LocalClientKind;
use openbutler_protocol::session::EntriesRangeRequest;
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

// --- session.search -------------------------------------------------------

#[test]
fn search_missing_query_keeps_exact_sentence() {
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({})),
        "query must be a non-empty string under 500 bytes."
    );
}

#[test]
fn search_whitespace_query_is_the_same_refusal() {
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({ "query": "   " })),
        "query must be a non-empty string under 500 bytes."
    );
}

#[test]
fn search_query_is_trimmed_and_defaults_apply() {
    let parsed = SessionSearchPayload::parse(&payload(json!({ "query": "  ok  " }))).unwrap();
    assert_eq!(parsed.query, "ok");
    assert_eq!(parsed.limit, 8, "DEFAULT_LIMIT");
    assert_eq!(parsed.offset, 0);
    assert!(!parsed.include_outputs);
}

#[test]
fn search_limit_accepts_integral_floats_like_require_integer() {
    let parsed =
        SessionSearchPayload::parse(&payload(json!({ "query": "q", "limit": 10.0 }))).unwrap();
    assert_eq!(parsed.limit, 10);
}

#[test]
fn search_limit_fractional_and_out_of_range_keep_exact_sentences() {
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({ "query": "q", "limit": 100.5 })),
        "limit must be an integer between 1 and 50."
    );
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({ "query": "q", "limit": 0 })),
        "limit must be an integer between 1 and 50."
    );
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({
            "query": "q",
            "offset": 9_007_199_254_740_992_u64
        })),
        "offset must be an integer between 0 and 9007199254740991."
    );
}

#[test]
fn search_include_outputs_must_be_a_boolean() {
    assert_eq!(
        sentence::<SessionSearchPayload>(json!({ "query": "q", "includeOutputs": "yes" })),
        "includeOutputs must be a boolean."
    );
}

// --- attach (the six position-stable top fields) --------------------------

#[test]
fn attach_client_kind_closed_set() {
    assert_eq!(
        sentence::<AttachPayload>(json!({ "clientKind": "cli" })),
        "clientKind must be terminal or web."
    );
    let parsed = AttachPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(
        parsed.client_kind,
        LocalClientKind::Terminal,
        "absent means terminal"
    );
}

#[test]
fn attach_entries_window_refuses_integral_floats_as_i64_does() {
    // The daemon's window check is `as_i64`, not `require_integer`:
    // 100.0 has always been refused here, and stays refused.
    assert_eq!(
        sentence::<AttachPayload>(json!({ "clientKind": "web", "entriesWindow": 100.0 })),
        "entriesWindow must be an integer between 1 and 2000."
    );
    assert_eq!(
        sentence::<AttachPayload>(json!({ "clientKind": "web", "entriesWindow": 0 })),
        "entriesWindow must be an integer between 1 and 2000."
    );
}

#[test]
fn attach_entries_window_is_ignored_for_non_web_clients() {
    let parsed = AttachPayload::parse(&payload(
        json!({ "clientKind": "terminal", "entriesWindow": 0 }),
    ))
    .unwrap();
    assert_eq!(parsed.entries_window, None);
    let parsed = AttachPayload::parse(&payload(json!({ "clientKind": "web" }))).unwrap();
    assert_eq!(parsed.entries_window, None, "absent means no window");
}

#[test]
fn attach_workspace_root_string_gate_then_absolute_sentence() {
    assert_eq!(
        sentence::<AttachPayload>(json!({ "workspaceRoot": 42 })),
        "workspaceRoot must be a non-empty string under 32768 bytes."
    );
    assert_eq!(
        sentence::<AttachPayload>(json!({ "workspaceRoot": "not/absolute" })),
        "workspaceRoot must be an absolute path on this host (got \"not/absolute\"). \
         Omit workspaceRoot to use this host's default workspace."
    );
    let parsed = AttachPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.workspace_root, None);
    // A client-machine root may speak the other platform's syntax:
    // absolute in either spelling passes, on any host platform.
    for root in [r"C:\work\project", "C:/work/project", r"\\host\share"] {
        let parsed = AttachPayload::parse(&payload(json!({ "workspaceRoot": root }))).unwrap();
        assert_eq!(parsed.workspace_root.as_deref(), Some(root));
    }
}

#[test]
fn attach_origin_id_ascii_gate() {
    assert_eq!(
        sentence::<AttachPayload>(json!({ "originId": "é" })),
        "originId must be ASCII."
    );
    assert_eq!(
        sentence::<AttachPayload>(json!({ "originId": 42 })),
        "originId must be a non-empty string under 64 bytes."
    );
}

#[test]
fn attach_provider_model_pair_extracts_when_present() {
    let parsed = AttachPayload::parse(&payload(json!({
        "providerId": "vercel",
        "modelId": "xiaomi/mimo-v2.6-flash"
    })))
    .unwrap();
    assert_eq!(parsed.provider_id.as_deref(), Some("vercel"));
    assert_eq!(parsed.model_id.as_deref(), Some("xiaomi/mimo-v2.6-flash"));
    let parsed = AttachPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.provider_id, None);
    assert_eq!(parsed.model_id, None);
}

#[test]
fn attach_boolean_fields_keep_their_sentences() {
    assert_eq!(
        sentence::<AttachPayload>(json!({ "isolatedSession": "yes" })),
        "isolatedSession must be a boolean."
    );
    assert_eq!(
        sentence::<AttachPayload>(json!({ "newChatSession": false })),
        "newChatSession must be true."
    );
}

#[test]
fn attach_branch_fields_extract_leniently_and_validation_stays_daemon_side() {
    let parsed = AttachPayload::parse(&payload(json!({
        "chatSessionId": 42,
        "scheduleId": "sch-1",
        "projectId": null
    })))
    .unwrap();
    assert_eq!(
        parsed.chat_session_id, None,
        "wrong type extracts as absent"
    );
    assert_eq!(parsed.schedule_id.as_deref(), Some("sch-1"));
    assert_eq!(parsed.project_id, None, "null means no project");
}

// --- session.load / find-attachment / entries-range -----------------------

#[test]
fn load_missing_session_id_sentence() {
    assert_eq!(
        sentence::<SessionLoadPayload>(json!({})),
        "sessionId must be a non-empty string under 64 bytes."
    );
}

#[test]
fn find_attachment_missing_id_sentence() {
    assert_eq!(
        sentence::<SessionFindAttachmentPayload>(json!({})),
        "attachmentId must be a non-empty string under 128 bytes."
    );
}

#[test]
fn entries_range_keeps_its_existing_parser_and_float_semantics() {
    assert_eq!(
        sentence::<EntriesRangeRequest>(json!({ "limit": 0 })),
        "limit must be an integer between 1 and 200."
    );
    let parsed = EntriesRangeRequest::parse(&payload(json!({ "before": 100.0 }))).unwrap();
    assert_eq!(parsed.before, Some(100), "require_integer accepts 100.0");
    assert_eq!(parsed.limit, 50, "DEFAULT_ENTRIES_LIMIT");
}

// --- session.new / send / approve / stop / compact / queue / answer ------

#[test]
fn new_project_id_shape() {
    assert_eq!(
        sentence::<SessionNewPayload>(json!({ "projectId": 42 })),
        "Invalid project ID."
    );
    let parsed = SessionNewPayload::parse(&payload(json!({ "projectId": null }))).unwrap();
    assert_eq!(parsed.project_id, None);
}

#[test]
fn send_message_defaults_to_null_and_never_refuses() {
    let parsed = SessionSendPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.message, Value::Null);
    let parsed = SessionSendPayload::parse(&payload(json!({ "message": 42 }))).unwrap();
    assert_eq!(
        parsed.message,
        json!(42),
        "shape only; the daemon parses it"
    );
}

#[test]
fn approve_decision_closed_set_before_the_id() {
    assert_eq!(
        sentence::<SessionApprovePayload>(json!({ "approvalId": "a-1" })),
        "Approval decision must be allow, deny, or always."
    );
    assert_eq!(
        sentence::<SessionApprovePayload>(json!({ "decision": "maybe" })),
        "Approval decision must be allow, deny, or always."
    );
    assert_eq!(
        sentence::<SessionApprovePayload>(json!({ "decision": "allow" })),
        "approvalId must be a non-empty string under 64 bytes."
    );
    let parsed =
        SessionApprovePayload::parse(&payload(json!({ "decision": "deny", "approvalId": "a" })))
            .unwrap();
    assert!(!parsed.decision, "deny resolves to false");
}

#[test]
fn stop_keep_queue_is_lenient() {
    let parsed = SessionStopPayload::parse(&payload(json!({ "keepQueue": "yes" }))).unwrap();
    assert_eq!(
        parsed.keep_queue, None,
        "non-bool reads as absent, no refusal"
    );
    let parsed = SessionStopPayload::parse(&payload(json!({ "keepQueue": true }))).unwrap();
    assert_eq!(parsed.keep_queue, Some(true));
}

#[test]
fn compact_recovery_sentence_and_default() {
    assert_eq!(
        sentence::<SessionCompactPayload>(json!({ "recovery": 42 })),
        "recovery must be a boolean."
    );
    let parsed = SessionCompactPayload::parse(&payload(json!({}))).unwrap();
    assert!(!parsed.recovery);
}

#[test]
fn queue_order_and_closed_action_set() {
    assert_eq!(
        sentence::<SessionQueuePayload>(json!({})),
        "sessionId must be a non-empty string under 64 bytes."
    );
    assert_eq!(
        sentence::<SessionQueuePayload>(json!({ "sessionId": "s" })),
        "messageId must be a non-empty string under 64 bytes."
    );
    assert_eq!(
        sentence::<SessionQueuePayload>(json!({ "sessionId": "s", "messageId": "m" })),
        "Invalid queue action."
    );
    let parsed = SessionQueuePayload::parse(&payload(
        json!({ "sessionId": "s", "messageId": "m", "queueAction": "steer" }),
    ))
    .unwrap();
    assert_eq!(parsed.queue_action, "steer");
}

#[test]
fn answer_shapes_and_limits() {
    assert_eq!(
        sentence::<SessionAnswerPayload>(json!({})),
        "questionId must be a non-empty string under 64 bytes."
    );
    assert_eq!(
        sentence::<SessionAnswerPayload>(json!({ "questionId": "q", "answer": 42 })),
        "answer must be a string or null."
    );
    assert_eq!(
        sentence::<SessionAnswerPayload>(
            json!({ "questionId": "q", "answer": "x".repeat(10_001) })
        ),
        "answer must be at most 10000 characters."
    );
    let parsed =
        SessionAnswerPayload::parse(&payload(json!({ "questionId": "q", "answer": null })))
            .unwrap();
    assert_eq!(parsed.answer, None, "null dismisses");
}

// --- session.command / select-model / add-entry / list / flush ------------

#[test]
fn command_name_sentence() {
    assert_eq!(
        sentence::<SessionCommandPayload>(json!({})),
        "name must be a non-empty string under 64 bytes."
    );
}

#[test]
fn select_model_order_and_sentences() {
    assert_eq!(
        sentence::<SessionSelectModelPayload>(json!({})),
        "providerId must be a non-empty string under 256 bytes."
    );
    assert_eq!(
        sentence::<SessionSelectModelPayload>(json!({ "providerId": "p" })),
        "modelId must be a non-empty string under 512 bytes."
    );
}

#[test]
fn add_entry_is_presence_only() {
    let parsed =
        openbutler_protocol::payloads::session::SessionAddEntryPayload::parse(&payload(json!({})))
            .unwrap();
    assert_eq!(parsed.entry, None);
    let parsed = openbutler_protocol::payloads::session::SessionAddEntryPayload::parse(&payload(
        json!({ "entry": { "kind": "notice" } }),
    ))
    .unwrap();
    assert!(parsed.entry.is_some(), "the daemon validates the shape");
}

#[test]
fn empty_payload_actions_accept_anything_they_ignore() {
    use openbutler_protocol::payloads::session::{SessionFlushPayload, SessionListPayload};
    assert!(SessionListPayload::parse(&payload(json!({ "junk": 1 }))).is_ok());
    assert!(SessionFlushPayload::parse(&payload(json!({}))).is_ok());
}
