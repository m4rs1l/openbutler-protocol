//! The integrations/leftover family's payload pins: the sentences the
//! daemon has always answered for notifications, catalog picks, the
//! runtime saves, permissions and mcp — plus the loose shapes whose
//! deep ladders stay with the code that owns them (schedule.manage's
//! input grammar, permissions.manage's flag grammar).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::payloads::Payload;
use openbutler_protocol::payloads::integrations::{
    AutoReviewApprovePayload, CatalogListModelsPayload, CatalogListToolModelsPayload,
    McpManagePayload, NotificationsEmitPayload, NotificationsListPayload,
    NotificationsMarkReadPayload, PermissionsManagePayload, PermissionsSetModePayload,
    RuntimeSaveReasoningPayload, RuntimeSaveShowReasoningPayload, ScheduleManagePayload,
    WorkspaceAcknowledgeRootPayload,
};
use serde_json::{Map, Value, json};

/// A `json!` literal in the object container `Payload::parse` reads.
fn payload(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn sentence<T: Payload>(value: Value) -> String {
    T::parse(&payload(value))
        .err()
        .unwrap_or_else(|| panic!("expected a refusal"))
        .to_string()
}

#[test]
fn catalog_models_require_the_provider() {
    assert_eq!(
        sentence::<CatalogListModelsPayload>(json!({})),
        "provider must be a non-empty string under 128 bytes."
    );
    let parsed =
        CatalogListModelsPayload::parse(&payload(json!({ "provider": "openrouter" }))).unwrap();
    assert_eq!(parsed.provider, "openrouter");
}

#[test]
fn catalog_tool_models_are_optional_filters() {
    let parsed = CatalogListToolModelsPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.provider, None);
    assert_eq!(parsed.filter, None);
    assert_eq!(parsed.limit, None);
    assert_eq!(
        sentence::<CatalogListToolModelsPayload>(json!({ "provider": 42 })),
        "provider must be a non-empty string under 128 bytes."
    );
    assert_eq!(
        sentence::<CatalogListToolModelsPayload>(json!({ "filter": "x".repeat(257) })),
        "filter must be a non-empty string under 256 bytes."
    );
    assert_eq!(
        sentence::<CatalogListToolModelsPayload>(json!({ "limit": 100_001 })),
        "limit must be an integer between 0 and 100000."
    );
    let parsed = CatalogListToolModelsPayload::parse(&payload(json!({ "limit": 10.0 }))).unwrap();
    assert_eq!(
        parsed.limit,
        Some(10),
        "require_integer accepts integral floats"
    );
}

#[test]
fn auto_review_approve_index_is_optional() {
    let parsed = AutoReviewApprovePayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.index, None, "absent lists the denials");
    assert_eq!(
        sentence::<AutoReviewApprovePayload>(json!({ "index": 0 })),
        "index must be an integer between 1 and 1000."
    );
    let parsed = AutoReviewApprovePayload::parse(&payload(json!({ "index": null }))).unwrap();
    assert_eq!(parsed.index, None);
}

#[test]
fn workspace_acknowledge_root_takes_the_id_leniently() {
    let parsed = WorkspaceAcknowledgeRootPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.id, "", "the store answers a missing id");
    let parsed =
        WorkspaceAcknowledgeRootPayload::parse(&payload(json!({ "id": "wsp-1" }))).unwrap();
    assert_eq!(parsed.id, "wsp-1");
}

#[test]
fn runtime_saves_keep_their_sentences() {
    assert_eq!(
        sentence::<RuntimeSaveReasoningPayload>(json!({})),
        "variantId must be a non-empty string under 256 bytes."
    );
    assert_eq!(
        sentence::<RuntimeSaveShowReasoningPayload>(json!({})),
        "visible must be a boolean."
    );
    assert_eq!(
        sentence::<RuntimeSaveShowReasoningPayload>(json!({ "visible": "yes" })),
        "visible must be a boolean."
    );
}

#[test]
fn runtime_approval_mode_closed_set() {
    assert_eq!(
        sentence::<openbutler_protocol::payloads::integrations::RuntimeSaveApprovalModePayload>(
            json!({})
        ),
        "mode must be workspace, auto-review, or full-access."
    );
    assert_eq!(
        sentence::<openbutler_protocol::payloads::integrations::RuntimeSaveApprovalModePayload>(
            json!({ "mode": "wild" })
        ),
        "mode must be workspace, auto-review, or full-access."
    );
}

#[test]
fn notifications_emit_order_and_defaults() {
    assert_eq!(
        sentence::<NotificationsEmitPayload>(json!({})),
        "kind must be a non-empty string under 64 bytes."
    );
    assert_eq!(
        sentence::<NotificationsEmitPayload>(json!({ "kind": "info" })),
        "title must be a non-empty string under 200 bytes."
    );
    assert_eq!(
        sentence::<NotificationsEmitPayload>(json!({ "kind": "k", "title": "t", "extra": 1 })),
        "extra must be an object."
    );
    let parsed = NotificationsEmitPayload::parse(&payload(
        json!({ "kind": "k", "title": "t", "body": null, "level": null }),
    ))
    .unwrap();
    assert_eq!(parsed.body, "", "null body means empty");
    assert_eq!(parsed.level, "info", "null level means info");
    assert_eq!(parsed.session, None);
}

#[test]
fn notifications_list_and_mark_read() {
    assert_eq!(
        sentence::<NotificationsListPayload>(json!({ "limit": "many" })),
        "limit must be a whole number."
    );
    assert_eq!(
        sentence::<NotificationsListPayload>(json!({ "unreadOnly": "yes" })),
        "unreadOnly must be true or false."
    );
    let parsed = NotificationsListPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.limit, 20, "the inbox default");
    assert!(!parsed.unread_only);

    assert_eq!(
        sentence::<NotificationsMarkReadPayload>(json!({ "all": "yes" })),
        "all must be true or false."
    );
    assert_eq!(
        sentence::<NotificationsMarkReadPayload>(json!({})),
        "pass notificationId to mark one notification, or all: true to mark the inbox read."
    );
    let parsed =
        NotificationsMarkReadPayload::parse(&payload(json!({ "notificationId": "ntf-1" })))
            .unwrap();
    assert_eq!(parsed.notification_id.as_deref(), Some("ntf-1"));
}

#[test]
fn permissions_set_mode_accepts_the_four_spellings() {
    assert_eq!(
        sentence::<PermissionsSetModePayload>(json!({})),
        "mode must be workspace, auto-review, or full-access."
    );
    assert_eq!(
        sentence::<PermissionsSetModePayload>(json!({ "mode": "askk" })),
        "mode must be workspace, auto-review, or full-access."
    );
    let parsed = PermissionsSetModePayload::parse(&payload(json!({ "mode": "ask" }))).unwrap();
    assert_eq!(parsed.mode, "ask", "the v1 spelling is a valid input");
}

#[test]
fn schedule_manage_needs_an_object_input() {
    assert_eq!(
        sentence::<ScheduleManagePayload>(json!({})),
        "input must be an object."
    );
    assert_eq!(
        sentence::<ScheduleManagePayload>(json!({ "input": "nope" })),
        "input must be an object."
    );
    let parsed =
        ScheduleManagePayload::parse(&payload(json!({ "input": { "action": "list" } }))).unwrap();
    assert!(
        parsed.input.get("action").is_some(),
        "the ladder parses the rest"
    );
}

#[test]
fn mcp_command_set_is_validated_early_and_safely() {
    assert_eq!(
        sentence::<McpManagePayload>(json!({ "command": "wipe" })),
        "mcp.manage action must be list, add, or remove."
    );
    let parsed = McpManagePayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.command, None, "absent means list");
    assert_eq!(parsed.account, None, "absent account stays absent");
    let parsed = McpManagePayload::parse(&payload(json!({ "command": "add" }))).unwrap();
    assert_eq!(parsed.command.as_deref(), Some("add"));
    let parsed =
        McpManagePayload::parse(&payload(json!({ "command": "add", "account": "alice" }))).unwrap();
    assert_eq!(parsed.account.as_deref(), Some("alice"));
    assert_eq!(
        sentence::<McpManagePayload>(json!({ "command": "add", "account": 42 })),
        "account must be a non-empty string under 256 bytes."
    );
}

#[test]
fn permissions_manage_is_shape_only_the_flag_grammar_stays_daemon_side() {
    let parsed = PermissionsManagePayload::parse(&payload(json!({
        "mode": "wild",
        "reviewTimeoutSeconds": "fast",
        "reviewModel": 42
    })))
    .unwrap();
    assert_eq!(parsed.mode.as_deref(), Some("wild"), "the daemon validates");
    assert_eq!(parsed.review_timeout_seconds, Some(json!("fast")));
    assert!(
        parsed.review_model.is_none(),
        "wrong type extracts as absent"
    );
    let parsed = PermissionsManagePayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.mode, None);
}

#[test]
fn empty_leftovers_ignore_anything() {
    use openbutler_protocol::payloads::integrations::CatalogListProvidersPayload;
    let junk = payload(json!({ "whatever": 1 }));
    assert!(CatalogListProvidersPayload::parse(&junk).is_ok());
    assert!(
        openbutler_protocol::payloads::schema_name("skills.list").is_some(),
        "the skills struct landed in Task5 and only needed its registry entry"
    );
}
