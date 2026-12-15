//! The session family's request payloads: the six position-stable
//! `attach` fields and every `session.*` payload, parsed in the
//! daemon's historical check order with its exact sentences.
//!
//! Fields whose validation is conditional or depends on branch logic
//! (attach's chat/schedule/worker ladder, `session.send`'s message
//! shape, `session.add-entry`'s entry shape) are extracted leniently
//! here and stay validated where they always were — in the daemon arm.

use serde_json::{Map, Value};

use crate::error::ValidationError;
use crate::payload::{require_integer, require_string};
use crate::runtime::{ApprovalPolicy, ApprovalsReviewer, LocalClientKind, SandboxMode};

use super::integrations::{
    optional_approval_policy, optional_approvals_reviewer, optional_sandbox_mode,
};
use crate::session::read::{self, EntriesRangeRequest};

use super::Payload;

/// The attach workspaceRoot byte cap — the wire's, owned here.
pub const WORKSPACE_ROOT_MAX_BYTES: usize = 32 * 1024;

/// Whether a path string is absolute in *either* wire syntax: POSIX
/// (`/…`) or Windows (`C:\…`, `C:/…`, `\\…`). A workspace root may
/// name a folder on the client's machine, whose syntax the daemon's
/// platform cannot judge — the executing machine validates its own
/// paths at job time; this gate only refuses relative spellings.
fn is_absolute_anywhere(path: &str) -> bool {
    if path.starts_with('/') || path.starts_with('\\') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}
/// `session.search` `limit` bounds and default (the daemon's page math
/// must agree; a daemon test pins the two together).
pub const SEARCH_LIMIT_MAX: u64 = 50;
pub const SEARCH_LIMIT_DEFAULT: i64 = 8;
/// `session.search` `offset` ceiling: JS `Number.MAX_SAFE_INTEGER`.
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
/// The `answer` text ceiling, in bytes (`10000 characters` in the sentence).
const ANSWER_MAX_BYTES: usize = 10_000;

/// `attach` — the six position-stable top fields, validated here in the
/// daemon's order; the branch ladder's fields ride along leniently.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct AttachPayload {
    pub client_kind: LocalClientKind,
    pub entries_window: Option<i64>,
    pub workspace_root: Option<String>,
    pub origin_id: Option<String>,
    /// The fresh chat's explicit provider/model pair, stamped on
    /// the draft at creation. Both or neither; there is no default.
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    /// The fresh chat's policy axes, stamped on the draft at
    /// creation (and re-stamped on a continued chat when present);
    /// absent axes keep the seed/session values.
    pub sandbox_mode: Option<SandboxMode>,
    pub approval_policy: Option<ApprovalPolicy>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
    pub isolated_session: Option<bool>,
    pub new_chat_session: Option<bool>,
    // Lenient branch fields: the daemon's ladder validates these where
    // it always did, in its own order.
    pub chat_session_id: Option<String>,
    pub schedule_id: Option<String>,
    pub worker_session_id: Option<String>,
    pub running_worker_of: Option<String>,
    pub project_id: Option<String>,
}

impl Payload for AttachPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        // clientKind: absent means terminal; the set is closed.
        let client_kind = match payload.get("clientKind") {
            None => LocalClientKind::Terminal,
            Some(value) if *value == Value::String("terminal".to_owned()) => {
                LocalClientKind::Terminal
            }
            Some(value) if *value == Value::String("web".to_owned()) => LocalClientKind::Web,
            Some(_) => {
                return Err(ValidationError::PayloadClientKind);
            }
        };
        // entriesWindow: only a web client may window its attach, and
        // the window check is `as_i64` — integral floats stay refused.
        let entries_window = match payload.get("entriesWindow") {
            _ if client_kind != LocalClientKind::Web => None,
            None | Some(Value::Null) => None,
            Some(value) => {
                let window = value.as_i64().filter(|value| (1..=2000).contains(value));
                match window {
                    Some(window) => Some(window),
                    None => return Err(ValidationError::PayloadEntriesWindow),
                }
            }
        };
        // workspaceRoot: the string gate first, then the absolute-path
        // sentence (validateAttachWorkspaceRoot, source L4200).
        let workspace_root = match payload.get("workspaceRoot") {
            None => None,
            Some(root) => {
                let path = require_string(Some(root), "workspaceRoot", WORKSPACE_ROOT_MAX_BYTES)?;
                if !is_absolute_anywhere(&path) {
                    return Err(ValidationError::PayloadWorkspaceRootAbsolute { got: path });
                }
                Some(path)
            }
        };
        // originId: at most 64 bytes, ASCII only; absent means this
        // daemon stamps its own machine id.
        let origin_id = match payload.get("originId") {
            None => None,
            Some(value) => {
                let origin = require_string(Some(value), "originId", 64)?;
                if !origin.is_ascii() {
                    return Err(ValidationError::PayloadOriginAscii);
                }
                Some(origin)
            }
        };
        // isolatedSession: any boolean or absent.
        let isolated_session = match payload.get("isolatedSession") {
            None => None,
            Some(Value::Bool(flag)) => Some(*flag),
            Some(_) => return Err(ValidationError::PayloadIsolatedSessionBool),
        };
        // newChatSession: exactly `true` or absent.
        let new_chat_session = match payload.get("newChatSession") {
            None => None,
            Some(value) if *value == Value::Bool(true) => Some(true),
            Some(_) => return Err(ValidationError::PayloadNewChatTrue),
        };
        // Branch fields, extracted leniently: their sentences belong to
        // the ladder that decides when they apply.
        let provider_id = match payload.get("providerId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "providerId", 256)?),
        };
        let model_id = match payload.get("modelId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "modelId", 512)?),
        };
        let sandbox_mode = optional_sandbox_mode(payload)?;
        let approval_policy = optional_approval_policy(payload)?;
        let approvals_reviewer = optional_approvals_reviewer(payload)?;
        Ok(Self {
            client_kind,
            entries_window,
            workspace_root,
            origin_id,
            provider_id,
            model_id,
            sandbox_mode,
            approval_policy,
            approvals_reviewer,
            isolated_session,
            new_chat_session,
            chat_session_id: payload
                .get("chatSessionId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            schedule_id: payload
                .get("scheduleId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            worker_session_id: payload
                .get("workerSessionId")
                .and_then(Value::as_str)
                .map(str::to_owned),
            running_worker_of: payload
                .get("runningWorkerOf")
                .and_then(Value::as_str)
                .map(str::to_owned),
            project_id: match payload.get("projectId") {
                None | Some(Value::Null) => None,
                Some(value) => value.as_str().map(str::to_owned),
            },
        })
    }
}

/// `session.list` carries no payload fields.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionListPayload {}

impl Payload for SessionListPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// `session.search` — query and paging, in the daemon's order.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionSearchPayload {
    pub query: String,
    pub limit: i64,
    pub offset: i64,
    pub include_outputs: bool,
}

impl Payload for SessionSearchPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        // require_string, then the trim gate: both refusals are the
        // same sentence the daemon always answered.
        let query = match require_string(payload.get("query"), "query", 500) {
            Ok(value) if !value.trim().is_empty() => value.trim().to_owned(),
            _ => {
                return Err(ValidationError::PayloadString {
                    name: "query",
                    max_bytes: 500,
                });
            }
        };
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => SEARCH_LIMIT_DEFAULT,
            Some(value) => require_integer(Some(value), "limit", 1, SEARCH_LIMIT_MAX)? as i64,
        };
        let offset = match payload.get("offset") {
            None | Some(Value::Null) => 0,
            Some(value) => require_integer(Some(value), "offset", 0, MAX_SAFE_INTEGER)? as i64,
        };
        let include_outputs = match payload.get("includeOutputs") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(ValidationError::PayloadIncludeOutputsBool),
        };
        Ok(Self {
            query,
            limit,
            offset,
            include_outputs,
        })
    }
}

/// `session.load` — the chat to open by id.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionLoadPayload {
    pub session_id: String,
}

impl Payload for SessionLoadPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            session_id: read::load_session_id(payload)?,
        })
    }
}

/// `session.new` — an optional project binding.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionNewPayload {
    pub project_id: Option<String>,
    /// The fresh chat's explicit provider/model pair, stamped on
    /// the draft at creation. Both or neither; there is no default.
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
}

impl Payload for SessionNewPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let project_id = match payload.get("projectId") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_str() {
                Some(text) => Some(text.to_owned()),
                None => return Err(ValidationError::PayloadProjectId),
            },
        };
        let provider_id = match payload.get("providerId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "providerId", 256)?),
        };
        let model_id = match payload.get("modelId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "modelId", 512)?),
        };
        Ok(Self {
            project_id,
            provider_id,
            model_id,
        })
    }
}

/// `session.flush` carries no payload fields.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionFlushPayload {}

impl Payload for SessionFlushPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// `session.send` — the message rides as-is; the daemon parses its
/// shape (`session_send::parse_queued_message`), not this module.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionSendPayload {
    pub message: Value,
}

impl Payload for SessionSendPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            message: payload.get("message").cloned().unwrap_or(Value::Null),
        })
    }
}

/// `session.approve` — the decision resolves first, then the id.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionApprovePayload {
    pub decision: bool,
    pub approval_id: String,
}

impl Payload for SessionApprovePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let decision = match payload.get("decision").and_then(Value::as_str) {
            Some("allow" | "always") => true,
            Some("deny") => false,
            _ => return Err(ValidationError::PayloadApprovalDecision),
        };
        let approval_id = require_string(payload.get("approvalId"), "approvalId", 64)?;
        Ok(Self {
            decision,
            approval_id,
        })
    }
}

/// `session.stop` — `keepQueue` is a plain `=== true` check, never a
/// refusal: a non-boolean reads as absent.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionStopPayload {
    pub keep_queue: Option<bool>,
}

impl Payload for SessionStopPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            keep_queue: payload.get("keepQueue").and_then(Value::as_bool),
        })
    }
}

/// `session.compact` — run or defer; `recovery` validates when present.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionCompactPayload {
    pub recovery: bool,
}

impl Payload for SessionCompactPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let recovery = match payload.get("recovery") {
            None => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Err(ValidationError::PayloadRecoveryBool),
        };
        Ok(Self { recovery })
    }
}

/// `session.queue` — ids first, then the closed action set.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionQueuePayload {
    pub session_id: String,
    pub message_id: String,
    pub queue_action: String,
}

impl Payload for SessionQueuePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let session_id = require_string(payload.get("sessionId"), "sessionId", 64)?;
        let message_id = require_string(payload.get("messageId"), "messageId", 64)?;
        let queue_action = match payload.get("queueAction").and_then(Value::as_str) {
            Some(action @ ("steer" | "remove")) => action.to_owned(),
            _ => return Err(ValidationError::PayloadQueueAction),
        };
        Ok(Self {
            session_id,
            message_id,
            queue_action,
        })
    }
}

/// `session.answer` — the question id, then the two answer shapes.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionAnswerPayload {
    pub question_id: String,
    pub answer: Option<String>,
}

impl Payload for SessionAnswerPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let question_id = require_string(payload.get("questionId"), "questionId", 64)?;
        let answer = match payload.get("answer") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => {
                if text.len() > ANSWER_MAX_BYTES {
                    return Err(ValidationError::PayloadAnswerTooLong);
                }
                Some(text.clone())
            }
            Some(_) => return Err(ValidationError::PayloadAnswerShape),
        };
        Ok(Self {
            question_id,
            answer,
        })
    }
}

/// `session.command` — the slash command name; the registry resolves
/// it to a target action whose own payload struct parses next.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionCommandPayload {
    pub name: String,
}

impl Payload for SessionCommandPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            name: require_string(payload.get("name"), "name", 64)?,
        })
    }
}

/// `session.add-entry` — presence only; the entry's shape is the
/// daemon's `parse_session_entry` to refuse.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionAddEntryPayload {
    pub entry: Option<Value>,
}

impl Payload for SessionAddEntryPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            entry: payload.get("entry").cloned(),
        })
    }
}

/// `session.entries-range` — the protocol already owns this parser and
/// shape (`session::read`); the impl here routes it through `Payload`.
impl Payload for EntriesRangeRequest {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        read::entries_range(payload)
    }
}

/// `session.find-attachment` — the attachment id to resolve.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionFindAttachmentPayload {
    pub attachment_id: String,
}

impl Payload for SessionFindAttachmentPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            attachment_id: read::find_attachment_id(payload)?,
        })
    }
}

/// `session.select-model` — provider first, then the model.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionSelectModelPayload {
    pub provider_id: String,
    pub model_id: String,
}

impl Payload for SessionSelectModelPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            provider_id: require_string(payload.get("providerId"), "providerId", 256)?,
            model_id: require_string(payload.get("modelId"), "modelId", 512)?,
        })
    }
}
