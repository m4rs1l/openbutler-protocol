#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The `job.*` wire contract the remote executor rides on
//! (spec: remote client executor, faz8a task 1).

use openbutler_protocol::job::{
    ClassifyAnswer, ClassifyRequest, EXECUTOR_HELLO, EXECUTOR_SUBSCRIBE, HelloRequest, JOB_CANCEL,
    JOB_CLASSIFY, JOB_OFFER, JOB_OUTPUT, JOB_RESULT, JOB_STATES, JobOffer, JobOutput, JobResult,
    JobResume, ScopeAnswer, select_common_version,
};
use openbutler_protocol::{DaemonRequest, MAX_DAEMON_FRAME_BYTES};
use serde_json::json;

#[test]
fn job_frames_carry_the_wire_keys_the_spec_pins() {
    let offer = JobOffer {
        job_id: "job-1".to_owned(),
        session_id: "ses-1".to_owned(),
        seq: 3,
        tool: "execute_command".to_owned(),
        input: json!({ "command": "pwd" }),
        cwd: None,
        workspace_root: "/home/u/project".to_owned(),
        timeout_seconds: 300,
        account: "usr-1".to_owned(),
        fingerprint: "fp-1".to_owned(),
    };
    let value = serde_json::to_value(&offer).expect("offer serialises");
    assert_eq!(value["fingerprint"], json!("fp-1"));
    assert_eq!(value["jobId"], json!("job-1"));
    assert_eq!(value["sessionId"], json!("ses-1"));
    assert_eq!(value["workspaceRoot"], json!("/home/u/project"));
    assert_eq!(value["timeoutSeconds"], json!(300));
    assert_eq!(value["account"], json!("usr-1"));
    assert!(value.get("job_id").is_none(), "wire keys are camelCase");

    let back: JobOffer = serde_json::from_value(value).expect("offer decodes");
    assert_eq!(back, offer);

    // The rest of the family pins the same way.
    let output = JobOutput {
        job_id: "job-1".to_owned(),
        seq: 4,
        stream: "stdout".to_owned(),
        chunk: "hello\n".to_owned(),
    };
    let value = serde_json::to_value(&output).expect("output serialises");
    assert_eq!(value["jobId"], json!("job-1"));
    assert_eq!(value["stream"], json!("stdout"));

    let result = JobResult {
        job_id: "job-1".to_owned(),
        state: "finished".to_owned(),
        exit_code: Some(0),
        error: None,
        boundary: None,
        result: None,
    };
    let value = serde_json::to_value(&result).expect("result serialises");
    assert_eq!(value["jobId"], json!("job-1"));
    assert_eq!(value["exitCode"], json!(0));
    assert!(
        value.get("error").is_none(),
        "an absent error omits the key"
    );
    assert!(
        value.get("result").is_none(),
        "an absent tool result omits the key (shell-shaped transport)"
    );

    let resume = JobResume { last_seq: 12 };
    let value = serde_json::to_value(&resume).expect("resume serialises");
    assert_eq!(value["lastSeq"], json!(12));

    let classify = ClassifyRequest {
        tool: "execute_command".to_owned(),
        input: json!({ "command": "ls" }),
        cwd: Some("/home/u/project".to_owned()),
        workspace_root: "/home/u/project".to_owned(),
        account: "usr-TEST000001".to_owned(),
        session_id: "ses-TEST000001".to_owned(),
    };
    let value = serde_json::to_value(&classify).expect("classify serialises");
    assert_eq!(value["workspaceRoot"], json!("/home/u/project"));
    assert_eq!(value["account"], json!("usr-TEST000001"));
    assert_eq!(value["sessionId"], json!("ses-TEST000001"));
    let answer = ClassifyAnswer {
        scope: ScopeAnswer::Outside,
    };
    let value = serde_json::to_value(answer).expect("answer serialises");
    assert_eq!(value["scope"], json!("outside"));
}

#[test]
fn scope_answers_round_trip_in_both_directions() {
    let pairs = [
        ("workspace", ScopeAnswer::Workspace),
        ("outside", ScopeAnswer::Outside),
        ("state", ScopeAnswer::State),
        ("unknown", ScopeAnswer::Unknown),
    ];
    for (text, scope) in pairs {
        assert_eq!(ScopeAnswer::from_str(text), Some(scope), "decode {text}");
        assert_eq!(scope.as_str(), text, "encode {text}");
        let answer = ClassifyAnswer { scope };
        let value = serde_json::to_value(answer).expect("answer serialises");
        assert_eq!(value["scope"], json!(text));
        let back: ClassifyAnswer = serde_json::from_value(value).expect("answer decodes");
        assert_eq!(back.scope, scope);
    }
    // The wire is lower-case only: a capitalised word never matches.
    assert_eq!(ScopeAnswer::from_str("Workspace"), None);
    assert_eq!(ScopeAnswer::from_str(""), None);
}

#[test]
fn the_parent_specs_job_strings_are_pinned() {
    assert_eq!(
        JOB_STATES,
        [
            "accepted",
            "running",
            "finished",
            "failed",
            "cancelled",
            "timed_out"
        ]
    );
    assert_eq!(EXECUTOR_SUBSCRIBE, "executor.subscribe");
    assert_eq!(JOB_CLASSIFY, "job.classify");
    assert_eq!(JOB_OFFER, "job.offer");
    assert_eq!(JOB_OUTPUT, "job.output");
    assert_eq!(JOB_RESULT, "job.result");
    assert_eq!(JOB_CANCEL, "job.cancel");
}

#[test]
fn an_oversized_offer_encodes_past_the_frame_cap() {
    let huge = "x".repeat(MAX_DAEMON_FRAME_BYTES);
    let offer = JobOffer {
        job_id: "job-1".to_owned(),
        session_id: "ses-1".to_owned(),
        seq: 1,
        tool: "execute_command".to_owned(),
        input: json!({ "command": huge }),
        cwd: None,
        workspace_root: "/home/u/project".to_owned(),
        timeout_seconds: 300,
        account: "usr-1".to_owned(),
        fingerprint: String::new(),
    };
    let request = DaemonRequest::new("f1", JOB_OFFER)
        .with("offer", serde_json::to_value(&offer).expect("offer value"));
    let bytes = serde_json::to_vec(&request).expect("request encodes");
    assert!(
        bytes.len() > MAX_DAEMON_FRAME_BYTES,
        "an offer this large cannot travel: {} bytes",
        bytes.len()
    );
}

#[test]
fn hello_selects_the_highest_common_version() {
    assert_eq!(EXECUTOR_HELLO, "executor.hello");
    assert_eq!(select_common_version(1, 3, 2, 4), Some(3));
    assert_eq!(select_common_version(2, 2, 2, 2), Some(2));
    assert_eq!(select_common_version(1, 2, 3, 4), None);
    assert_eq!(select_common_version(4, 3, 1, 9), None);
}

#[test]
fn hello_request_defaults_absent_fields() {
    let req: HelloRequest =
        serde_json::from_value(json!({"protocolMin": 2, "protocolMax": 2})).unwrap();
    assert!(req.capabilities.is_empty());
    assert!(req.executor_version.is_empty());
    let value = serde_json::to_value(&req).expect("hello serialises");
    assert_eq!(value["protocolMin"], json!(2));
    assert_eq!(value["protocolMax"], json!(2));
    assert!(req.shell.is_empty(), "absent shell defaults empty");
    assert!(req.sandbox.is_empty(), "absent sandbox defaults empty");
}

/// The v3 bridge job (2026-12-12): one command, the confined
/// root and the turn budget — nothing tool-shaped travels.
#[test]
fn job_run_roundtrips_the_bridge_shape() {
    use openbutler_protocol::job::{EXECUTOR_PROTOCOL_VERSION, JOB_RUN, JobRun};
    assert_eq!(JOB_RUN, "job.run");
    assert_eq!(EXECUTOR_PROTOCOL_VERSION, 3);
    let run = JobRun {
        job_id: "job-9".to_owned(),
        command: "echo hi".to_owned(),
        cwd: None,
        workspace_root: "/ws".to_owned(),
        timeout_seconds: 30,
    };
    let value = serde_json::to_value(&run).expect("run serialises");
    assert_eq!(value["jobId"], json!("job-9"));
    assert_eq!(value["command"], json!("echo hi"));
    assert_eq!(value["workspaceRoot"], json!("/ws"));
    assert_eq!(value["timeoutSeconds"], json!(30));
    assert!(value.get("cwd").is_none(), "absent cwd stays absent");
    let back: JobRun = serde_json::from_value(value).expect("run parses");
    assert_eq!(back, run);
}
