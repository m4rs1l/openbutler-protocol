//! The screen-line contract: tones travel lowercase, a screen rides along
//! with its data, and a status without a screen still decodes (a host that
//! predates the field).
#![allow(clippy::unwrap_used)]

use openbutler_protocol::{DaemonStatus, ScreenLine, SessionListAnswer, Tone};
use serde_json::json;

#[test]
fn a_screen_line_round_trips_with_its_tone() {
    let line = ScreenLine::with(Tone::Warn, "! something to look at");
    let value = serde_json::to_value(&line).unwrap();
    assert_eq!(
        value,
        json!({ "tone": "warn", "text": "! something to look at" })
    );
    let back: ScreenLine = serde_json::from_value(value).unwrap();
    assert_eq!(back, line);
}

#[test]
fn every_tone_uses_the_lowercase_name() {
    for (tone, name) in [
        (Tone::Plain, "plain"),
        (Tone::Info, "info"),
        (Tone::Success, "success"),
        (Tone::Warn, "warn"),
        (Tone::Failure, "failure"),
    ] {
        assert_eq!(serde_json::to_value(tone).unwrap(), json!(name));
    }
}

#[test]
fn a_status_without_a_screen_still_decodes_and_keeps_its_old_shape() {
    let bare = json!({
        "pid": 7,
        "startedAt": "2026-11-26T00:00:00Z",
        "workspaceCount": 0,
        "connectedClients": 1,
        "buildId": null
    });
    let status: DaemonStatus = serde_json::from_value(bare.clone()).unwrap();
    assert!(status.lines.is_empty());
    // An empty screen is skipped, so an old host's shape round-trips as is.
    assert_eq!(serde_json::to_value(&status).unwrap(), bare);
}

#[test]
fn a_session_list_answer_carries_rows_and_the_screen() {
    let answer = serde_json::from_value::<SessionListAnswer>(json!({
        "sessions": [],
        "lines": [
            { "tone": "plain", "text": "No sessions." }
        ]
    }))
    .unwrap();
    assert!(answer.sessions.is_empty());
    assert_eq!(answer.lines.len(), 1);
    assert_eq!(answer.lines[0].text, "No sessions.");
    assert_eq!(
        serde_json::to_value(&answer).unwrap()["lines"][0]["tone"],
        json!("plain")
    );
}
