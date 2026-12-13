//! The `job.*` frames a remote origin executor travels on
//! (spec: remote client executor, faz8a task 1).
//!
//! The daemon hands the origin one command to run; the origin runs
//! it in its sandbox and streams the result back. Scope decisions
//! and result shaping live on the daemon side — no tool-shaped
//! frame exists on this wire. The wire is additive: frame names,
//! the lifecycle strings and these shapes pin the vocabulary.

use serde::{Deserialize, Serialize};

/// The origin registers itself on the WebSocket door with this action.
pub const EXECUTOR_SUBSCRIBE: &str = "executor.subscribe";

/// The origin opens with this frame to negotiate the wire version
/// before auth (packaging spec section 7). Read leniently by the door:
/// it is the one frame allowed to arrive outside the strict envelope
/// version gate, because its whole job is to agree that version.
pub const EXECUTOR_HELLO: &str = "executor.hello";

/// The origin streams a captured chunk back.
pub const JOB_OUTPUT: &str = "job.output";

/// The origin reports the terminal state of a job.
pub const JOB_RESULT: &str = "job.result";

/// The daemon asks the origin to stop a running job.
pub const JOB_CANCEL: &str = "job.cancel";

/// The wire version the executor door speaks since the bridge
/// redesign (2026-12-12): the executor is a tool-independent
/// runner — the daemon sends one command to run, the executor runs
/// it in its OS-native sandbox and streams the output back. Tool
/// semantics (catalog, gating, translation, result shaping) live
/// entirely on the daemon side; the executor never sees a tool
/// name. Negotiated at hello exactly like the client door's
/// version, and independent of it.
pub const EXECUTOR_PROTOCOL_VERSION: u32 = 3;

/// The daemon hands the origin one command to run (v3 door).
pub const JOB_RUN: &str = "job.run";

/// The job lifecycle, verbatim from the parent spec.
pub const JOB_STATES: [&str; 6] = [
    "accepted",
    "running",
    "finished",
    "failed",
    "cancelled",
    "timed_out",
];

/// One captured chunk of a job's output.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobOutput {
    /// The job this chunk belongs to.
    pub job_id: String,
    /// Monotonic within the job; the replay cursor resumes from it.
    pub seq: u64,
    /// Which stream carried the chunk (`stdout` / `stderr`).
    pub stream: String,
    /// The captured bytes as text.
    pub chunk: String,
}

/// The terminal state of a job.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobResult {
    /// The job this result closes.
    pub job_id: String,
    /// One of [`JOB_STATES`].
    pub state: String,
    /// The process exit code, when the job ran to a process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// The failure sentence, when the job failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The sandbox boundary the run actually executed under
    /// (`bwrap` / `seatbelt` / `mxc` / `none`), when the origin ran
    /// a process. Diagnostic fact for labelling; never a claim the
    /// origin could not prove.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<String>,
}

/// The daemon asks the origin to stop one running job. The job
/// id travels in the payload — never only in the envelope id,
/// which is a correlation id other frames may reuse.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobCancel {
    /// The job to stop.
    pub job_id: String,
}

/// The daemon's answer to `executor.subscribe`: the subscription is
/// live, the door echoes the capabilities the origin declared, and
/// a first-time enrollment carries the minted per-origin credential
/// the origin persists and presents on later claims.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorSubscribeAck {
    pub subscribed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sandbox: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_credential: Option<String>,
}

/// The first frame an executor sends: the versions it can speak and
/// the job features it implements. Binary version numbers are
/// unrelated counters per component; only these declared ranges
/// carry compatibility meaning.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloRequest {
    /// The lowest wire protocol version this executor speaks.
    pub protocol_min: u32,
    /// The highest wire protocol version this executor speaks.
    pub protocol_max: u32,
    /// The executor binary's own release version. Informational
    /// only (diagnostics and support); never compared arithmetically.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub executor_version: String,
    /// Implemented job features by wire name (e.g. `cancel`).
    /// Unknown strings are ignored by the peer, per the additive
    /// wire rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    /// The shell this machine resolves for runs, by dialect key
    /// (`powershell` / `cmd` / `posix`). The daemon generates
    /// commands in this dialect; empty from older executors.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shell: String,
    /// The sandbox boundary runs actually execute under, as the
    /// wire word (`bwrap` / `seatbelt` / `mxc` / `none`). Together
    /// with `shell` this is the origin's declared capability pair;
    /// empty from older executors.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sandbox: String,
}

/// One command the daemon hands the origin to run (v3 door): the
/// whole job. The executor spawns it under its OS-native sandbox in
/// the working directory, streams output chunks, and closes with
/// one terminal result. The child's stdin is empty; anything the
/// command needs travels inside the command line itself.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRun {
    /// Unique per call; the origin echoes it on every answer.
    pub job_id: String,
    /// The command line, in the shell dialect the origin declared
    /// at hello.
    pub command: String,
    /// The working directory, absolute on the origin machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The locked workspace root the run is confined to.
    pub workspace_root: String,
    /// The daemon's budget for this run, in seconds.
    pub timeout_seconds: u64,
}

/// The door's answer to a hello: the one wire version both sides
/// speak for the rest of the connection.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloAnswer {
    /// The negotiated wire protocol version.
    pub chosen_version: u32,
}

/// The highest wire version both ranges speak, or `None` when the
/// ranges are disjoint or either range is inverted.
pub fn select_common_version(
    peer_min: u32,
    peer_max: u32,
    own_min: u32,
    own_max: u32,
) -> Option<u32> {
    if peer_min > peer_max || own_min > own_max || peer_min > own_max || own_min > peer_max {
        return None;
    }
    Some(peer_max.min(own_max))
}
