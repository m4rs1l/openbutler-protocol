#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Conformance suite: every JSON vector under `conformance/` must decode into
//! its contract type and serialize back to the identical wire value, and the
//! decoder/validation semantics must match the TypeScript implementation.

use openbutler_protocol::{
    AttachResult, DAEMON_PROTOCOL_VERSION, DaemonEvent, DaemonRequest, DaemonResponse,
    DaemonStatus, FrameDecoder, MAX_DAEMON_FRAME_BYTES, RuntimeViewData, SessionEntriesPatch,
    SessionEntriesRange, SessionEntry, SessionPatch, SessionRecordWindow, SessionSearchAnswer,
    SessionSearchRequest, SessionSnapshotData, ValidationError, validate_request,
    validate_response,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Decodes a fixture into `T`, then proves the wire value survives a
/// decode → encode round trip unchanged.
fn roundtrip<T: DeserializeOwned + serde::Serialize>(fixture: &str) -> T {
    let original: Value = serde_json::from_str(fixture).expect("fixture must be valid JSON");
    let typed: T = serde_json::from_value(original.clone()).expect("fixture must decode");
    let back = serde_json::to_value(&typed).expect("typed value must serialize");
    assert_eq!(back, original, "round trip must preserve the wire value");
    typed
}

macro_rules! fixtures {
    ($($name:literal),* $(,)?) => {
        const FIXTURE_NAMES: &[&str] = &[$($name),*];

        fn fixture(name: &str) -> &'static str {
            match name {
                $($name => include_str!(concat!("../conformance/", $name, ".json")),)*
                other => panic!("unknown fixture {other}"),
            }
        }
    };
}

fixtures! {
    "response-status",
    "request-attach",
    "response-error",
    "envelope-negative",
    "event-notification",
    "event-snapshot",
    "daemon-status",
    "runtime-view",
    "snapshot-window",
    "patch-delta",
    "entries-patch-replace-all",
    "entries-all-kinds",
    "attach-result",
    "entries-range",
    "session-window",
    "session-search",
    "session-search-request",
    "ledger-event",
    "ledger-event-nulls",
    "ledger-action",
    "ledger-action-fallbacks",
    "sidecar-command-call",
    "sidecar-command-call-system",
    "sidecar-command-call-budget",
    "sidecar-command-cancel",
    "sidecar-handshake",
    "sidecar-event-text-delta",
    "sidecar-event-reasoning-delta",
    "sidecar-event-tool-call",
    "sidecar-event-usage",
    "sidecar-event-finish",
    "sidecar-event-error",
    "auth-first-frame",
}

#[test]
fn every_conformance_fixture_is_registered() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).expect("conformance directory") {
        let path = entry.expect("fixture entry").path();
        if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
            files.push(
                path.file_stem()
                    .expect("fixture stem")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    files.sort();
    let mut expected = FIXTURE_NAMES.to_vec();
    expected.sort_unstable();
    assert_eq!(files, expected, "fixture registry and directory must match");
}

// --- Envelopes ---------------------------------------------------------------

#[test]
fn real_status_response_round_trip() {
    let response: DaemonResponse = roundtrip(fixture("response-status"));
    assert_eq!(response.id(), "probe-1");
    assert_eq!(response.version(), DAEMON_PROTOCOL_VERSION);
    validate_response(&response, DAEMON_PROTOCOL_VERSION).expect("valid response");

    let DaemonResponse::Success { result, .. } = response else {
        panic!("captured frame is a success");
    };
    let status: DaemonStatus =
        serde_json::from_value(result).expect("captured result must decode as DaemonStatus");
    assert_eq!(status.pid, 21104);
    assert_eq!(status.connected_clients, 2);
    assert!(status.entry.is_some());
}

#[test]
fn error_response_round_trip() {
    let response: DaemonResponse = roundtrip(fixture("response-error"));
    let DaemonResponse::Failure { error, ok, .. } = &response else {
        panic!("expected a failure frame");
    };
    assert!(!ok);
    assert!(error.starts_with("Authentication failed"));
    validate_response(&response, DAEMON_PROTOCOL_VERSION).expect("valid failure");
    assert!(matches!(
        validate_response(&response, DAEMON_PROTOCOL_VERSION + 1),
        Err(ValidationError::ResponseVersionMismatch { .. })
    ));
}

#[test]
fn negative_envelope_vectors_are_shared_with_other_implementations() {
    let vector: Value =
        serde_json::from_str(fixture("envelope-negative")).expect("negative vector");
    for case in vector["cases"].as_array().expect("cases") {
        let parsed = serde_json::from_value::<DaemonResponse>(case["frame"].clone());
        assert_eq!(
            parsed.is_ok(),
            case["valid"].as_bool().unwrap_or(false),
            "{case}"
        );
    }
}

#[test]
fn response_shapes_are_mutually_exclusive_and_ok_is_consistent() {
    for value in [
        json!({"version":2,"id":"r1","ok":true,"result":{},"error":"bad"}),
        json!({"version":2,"id":"r1","ok":true,"error":"bad"}),
        json!({"version":2,"id":"r1","ok":false,"result":{}}),
        json!({"version":2,"id":"r1","ok":true}),
    ] {
        assert!(
            serde_json::from_value::<DaemonResponse>(value).is_err(),
            "ambiguous response must fail during parsing"
        );
    }
}

#[test]
fn event_version_is_validated_before_application() {
    let event: DaemonEvent = serde_json::from_value(json!({
        "event":"notification",
        "version":1,
        "title":"old",
        "message":"stale"
    }))
    .expect("event shape");
    assert!(openbutler_protocol::validate_event(&event, 2).is_err());
    assert!(openbutler_protocol::validate_event(&event, 1).is_ok());
}

#[test]
fn attach_request_round_trip() {
    let request: DaemonRequest = roundtrip(fixture("request-attach"));
    assert_eq!(request.action, "attach");
    validate_request(&request).expect("valid request");
    assert_eq!(
        request.get("clientKind"),
        Some(&Value::String("terminal".into()))
    );
    assert!(
        request.get("bindingKey").is_none(),
        "attach carries no host key"
    );
}

#[test]
fn request_validation_matrix() {
    let valid: DaemonRequest = serde_json::from_str(fixture("request-attach")).unwrap();
    validate_request(&valid).expect("baseline valid");

    let wrong_version = DaemonRequest {
        version: DAEMON_PROTOCOL_VERSION - 1,
        ..valid.clone()
    };
    assert!(matches!(
        validate_request(&wrong_version),
        Err(ValidationError::WrongVersion { .. })
    ));

    let empty_id = DaemonRequest {
        id: String::new(),
        ..valid.clone()
    };
    assert!(matches!(
        validate_request(&empty_id),
        Err(ValidationError::InvalidIdLength { actual: 0 })
    ));

    // JS `String.length` counts UTF-16 units: 64 astral characters are 128
    // units in JS even though they are 256 bytes here.
    let astral_64 = "\u{1F600}".repeat(64);
    let too_many_units = DaemonRequest {
        id: astral_64,
        ..valid.clone()
    };
    assert!(matches!(
        validate_request(&too_many_units),
        Err(ValidationError::InvalidIdLength { actual: 128 })
    ));
    let astral_32 = DaemonRequest {
        id: "\u{1F600}".repeat(32),
        ..valid.clone()
    };
    validate_request(&astral_32).expect("64 UTF-16 units are exactly the limit");

    let long_action = DaemonRequest {
        action: "a".repeat(65),
        ..valid
    };
    assert!(matches!(
        validate_request(&long_action),
        Err(ValidationError::InvalidActionLength { actual: 65 })
    ));
}

// --- Events ------------------------------------------------------------------

#[test]
fn notification_event_round_trip() {
    let event: DaemonEvent = roundtrip(fixture("event-notification"));
    let DaemonEvent::Notification {
        title,
        message,
        version,
    } = event
    else {
        panic!("expected notification");
    };
    assert_eq!(version, DAEMON_PROTOCOL_VERSION);
    assert_eq!(title, "OpenButler host stopping");
    assert!(message.contains("openbutler"));
}

#[test]
fn snapshot_event_round_trip() {
    let event: DaemonEvent = roundtrip(fixture("event-snapshot"));
    let DaemonEvent::Snapshot {
        snapshot, runtime, ..
    } = event
    else {
        panic!("expected snapshot");
    };
    assert!(snapshot.session.entries.is_empty());
    assert!(!snapshot.run.busy);
    assert_eq!(
        runtime.reasoning_support,
        openbutler_protocol::runtime::ReasoningSupport::ModelUnsupported
    );
}

#[test]
fn patch_event_variant_serializes_with_tag() {
    let patch: SessionPatch = serde_json::from_str(fixture("patch-delta")).unwrap();
    let event = DaemonEvent::Patch {
        version: DAEMON_PROTOCOL_VERSION,
        patch,
    };
    let value = serde_json::to_value(&event).unwrap();
    assert_eq!(value.get("event"), Some(&Value::String("patch".into())));
    assert_eq!(
        value.get("version"),
        Some(&Value::from(DAEMON_PROTOCOL_VERSION))
    );
}

// --- Status and runtime ------------------------------------------------------

#[test]
fn daemon_status_round_trip() {
    let status: DaemonStatus = roundtrip(fixture("daemon-status"));
    assert_eq!(status.pid, 21104);
    assert_eq!(status.connected_clients, 2);
}

#[test]
fn runtime_view_round_trip() {
    let runtime: RuntimeViewData = roundtrip(fixture("runtime-view"));
    assert_eq!(runtime.context_window_tokens, Some(65_536));
    assert_eq!(runtime.reasoning_variants.len(), 2);
    assert_eq!(
        runtime.sandbox_mode,
        Some(openbutler_protocol::runtime::SandboxMode::WorkspaceWrite)
    );
    assert_eq!(
        runtime.approval_policy,
        Some(openbutler_protocol::runtime::ApprovalPolicy::Never)
    );
    assert_eq!(
        runtime.approvals_reviewer,
        Some(openbutler_protocol::runtime::ApprovalsReviewer::User)
    );
    assert_eq!(
        runtime.reasoning_variants[0].provider_options["reasoningEffort"],
        serde_json::json!({"effort": "high"})
    );
}

// --- Session state -----------------------------------------------------------

#[test]
fn windowed_snapshot_round_trip() {
    let snapshot: SessionSnapshotData = roundtrip(fixture("snapshot-window"));
    assert_eq!(snapshot.entries_from, Some(41));
    assert_eq!(snapshot.total_entries, Some(43));
    assert_eq!(snapshot.session.entries.len(), 2);
    assert!(snapshot.run.busy);
    assert_eq!(snapshot.run.streaming_assistant_index, Some(2));
    assert_eq!(snapshot.run.queued_message_count, 1);
    assert_eq!(snapshot.run.running_turn_id.as_deref(), Some("turn-9"));
    // Metadata sits flat next to the body.
    let tool = &snapshot.session.entries[0];
    assert_eq!(tool.meta().turn_id.as_deref(), Some("turn-9"));
    assert_eq!(
        tool.meta().turn_outcome,
        Some(openbutler_protocol::entry::TurnOutcome::Completed)
    );
}

#[test]
fn delta_patch_round_trip() {
    let patch: SessionPatch = roundtrip(fixture("patch-delta"));
    let Some(SessionEntriesPatch::Delta {
        append,
        replace,
        append_text,
    }) = &patch.entries_patch
    else {
        panic!("expected a delta patch");
    };
    assert_eq!(append.len(), 1);
    assert!(replace.is_empty());
    assert_eq!(append_text[0].index, 42);
    assert!(patch.run.pending_question.is_some());
    // `SessionMeta` has no `entries` member — a patch session is typed
    // without a transcript, so the field cannot ride along.
    assert_eq!(patch.session.title, "Wire conformance");
}

#[test]
fn replace_all_entries_patch_round_trip() {
    let entries: SessionEntriesPatch = roundtrip(fixture("entries-patch-replace-all"));
    let SessionEntriesPatch::ReplaceAll { entries } = entries else {
        panic!("expected replace-all");
    };
    assert_eq!(entries.len(), 3);
}

#[test]
fn every_entry_kind_round_trip() {
    let entries: Vec<SessionEntry> = roundtrip(fixture("entries-all-kinds"));
    assert_eq!(entries.len(), 8);
    let kinds: Vec<&str> = entries
        .iter()
        .map(|entry| match entry {
            SessionEntry::User { .. } => "user",
            SessionEntry::Assistant { .. } => "assistant",
            SessionEntry::Notice { .. } => "notice",
            SessionEntry::Divider { .. } => "divider",
            SessionEntry::Reasoning { .. } => "reasoning",
            SessionEntry::Compaction { .. } => "compaction",
            SessionEntry::Tool { .. } => "tool",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "user",
            "user",
            "assistant",
            "notice",
            "divider",
            "reasoning",
            "compaction",
            "tool"
        ]
    );
    // The compaction checkpoint marks the raw summary entry.
    let SessionEntry::User { meta, .. } = &entries[1] else {
        panic!("second entry is the stored summary");
    };
    assert_eq!(
        meta.internal,
        Some(openbutler_protocol::entry::EntryInternal::Compaction)
    );
}

#[test]
fn attach_result_round_trip() {
    let attach: AttachResult = roundtrip(fixture("attach-result"));
    assert_eq!(attach.session_attachments, Some(true));
    assert_eq!(attach.binding_key.as_deref(), Some("wsk_9b2f1c44"));
    assert_eq!(
        attach.client_kind,
        Some(openbutler_protocol::runtime::LocalClientKind::Terminal)
    );
    // Trio semantics: explicit `null` means "source run", not "older host".
    assert_eq!(attach.host_build_id, Some(None));
    assert_eq!(attach.saved_sessions.len(), 1);
    assert_eq!(attach.saved_sessions[0].running, Some(false));
}

#[test]
fn absent_build_id_stays_absent() {
    let mut value: Value = serde_json::from_str(fixture("attach-result")).unwrap();
    value.as_object_mut().unwrap().remove("hostBuildId");
    let attach: AttachResult = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(attach.host_build_id, None, "absent and null must differ");
    let back = serde_json::to_value(&attach).unwrap();
    assert!(
        back.get("hostBuildId").is_none(),
        "an absent key must not be written back"
    );
    // …while an explicit null is written back as null.
    let with_null: AttachResult = serde_json::from_str(fixture("attach-result")).unwrap();
    let back = serde_json::to_value(&with_null).unwrap();
    assert_eq!(back.get("hostBuildId"), Some(&Value::Null));
}

#[test]
fn entries_range_round_trip() {
    let range: SessionEntriesRange = roundtrip(fixture("entries-range"));
    assert_eq!((range.from, range.to, range.total), (0, 2, 40));
}

#[test]
fn session_load_window_round_trip() {
    let window: SessionRecordWindow = roundtrip(fixture("session-window"));
    assert_eq!(window.entries_from, Some(41));
    assert_eq!(window.total_entries, Some(43));
    assert_eq!(window.session.entries.len(), 1);
    assert_eq!(window.session.meta.id, "ses-9B2F1C441");
    // Metadata sits flat next to the body, like the snapshot frame.
    assert_eq!(
        window.session.entries[0].meta().turn_id.as_deref(),
        Some("turn-9")
    );
}

#[test]
fn an_unwindowed_record_carries_no_markers() {
    // The markers' absence *means* the full transcript: a record that was
    // never windowed must not grow the keys on the wire.
    let mut value: Value = serde_json::from_str(fixture("session-window")).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("entriesFrom");
    object.remove("totalEntries");
    let window: SessionRecordWindow = serde_json::from_value(value).unwrap();
    assert_eq!(window.entries_from, None);
    assert_eq!(window.total_entries, None);
    let encoded = serde_json::to_value(&window).unwrap();
    assert!(encoded.get("entriesFrom").is_none());
    assert!(encoded.get("totalEntries").is_none());
}

// --- Required-key strictness --------------------------------------------------

#[test]
fn patch_without_required_run_state_is_rejected() {
    let mut value: Value = serde_json::from_str(fixture("patch-delta")).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("runningTurnId");
    object.remove("busy");
    let decoded: Result<SessionPatch, _> = serde_json::from_value(value);
    assert!(
        decoded.is_err(),
        "required nullable keys must be required on the wire, even through flatten"
    );
}

#[test]
fn snapshot_without_session_id_is_rejected() {
    let mut value: Value = serde_json::from_str(fixture("event-snapshot")).unwrap();
    value["snapshot"]["session"]
        .as_object_mut()
        .unwrap()
        .remove("id");
    let decoded: Result<DaemonEvent, _> = serde_json::from_value(value);
    assert!(decoded.is_err(), "a session without an id is malformed");
}

// --- Framing -----------------------------------------------------------------

#[test]
fn decoder_collects_multiple_frames_from_one_chunk() {
    let mut decoder = FrameDecoder::new(MAX_DAEMON_FRAME_BYTES);
    let frames = decoder.append(b"{\"a\":1}\n{\"b\":2}\n").unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0], b"{\"a\":1}");
    assert_eq!(frames[1], b"{\"b\":2}");
    assert_eq!(decoder.pending_bytes(), 0);
}

#[test]
fn decoder_holds_an_unfinished_tail_across_chunks() {
    let mut decoder = FrameDecoder::new(MAX_DAEMON_FRAME_BYTES);
    assert!(decoder.append(b"{\"id\":\"par").unwrap().is_empty());
    assert_eq!(decoder.pending_bytes(), 10);
    let frames = decoder.append(b"tial\"}\n").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0], b"{\"id\":\"partial\"}");
    assert_eq!(decoder.pending_bytes(), 0, "tail must be released");
}

#[test]
fn decoder_enforces_the_cap_across_chunks() {
    let mut decoder = FrameDecoder::new(8);
    assert!(decoder.append(b"12345").is_ok());
    let error = decoder.append(b"67890").unwrap_err();
    assert_eq!(error.to_string(), "IPC frame exceeded the 32 MB limit.");
}

#[test]
fn decoder_accepts_a_frame_exactly_at_the_cap() {
    let mut decoder = FrameDecoder::new(4);
    let frames = decoder.append(b"1234\n").unwrap();
    assert_eq!(frames, vec![b"1234".to_vec()]);
    assert_eq!(decoder.pending_bytes(), 0);
}

#[test]
fn decoder_reports_an_overlong_frame_before_its_newline() {
    let mut decoder = FrameDecoder::new(4);
    let error = decoder.append(b"12345").unwrap_err();
    assert_eq!(error.to_string(), "IPC frame exceeded the 32 MB limit.");
}

#[test]
fn decoder_keeps_empty_frames_between_newlines() {
    let mut decoder = FrameDecoder::new(MAX_DAEMON_FRAME_BYTES);
    let frames = decoder.append(b"a\n\nb\n").unwrap();
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[1], b"");
}

// --- Connection admission plane ----------------------------------------------

/// Every case the remote first-frame gate must classify exactly like the
/// TypeScript host, plus the fixed refusal/consent wordings it emits.
#[test]
fn auth_first_frame_classification() {
    use openbutler_protocol::auth::{self, FirstFrame};

    let vector: Value =
        serde_json::from_str(fixture("auth-first-frame")).expect("vector must be valid JSON");
    let cases = vector["cases"]
        .as_array()
        .expect("vector needs a cases array");
    assert!(!cases.is_empty(), "vector must carry cases");

    for case in cases {
        let name = case["name"].as_str().expect("case needs a name");
        let frame = case["frame"].clone();
        let classified = auth::classify_first_frame(&frame);
        let (kind, id) = match &classified {
            FirstFrame::Login {
                id,
                username,
                password,
            } => {
                assert!(
                    !username.is_empty(),
                    "case {name}: login username must be kept"
                );
                assert!(
                    !password.is_empty(),
                    "case {name}: login password must be kept"
                );
                ("login", *id)
            }
            FirstFrame::Auth { id, token } => {
                assert!(!token.is_empty(), "case {name}: auth token must be kept");
                ("auth", *id)
            }
            FirstFrame::Pair { id, code } => {
                assert!(!code.is_empty(), "case {name}: pair code must be kept");
                ("pair", *id)
            }
            FirstFrame::Refused { id } => ("refused", *id),
        };
        assert_eq!(kind, case["expect"]["kind"], "case {name}");
        assert_eq!(id, case["expect"]["id"], "case {name}");
    }

    let messages = &vector["messages"];
    assert_eq!(
        auth::REMOTE_FIRST_FRAME_REFUSED,
        messages["firstFrameRefused"]
    );
    assert_eq!(auth::AUTH_FAILED, messages["authFailed"]);
    assert_eq!(auth::PAIR_FAILED, messages["pairFailed"]);
    assert_eq!(auth::SESSION_REFUSED, messages["sessionRefused"]);
    assert_eq!(auth::LOGIN_FAILED, messages["loginFailed"]);
    assert_eq!(auth::LOGIN_THROTTLED, messages["loginThrottled"]);
    assert_eq!(auth::NO_ACCOUNT, messages["noAccount"]);
    assert_eq!(auth::TOO_MANY_DEVICES, messages["tooManyDevices"]);

    let success = &vector["success"];
    let auth_result = auth::AuthSuccess {
        authenticated: true,
    };
    assert_eq!(
        serde_json::to_value(auth_result).expect("auth success serializes"),
        success["auth"]
    );
    let pair_result = auth::PairSuccess {
        token: "obt_example_minted_token".to_owned(),
    };
    assert_eq!(
        serde_json::to_value(pair_result).expect("pair success serializes"),
        success["pair"]
    );
    let login_result = auth::LoginSuccess {
        device_id: "9f1c2a".to_owned(),
        token: "obt_example_session".to_owned(),
        expires_at: "2026-12-27T09:00:00.000Z".to_owned(),
    };
    assert_eq!(
        serde_json::to_value(login_result).expect("login success serializes"),
        success["login"]
    );
}

/// The device label is a display name, never a credential: absent, empty, or
/// over-long labels fall back to `unknown` instead of refusing the sign-in.
#[test]
fn typed_admission_matches_value_classification_and_enforces_caps() {
    use openbutler_protocol::auth::{self, FirstFrame, parse_admission_frame};
    use serde_json::json;

    let vector: Value =
        serde_json::from_str(fixture("auth-first-frame")).expect("vector must be valid JSON");
    for case in vector["cases"].as_array().expect("cases") {
        let frame = case["frame"].clone();
        let bytes = serde_json::to_vec(&frame).expect("frame JSON");
        if let Some(typed) = parse_admission_frame(&bytes) {
            let expected = auth::classify_first_frame(&frame);
            let actual = typed.classify();
            assert_eq!(format!("{actual:?}"), format!("{expected:?}"), "{case}");
        } else {
            assert!(frame.is_array() || frame.is_string(), "{case}");
        }
    }

    let overlong_id = json!({
        "version": 2,
        "id": "x".repeat(65),
        "action": "auth",
        "token": "obt_example_token"
    });
    let typed = parse_admission_frame(&serde_json::to_vec(&overlong_id).unwrap()).unwrap();
    assert!(matches!(typed.classify(), FirstFrame::Refused { id: "" }));

    let overlong_token = json!({
        "version": 2,
        "id": "a1",
        "action": "auth",
        "token": "x".repeat(129)
    });
    let typed = parse_admission_frame(&serde_json::to_vec(&overlong_token).unwrap()).unwrap();
    assert!(matches!(typed.classify(), FirstFrame::Refused { id: "a1" }));

    assert!(auth::is_session_token_shape(
        "obt_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
    ));
    assert!(!auth::is_session_token_shape("obt_example_token"));
    assert!(!auth::is_session_token_shape(
        "obt_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA!"
    ));
}

/// The executor door negotiates its own version (3): an auth frame
/// stamped with it classifies only against that negotiated
/// version — the client-door classifier still refuses it.
#[test]
fn auth_classifies_against_the_negotiated_door_version() {
    use openbutler_protocol::auth::{self, FirstFrame, parse_admission_frame};
    use openbutler_protocol::job::EXECUTOR_PROTOCOL_VERSION;
    use serde_json::json;

    let frame = json!({
        "version": EXECUTOR_PROTOCOL_VERSION,
        "id": "a1",
        "action": "auth",
        "token": "obt_example_token"
    });
    let typed = parse_admission_frame(&serde_json::to_vec(&frame).unwrap()).unwrap();
    assert!(
        matches!(typed.classify(), FirstFrame::Refused { .. }),
        "the client-door classifier refuses a foreign door version"
    );
    assert!(
        matches!(
            typed.classify_with_version(EXECUTOR_PROTOCOL_VERSION),
            FirstFrame::Auth { id: "a1", .. }
        ),
        "the negotiated-version classifier accepts it"
    );
    assert!(matches!(
        auth::classify_first_frame_with_version(&frame, EXECUTOR_PROTOCOL_VERSION),
        FirstFrame::Auth { id: "a1", .. }
    ));
}

#[test]
fn device_label_is_clamped_not_trusted() {
    use openbutler_protocol::auth::device_label;
    use serde_json::json;

    assert_eq!(device_label(&json!({ "device": "laptop" })), "laptop");
    assert_eq!(device_label(&json!({})), "unknown");
    assert_eq!(device_label(&json!({ "device": "" })), "unknown");
    assert_eq!(device_label(&json!({ "device": "   " })), "unknown");
    assert_eq!(device_label(&json!({ "device": 42 })), "unknown");
    assert_eq!(
        device_label(&json!({ "device": "a".repeat(65) })),
        "unknown"
    );
}

// --- Activity ledger ----------------------------------------------------------

#[test]
fn ledger_feed_rows_round_trip() {
    use openbutler_protocol::ledger::{LedgerAction, LedgerEvent};

    let event: LedgerEvent = roundtrip(fixture("ledger-event"));
    assert_eq!(event.id, "evt-01");
    assert_eq!(event.dedupe_key, "schedule:nightly:manual:aaaabbbb");
    assert_eq!(event.attempts, 2);
    assert_eq!(event.error.as_deref(), Some("boom"));

    let sparse: LedgerEvent = roundtrip(fixture("ledger-event-nulls"));
    assert_eq!(sparse.workspace_root, None);
    assert_eq!(sparse.error, None);
    assert_eq!(sparse.payload, serde_json::json!({}));

    let action: LedgerAction = roundtrip(fixture("ledger-action"));
    assert_eq!(action.request_id, "req-01");
    assert_eq!(action.name, "shell");
    assert_eq!(action.event_id, None);
    assert_eq!(action.effect["change"], "execute");

    // The source casts parse-failure fallbacks straight through; the wire
    // must keep them as empty values rather than refusing the row.
    let fallbacks: LedgerAction = roundtrip(fixture("ledger-action-fallbacks"));
    assert_eq!(fallbacks.effect, serde_json::json!({}));
    assert_eq!(fallbacks.input, serde_json::json!({}));
    assert_eq!(fallbacks.result, None);
    assert_eq!(fallbacks.event_id.as_deref(), Some("evt-01"));
}

// --- Sidecar door -------------------------------------------------------------

#[test]
fn sidecar_commands_round_trip() {
    use openbutler_protocol::sidecar::{SidecarCall, SidecarCommand};

    let plain: SidecarCommand = roundtrip(fixture("sidecar-command-call"));
    let without = serde_json::to_value(&plain).expect("call serializes");
    assert!(
        !without
            .as_object()
            .expect("call object")
            .contains_key("system"),
        "a call without a system never carries the key"
    );
    let SidecarCommand::Call(call) = plain else {
        panic!("the call vector decodes as a call command");
    };
    let SidecarCall {
        id,
        provider,
        model,
        system,
        tools,
        ..
    } = *call;
    assert_eq!(id, "call-01");
    assert!(
        system.is_none(),
        "the original vector pins the absent optional field"
    );
    let SidecarCommand::Call(with_system) = roundtrip(fixture("sidecar-command-call-system"))
    else {
        panic!("the call vector decodes as a call command");
    };
    assert_eq!(
        with_system.system.as_deref(),
        Some("You are OpenButler, the machine custodian. Answer plainly."),
        "the assembled system message travels with the call"
    );
    assert_eq!(provider.key, "openai-compatible");
    assert_eq!(provider.url.as_deref(), Some("https://gateway.example/v1"));
    assert_eq!(provider.api_key.as_deref(), Some("sk-test-not-real"));
    assert_eq!(model, "test-model");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "shell");
    // No execute channel exists in the contract: the schema is all the
    // SDK ever receives, and the vector's key set proves it.
    let value = serde_json::to_value(&tools[0]).expect("tool serializes");
    let object = value.as_object().expect("tool is an object");
    assert_eq!(object.len(), 3, "name, description, parameters only");
    assert!(!object.contains_key("execute"), "no execute channel");

    // The compaction request's budget and options travel with the call
    // when present and vanish from the wire when absent.
    let SidecarCommand::Call(budget) = roundtrip(fixture("sidecar-command-call-budget")) else {
        panic!("the budget vector decodes as a call command");
    };
    assert_eq!(budget.max_output_tokens, Some(16_384));
    assert_eq!(
        budget.provider_options,
        Some(serde_json::json!({ "openai": { "reasoningEffort": "low" } }))
    );
    assert!(
        serde_json::to_value(&with_system)
            .expect("system call serializes")
            .as_object()
            .expect("system call object")
            .get("maxOutputTokens")
            .is_none(),
        "a call without a budget never carries the key"
    );

    let SidecarCommand::Cancel { id } = roundtrip(fixture("sidecar-command-cancel")) else {
        panic!("the cancel vector decodes as a cancel command");
    };
    assert_eq!(id, "call-01");
}

#[test]
fn sidecar_handshake_round_trips() {
    use openbutler_protocol::sidecar::{SIDECAR_PROTOCOL_VERSION, SidecarReady};

    let ready: SidecarReady = roundtrip(fixture("sidecar-handshake"));
    assert_eq!(ready.protocol_version, SIDECAR_PROTOCOL_VERSION);
    assert_eq!(ready.ai_sdk_version, "7.0.173");
    assert_eq!(
        ready.providers,
        vec![
            "anthropic",
            "cerebras",
            "cohere",
            "deepinfra",
            "gateway",
            "google",
            "groq",
            "mistral",
            "openai",
            "openai-compatible",
            "togetherai",
            "xai"
        ]
    );
}

#[test]
fn sidecar_events_round_trip() {
    use openbutler_protocol::sidecar::{SidecarErrorKind, SidecarEvent};

    let SidecarEvent::TextDelta { id, delta } = roundtrip(fixture("sidecar-event-text-delta"))
    else {
        panic!("text vector decodes as text-delta");
    };
    assert_eq!((id.as_str(), delta.as_str()), ("call-01", "Hel"));

    let SidecarEvent::ReasoningDelta {
        id,
        delta,
        signature,
    } = roundtrip(fixture("sidecar-event-reasoning-delta"))
    else {
        panic!("reasoning vector decodes as reasoning-delta");
    };
    assert_eq!(id, "call-01");
    assert_eq!(delta, "The user wants");
    let signature = signature.expect("the provider signature must survive");
    assert!(
        signature.starts_with("EqQB"),
        "signatures pass through untouched"
    );

    let SidecarEvent::ToolCall {
        id,
        name,
        call_id,
        arguments,
    } = roundtrip(fixture("sidecar-event-tool-call"))
    else {
        panic!("tool vector decodes as tool-call");
    };
    assert_eq!((id.as_str(), name.as_str()), ("call-01", "shell"));
    assert_eq!(call_id.as_deref(), Some("toolu_01"));
    assert_eq!(arguments["command"], "ls -la");

    let SidecarEvent::Usage {
        id,
        prompt_tokens,
        reasoning_tokens,
        total_tokens,
        no_cache_tokens,
        cache_read_tokens,
        cache_write_tokens,
        text_tokens,
        raw,
        ..
    } = roundtrip(fixture("sidecar-event-usage"))
    else {
        panic!("usage vector decodes as usage");
    };
    assert_eq!(id, "call-01");
    assert_eq!(prompt_tokens, Some(1204));
    assert_eq!(reasoning_tokens, Some(40));
    assert_eq!(total_tokens, Some(1292));
    assert_eq!(no_cache_tokens, Some(1000));
    assert_eq!(cache_read_tokens, Some(180));
    assert_eq!(cache_write_tokens, Some(24));
    assert_eq!(text_tokens, Some(48));
    let raw = raw.expect("raw usage must survive");
    assert_eq!(raw["cost"], "0.0042", "raw stays a provider statement");

    let SidecarEvent::Finish {
        id,
        finish_reason,
        provider_metadata,
        response_id,
    } = roundtrip(fixture("sidecar-event-finish"))
    else {
        panic!("finish vector decodes as finish");
    };
    assert_eq!(id, "call-01");
    assert_eq!(finish_reason.as_deref(), Some("tool-calls"));
    let metadata = provider_metadata.expect("provider metadata must survive");
    assert_eq!(metadata["openai"]["cachedPromptTokens"], 1024);
    assert_eq!(response_id.as_deref(), Some("resp_xyz"));

    let SidecarEvent::Error {
        id,
        kind,
        retryable,
        status,
        retry_after_ms,
        message,
    } = roundtrip(fixture("sidecar-event-error"))
    else {
        panic!("error vector decodes as error");
    };
    assert_eq!(id, "call-01");
    assert_eq!(kind, SidecarErrorKind::RateLimit);
    assert!(retryable);
    assert_eq!(status, Some(429));
    assert_eq!(retry_after_ms, Some(2000));
    assert_eq!(message.as_deref(), Some("slow down"));
}

/// `session.search` carries the rows a surface needs and the screen the host
/// composed: a client prints `lines` and never rebuilds the table.
#[test]
fn a_session_search_answer_round_trips() {
    let answer: SessionSearchAnswer = roundtrip(fixture("session-search"));
    assert_eq!(answer.total, 1);
    assert_eq!(answer.matches.len(), 1);
    assert_eq!(answer.matches[0].session_id, "ses-DEADBEEF1");
    assert_eq!(answer.matches[0].entry, 12);
    assert_eq!(answer.matches[0].tier, "phrase");
    assert_eq!(
        answer.terms,
        vec!["quantum".to_owned(), "computing".to_owned()]
    );
    assert_eq!(answer.dropped, vec!["the".to_owned(), "and".to_owned()]);
    assert!(!answer.truncated);
    assert_eq!(answer.lines.len(), 3);
}

/// The request shape a client compiles against: an absent option stays
/// absent on the wire, never a null.
#[test]
fn a_session_search_request_round_trips() {
    let request: SessionSearchRequest = roundtrip(fixture("session-search-request"));
    assert_eq!(request.query, "quantum computing");
    assert_eq!(request.limit, Some(8));
    assert_eq!(request.offset, Some(0));
    assert_eq!(request.include_outputs, Some(false));

    let bare: SessionSearchRequest = serde_json::from_str(r#"{"query":"docker"}"#).unwrap();
    assert_eq!(bare.limit, None);
    let encoded = serde_json::to_value(&bare).unwrap();
    assert_eq!(encoded, serde_json::json!({ "query": "docker" }));
}
