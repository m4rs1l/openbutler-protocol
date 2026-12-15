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
    use openbutler_protocol::job::{JOB_RUN, JobRun, JobSandbox};
    let huge = "x".repeat(MAX_DAEMON_FRAME_BYTES);
    let run = JobRun {
        job_id: "job-1".to_owned(),
        command: huge,
        cwd: None,
        workspace_root: "/home/u/project".to_owned(),
        timeout_seconds: 300,
        sandbox: JobSandbox::Wrap,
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
    use openbutler_protocol::job::{EXECUTOR_PROTOCOL_VERSION, JOB_RUN, JobRun, JobSandbox};
    assert_eq!(JOB_RUN, "job.run");
    assert_eq!(EXECUTOR_PROTOCOL_VERSION, 3);
    let run = JobRun {
        job_id: "job-9".to_owned(),
        command: "echo hi".to_owned(),
        cwd: None,
        workspace_root: "/ws".to_owned(),
        timeout_seconds: 30,
        sandbox: JobSandbox::Wrap,
    };
    let value = serde_json::to_value(&run).expect("run serialises");
    assert_eq!(value["jobId"], json!("job-9"));
    assert_eq!(value["command"], json!("echo hi"));
    assert_eq!(value["workspaceRoot"], json!("/ws"));
    assert_eq!(value["timeoutSeconds"], json!(30));
    assert_eq!(value["sandbox"], json!("wrap"));
    assert!(value.get("cwd").is_none(), "absent cwd stays absent");
    let back: JobRun = serde_json::from_value(value).expect("run parses");
    assert_eq!(back, run);
}

/// The hosted-process relay frames (origin-scope MCP): byte
/// relay only — no frame carries anything tool-shaped.
#[test]
fn host_frames_roundtrip_the_relay_shape() {
    use openbutler_protocol::job::{
        HOST_CLOSE, HOST_CLOSED, HOST_DATA, HOST_INPUT, HOST_OPEN, HOST_OPENED, HostClose,
        HostClosed, HostData, HostInput, HostOpen, HostOpened, HostedServerInfo,
    };
    assert_eq!(HOST_OPEN, "host.open");
    assert_eq!(HOST_INPUT, "host.input");
    assert_eq!(HOST_CLOSE, "host.close");
    assert_eq!(HOST_OPENED, "host.opened");
    assert_eq!(HOST_DATA, "host.data");
    assert_eq!(HOST_CLOSED, "host.closed");

    let open = HostOpen {
        session_id: "s-1".to_owned(),
        server_id: "echo".to_owned(),
        workspace_root: "/ws".to_owned(),
    };
    let value = serde_json::to_value(&open).expect("open serialises");
    assert_eq!(value["sessionId"], json!("s-1"));
    assert_eq!(value["serverId"], json!("echo"));
    assert_eq!(value["workspaceRoot"], json!("/ws"));
    let back: HostOpen = serde_json::from_value(value).expect("open parses");
    assert_eq!(back, open);

    let input = HostInput {
        session_id: "s-1".to_owned(),
        data_base64: "aGk=".to_owned(),
    };
    let back: HostInput =
        serde_json::from_value(serde_json::to_value(&input).expect("input serialises"))
            .expect("input parses");
    assert_eq!(back, input);

    let close = HostClose {
        session_id: "s-1".to_owned(),
    };
    let back: HostClose =
        serde_json::from_value(serde_json::to_value(&close).expect("close serialises"))
            .expect("close parses");
    assert_eq!(back, close);

    let opened = HostOpened {
        session_id: "s-1".to_owned(),
        ok: false,
        error: Some("no such server".to_owned()),
        boundary: Some("none".to_owned()),
    };
    let value = serde_json::to_value(&opened).expect("opened serialises");
    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["error"], json!("no such server"));
    assert_eq!(value["boundary"], json!("none"));
    let back: HostOpened = serde_json::from_value(value).expect("opened parses");
    assert_eq!(back, opened);

    let data = HostData {
        session_id: "s-1".to_owned(),
        data_base64: "e30=".to_owned(),
    };
    let back: HostData =
        serde_json::from_value(serde_json::to_value(&data).expect("data serialises"))
            .expect("data parses");
    assert_eq!(back, data);

    let closed = HostClosed {
        session_id: "s-1".to_owned(),
        error: None,
    };
    let value = serde_json::to_value(&closed).expect("closed serialises");
    assert!(value.get("error").is_none(), "absent error omits the key");
    let back: HostClosed = serde_json::from_value(value).expect("closed parses");
    assert_eq!(back, closed);

    let info = HostedServerInfo {
        id: "echo".to_owned(),
        transport: "stdio".to_owned(),
        config_hash: "abc123".to_owned(),
        url: None,
    };
    let value = serde_json::to_value(&info).expect("info serialises");
    assert_eq!(value["id"], json!("echo"));
    assert_eq!(value["transport"], json!("stdio"));
    assert_eq!(value["configHash"], json!("abc123"));
    assert!(value.get("url").is_none(), "absent url omits the key");
    let back: HostedServerInfo = serde_json::from_value(value).expect("info parses");
    assert_eq!(back, info);

    let http_info = HostedServerInfo {
        id: "lan".to_owned(),
        transport: "http".to_owned(),
        config_hash: "def456".to_owned(),
        url: Some("http://192.168.1.50:3000/mcp".to_owned()),
    };
    let value = serde_json::to_value(&http_info).expect("http info serialises");
    assert_eq!(value["url"], json!("http://192.168.1.50:3000/mcp"));
    let back: HostedServerInfo = serde_json::from_value(value).expect("http info parses");
    assert_eq!(back, http_info);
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
