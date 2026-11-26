//! `DaemonStatus.web`: the browser surface's shape and its absence rule.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::{DaemonStatus, WebStatus};

fn status() -> DaemonStatus {
    serde_json::from_value(serde_json::json!({
        "pid": 1,
        "startedAt": "2026-11-26T00:00:00.000Z",
        "workspaceCount": 0,
        "connectedClients": 1,
    }))
    .expect("a minimal status")
}

#[test]
fn the_web_block_round_trips_with_its_camel_case_pair_url() {
    let mut value = status();
    value.web = Some(WebStatus {
        bind: "127.0.0.1:45278".to_owned(),
        pair_url: "http://127.0.0.1:45278/?pair=abc".to_owned(),
    });
    let encoded = serde_json::to_value(&value).expect("encode");
    assert_eq!(encoded["web"]["bind"], "127.0.0.1:45278");
    assert_eq!(
        encoded["web"]["pairUrl"],
        "http://127.0.0.1:45278/?pair=abc"
    );
    let decoded: DaemonStatus = serde_json::from_value(encoded).expect("decode");
    assert_eq!(decoded.web, value.web);
}

#[test]
fn a_host_without_a_web_server_omits_the_field() {
    let encoded = serde_json::to_value(status()).expect("encode");
    assert!(encoded.get("web").is_none(), "{encoded}");
}
