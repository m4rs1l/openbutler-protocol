#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The workspace view the attach answer carries (spec: execution seam, task 1).

use openbutler_protocol::session::{AttachResult, ExecutionHost, WorkspaceKind, WorkspaceView};
use serde_json::json;

#[test]
fn workspace_view_serialises_its_wire_values() {
    let view = WorkspaceView {
        id: "wsk-00000001".to_owned(),
        host: ExecutionHost::Client,
        kind: WorkspaceKind::Selected,
        root: "C:/work/project".to_owned(),
        root_warning_ack: None,
    };
    let value = serde_json::to_value(&view).expect("view serialises");
    assert_eq!(value["id"], json!("wsk-00000001"));
    assert_eq!(value["host"], json!("client"));
    assert_eq!(value["kind"], json!("selected"));
    assert_eq!(value["root"], json!("C:/work/project"));
    assert!(
        value.get("rootWarningAck").is_none(),
        "an unacknowledged root omits the field entirely"
    );

    // With an ack the field rides along (additive wire).
    let acked = WorkspaceView {
        root_warning_ack: Some(1_700_000_000_000),
        ..view
    };
    let value = serde_json::to_value(&acked).expect("view serialises");
    assert_eq!(value["rootWarningAck"], json!(1_700_000_000_000_i64));
}

#[test]
fn an_attach_result_without_a_workspace_deserialises() {
    // The pre-workspace daemon answer: the field must simply be absent.
    let fixture = include_str!("../conformance/attach-result.json");
    let attach: AttachResult = serde_json::from_str(fixture).expect("old answers still decode");
    assert!(
        attach.workspace.is_none(),
        "the field is optional for old daemons"
    );
    let value = serde_json::to_value(&attach).expect("serialises");
    assert!(
        value.get("workspace").is_none(),
        "an absent workspace never rides the wire"
    );
}

#[test]
fn an_attach_result_with_a_workspace_carries_the_key() {
    // The bound answer: the field rides as `workspace`, present exactly
    // when the daemon stamped a record — the key itself is pinned here,
    // not just the field's optionality.
    let fixture = include_str!("../conformance/attach-result.json");
    let attach: AttachResult = serde_json::from_str(fixture).expect("fixture");
    let attach = AttachResult {
        workspace: Some(WorkspaceView {
            id: "wsk-00000001".to_owned(),
            host: ExecutionHost::Client,
            kind: WorkspaceKind::Selected,
            root: "C:/work/project".to_owned(),
            root_warning_ack: None,
        }),
        ..attach
    };
    let value = serde_json::to_value(&attach).expect("serialises");
    let workspace = value
        .get("workspace")
        .expect("the key rides the wire on a bound answer");
    assert_eq!(workspace["id"], json!("wsk-00000001"));
    assert_eq!(workspace["host"], json!("client"));
    assert_eq!(workspace["kind"], json!("selected"));
    assert_eq!(workspace["root"], json!("C:/work/project"));
}

#[test]
fn execution_host_refuses_an_unknown_wire_value() {
    let bad_host = json!({ "id": "wsk-1", "host": "vm", "kind": "selected", "root": "/tmp" });
    assert!(
        serde_json::from_value::<WorkspaceView>(bad_host).is_err(),
        "only client|container"
    );
    let bad_kind = json!({ "id": "wsk-1", "host": "client", "kind": "ephemeral", "root": "/tmp" });
    assert!(
        serde_json::from_value::<WorkspaceView>(bad_kind).is_err(),
        "only selected|scratch"
    );
}

#[test]
fn session_meta_without_a_workspace_id_parses() {
    // A pre-workspace record: the field is optional on disk. The wire
    // flattens meta into the session object, so `entries` steps aside.
    let fixture = include_str!("../conformance/attach-result.json");
    let value: serde_json::Value = serde_json::from_str(fixture).expect("fixture");
    let mut session = value["snapshot"]["session"].clone();
    session
        .as_object_mut()
        .expect("session object")
        .remove("entries");
    let parsed: openbutler_protocol::session::SessionMeta =
        serde_json::from_value(session.clone()).expect("old meta parses");
    assert!(parsed.workspace_id.is_none());

    // And a bound session carries it.
    let mut bound = session;
    bound["workspaceId"] = json!("wsk-00000001");
    let parsed: openbutler_protocol::session::SessionMeta =
        serde_json::from_value(bound).expect("bound meta parses");
    assert_eq!(parsed.workspace_id.as_deref(), Some("wsk-00000001"));
}

#[test]
fn the_attach_request_carries_an_optional_origin_id() {
    use openbutler_protocol::session::AttachSelection;

    // With originId: the selection round-trips on the wire.
    let with = json!({"workspaceRoot": "/home/u/project", "originId": "machine-b"});
    let selection: AttachSelection = serde_json::from_value(with).expect("decodes");
    assert_eq!(selection.origin_id.as_deref(), Some("machine-b"));
    let value = serde_json::to_value(&selection).expect("encodes");
    assert_eq!(value["originId"], json!("machine-b"));
    assert_eq!(value["workspaceRoot"], json!("/home/u/project"));

    // Without it: absent stays absent - additive wire, older clients
    // and older daemons keep parsing.
    let without: AttachSelection =
        serde_json::from_value(json!({"workspaceRoot": "/home/u/project"})).expect("decodes");
    assert!(without.origin_id.is_none());
    let value = serde_json::to_value(&without).expect("encodes");
    assert!(
        value.get("originId").is_none(),
        "an absent origin never rides the wire"
    );
}
