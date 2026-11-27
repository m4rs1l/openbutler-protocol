//! The `review` call kind and its `object` answer.
//!
//! Two contracts are pinned here: a `review` call carries its kind and the
//! decision schema, and an ordinary call never puts `kind` on the wire — so an
//! older sidecar keeps reading new host commands byte for byte.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use openbutler_protocol::sidecar::{
    SidecarCall, SidecarCallKind, SidecarCommand, SidecarEvent, SidecarProvider,
};
use serde_json::{Value, json};

fn call(kind: SidecarCallKind, schema: Option<Value>) -> SidecarCall {
    SidecarCall {
        id: "c1".to_owned(),
        provider: SidecarProvider {
            key: "openai-compatible".to_owned(),
            url: None,
            api_key: None,
        },
        model: "gpt-x".to_owned(),
        messages: json!([]),
        system: Some("policy".to_owned()),
        tools: Vec::new(),
        max_output_tokens: None,
        provider_options: None,
        kind,
        schema,
    }
}

#[test]
fn an_ordinary_call_never_says_kind() {
    let value = serde_json::to_value(SidecarCommand::Call(Box::new(call(
        SidecarCallKind::Call,
        None,
    ))))
    .expect("serializes");
    assert!(
        value.get("kind").is_none(),
        "an ordinary call must stay byte-compatible: {value}"
    );
    assert!(value.get("schema").is_none(), "{value}");
}

#[test]
fn a_review_call_carries_its_kind_and_schema() {
    let schema = json!({
        "type": "object",
        "properties": { "verdict": { "type": "string", "enum": ["allow", "deny", "escalate"] } },
        "required": ["verdict"],
        "additionalProperties": false
    });
    let command = SidecarCommand::Call(Box::new(call(
        SidecarCallKind::Review,
        Some(schema.clone()),
    )));
    let value = serde_json::to_value(&command).expect("serializes");
    assert_eq!(value["kind"], "review");
    assert_eq!(value["schema"], schema);
    let back: SidecarCommand = serde_json::from_value(value).expect("round-trips");
    assert_eq!(back, command);
}

#[test]
fn the_object_answer_round_trips() {
    let event = SidecarEvent::Object {
        id: "c1".to_owned(),
        object: json!({ "verdict": "allow" }),
    };
    let value = serde_json::to_value(&event).expect("serializes");
    assert_eq!(value["type"], "object");
    let back: SidecarEvent = serde_json::from_value(value).expect("round-trips");
    assert_eq!(back, event);
}
