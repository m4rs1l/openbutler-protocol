#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The `job.*` wire contract the remote executor rides on
//! (spec: remote client executor, faz8a task 1).

use openbutler_protocol::job::{
    EXECUTOR_HELLO, EXECUTOR_SUBSCRIBE, HelloRequest, JOB_CANCEL, JOB_OUTPUT, JOB_RESULT,
    JOB_STATES, JobOutput, JobResult, select_common_version,
};
use openbutler_protocol::{DaemonRequest, MAX_DAEMON_FRAME_BYTES};
use serde_json::json;

#[test]
fn job_frames_carry_the_wire_keys_the_spec_pins() {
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
        "the result frame carries no tool-shaped value"
    );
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
    assert_eq!(JOB_OUTPUT, "job.output");
    assert_eq!(JOB_RESULT, "job.result");
    assert_eq!(JOB_CANCEL, "job.cancel");
}

#[test]
fn an_oversized_run_encodes_past_the_frame_cap() {
    use openbutler_protocol::job::{JOB_RUN, JobRun};
    let huge = "x".repeat(MAX_DAEMON_FRAME_BYTES);
    let run = JobRun {
        job_id: "job-1".to_owned(),
        command: huge,
        cwd: None,
        workspace_root: "/home/u/project".to_owned(),
        timeout_seconds: 300,
    };
    let request = DaemonRequest::new("f1", JOB_RUN)
        .with("run", serde_json::to_value(&run).expect("run value"));
    let bytes = serde_json::to_vec(&request).expect("request encodes");
    assert!(
        bytes.len() > MAX_DAEMON_FRAME_BYTES,
        "a run this large cannot travel: {} bytes",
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

#[test]
fn subscribe_ack_roundtrips_the_enrollment_shape() {
    use openbutler_protocol::job::ExecutorSubscribeAck;
    let ack = ExecutorSubscribeAck {
        subscribed: true,
        capabilities: vec!["cancel".to_owned()],
        sandbox: "mxc".to_owned(),
        origin_credential: Some("cred-1".to_owned()),
    };
    let value = serde_json::to_value(&ack).expect("ack serialises");
    assert_eq!(value["subscribed"], json!(true));
    assert_eq!(value["capabilities"], json!(["cancel"]));
    assert_eq!(value["sandbox"], json!("mxc"));
    assert_eq!(value["originCredential"], json!("cred-1"));
    let back: ExecutorSubscribeAck = serde_json::from_value(value).expect("ack parses");
    assert_eq!(back, ack);

    let bare = ExecutorSubscribeAck {
        subscribed: true,
        capabilities: Vec::new(),
        sandbox: String::new(),
        origin_credential: None,
    };
    let value = serde_json::to_value(&bare).expect("bare ack serialises");
    assert_eq!(value, json!({ "subscribed": true }));
}

#[test]
fn executor_origin_rows_roundtrip_with_absent_optionals() {
    use openbutler_protocol::payloads::identity::{ExecutorOriginRow, ExecutorOriginsResponse};
    let rows = ExecutorOriginsResponse {
        origins: vec![
            ExecutorOriginRow {
                origin_id: "org-1".to_owned(),
                label: Some("laptop".to_owned()),
                platform: Some("windows-x86_64".to_owned()),
                live: true,
            },
            ExecutorOriginRow {
                origin_id: "org-2".to_owned(),
                label: None,
                platform: None,
                live: false,
            },
        ],
    };
    let value = serde_json::to_value(&rows).expect("rows serialise");
    assert_eq!(value["origins"][0]["originId"], json!("org-1"));
    assert_eq!(value["origins"][0]["live"], json!(true));
    assert!(
        value["origins"][1].get("label").is_none(),
        "absent label stays absent"
    );
    let back: ExecutorOriginsResponse = serde_json::from_value(value).expect("rows parse");
    assert_eq!(back, rows);
}
