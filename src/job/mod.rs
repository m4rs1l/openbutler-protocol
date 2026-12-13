//! The `job.*` frames a remote origin executor travels on
//! (spec: remote client executor, faz8a task 1).
//!
//! The daemon routes an approved tool call to the workspace's origin
//! machine as an offer; the origin classifies, executes and streams the
//! result back. The wire is additive: frame names, the lifecycle strings
//! and these five shapes pin the vocabulary every later faz8 task reads.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The origin registers itself on the WebSocket door with this action.
pub const EXECUTOR_SUBSCRIBE: &str = "executor.subscribe";

/// The origin opens with this frame to negotiate the wire version
/// before auth (packaging spec section 7). Read leniently by the door:
/// it is the one frame allowed to arrive outside the strict envelope
/// version gate, because its whole job is to agree that version.
pub const EXECUTOR_HELLO: &str = "executor.hello";

/// The daemon asks the origin where a call would land (scope).
pub const JOB_CLASSIFY: &str = "job.classify";

/// The daemon hands an approved call to the origin.
pub const JOB_OFFER: &str = "job.offer";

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

/// What a call would touch, decided where the files live.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifyRequest {
    /// The tool the daemon is about to offer.
    pub tool: String,
    /// The call's arguments, shaped as the tool schema declares them.
    pub input: Value,
    /// The origin's current directory, when the call names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The session's locked workspace root (owner rule: chosen at session
    /// start, frozen with the first message).
    pub workspace_root: String,
    /// The account the call runs for — the origin derives the same
    /// per-account scratch root the daemon would. Empty from older
    /// daemons.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// The session that asked for the call.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session_id: String,
}

/// Where a call lands; the wire strings are lower-case.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScopeAnswer {
    /// Inside the workspace grant: read and write without asking.
    #[serde(rename = "workspace")]
    Workspace,
    /// Outside every grant: the approval gate decides.
    #[serde(rename = "outside")]
    Outside,
    /// The application's own data: never on offer, never approved.
    #[serde(rename = "state")]
    State,
    /// Not established: fail closed, ask.
    #[serde(rename = "unknown")]
    Unknown,
}

impl ScopeAnswer {
    /// The wire word for this answer.
    pub const fn as_str(self) -> &'static str {
        match self {
            ScopeAnswer::Workspace => "workspace",
            ScopeAnswer::Outside => "outside",
            ScopeAnswer::State => "state",
            ScopeAnswer::Unknown => "unknown",
        }
    }

    /// Parse a wire word; only lower-case answers exist. Deliberately not
    /// the `FromStr` trait: a wire word that does not match is an absent
    /// answer (`None`), not an error to carry.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(text: &str) -> Option<Self> {
        match text {
            "workspace" => Some(ScopeAnswer::Workspace),
            "outside" => Some(ScopeAnswer::Outside),
            "state" => Some(ScopeAnswer::State),
            "unknown" => Some(ScopeAnswer::Unknown),
            _ => None,
        }
    }
}

/// The origin's answer to [`ClassifyRequest`].
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifyAnswer {
    /// Where the call would land.
    pub scope: ScopeAnswer,
}

/// An approved call handed to the origin.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobOffer {
    /// Unique per call; the origin echoes it on every answer.
    pub job_id: String,
    /// The session that asked for the call.
    pub session_id: String,
    /// Monotonic within the job: output frames order by it.
    pub seq: u64,
    /// The tool name, as the catalog spells it.
    pub tool: String,
    /// The call's arguments.
    pub input: Value,
    /// The working directory for the call, when the call names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The locked workspace root the offer runs under.
    pub workspace_root: String,
    /// The daemon's turn budget for this call, in seconds.
    pub timeout_seconds: u64,
    /// The account the job belongs to (container naming, audit).
    pub account: String,
    /// Fingerprint of the exact approved call (tool, input,
    /// workspace), recomputed by the origin before spawning: drift
    /// between approval and spawn fails the job. Empty from older
    /// daemons, which the origin runs unverified.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fingerprint: String,
}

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
    /// The tool's own result value, when the origin ran a non-shell
    /// tool: the daemon returns it verbatim instead of reconstructing
    /// a shell-shaped answer from streamed chunks. Absent on the
    /// shell path (chunks + exit code carry it, as before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Box<Value>>,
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

/// A reconnecting origin asks for everything after `last_seq`.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobResume {
    /// The highest sequence the origin already holds for the job.
    pub last_seq: u64,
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
