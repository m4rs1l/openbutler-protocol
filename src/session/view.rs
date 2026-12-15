//! Saved-record view: metadata, the full view, the list row, and the
//! older-entries page.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::entry::{SessionEntry, SessionProject};
use crate::runtime::{
    ApprovalPolicy, ApprovalsReviewer, ReasoningLabel, ReasoningSupport, SandboxMode,
};
use crate::screen::ScreenLine;

/// Saved-record fields shared by a full view and a patch view: everything
/// `SavedSession` carries except `entries`, `conversation`, and
/// `conversationArchive` (the conversation arrays never leave the host).
///
/// Used directly as `patch.session`; [`SessionView`] flattens it together with
/// `entries` for snapshot sessions.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<SessionProject>,
    /// Saved-record format version (literal `1` in TypeScript).
    pub version: u32,
    pub id: String,
    pub title: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    /// Content-activity stamp used for ordering; absent on records saved
    /// before the field existed (listing falls back to `updatedAt`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "lastActivityAt"
    )]
    pub last_activity_at: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "showReasoning"
    )]
    pub show_reasoning: Option<bool>,
    /// The levels this session's own model offers; keeps the chat's picker
    /// honest while the shared runtime is bound to another model.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "reasoningVariants"
    )]
    pub reasoning_variants: Option<Vec<ReasoningLabel>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "supportsVision"
    )]
    pub supports_vision: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "reasoningSupport"
    )]
    pub reasoning_support: Option<ReasoningSupport>,
    /// Optional and nullable as in TypeScript; readers treat `null` and an
    /// absent key alike (see docs/ipc-protocol.md, open questions).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "reasoningMetadataSource"
    )]
    pub reasoning_metadata_source: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "reasoningTitles"
    )]
    pub reasoning_titles: Option<bool>,
    /// The session's own sandbox/approval stamp: each axis is
    /// independently optional, and an absent axis resolves from the
    /// seed defaults. A present axis always wins over the seeds.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "sandboxMode"
    )]
    pub sandbox_mode: Option<SandboxMode>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "approvalPolicy"
    )]
    pub approval_policy: Option<ApprovalPolicy>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "approvalsReviewer"
    )]
    pub approvals_reviewer: Option<ApprovalsReviewer>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "workspaceRoot"
    )]
    pub workspace_root: Option<String>,
    /// The workspace record this session binds to; absent on records
    /// saved before workspace records existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "contextTokens"
    )]
    pub context_tokens: Option<i64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "contextEstimateTokens"
    )]
    pub context_estimate_tokens: Option<i64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "contextWindowTokens"
    )]
    pub context_window_tokens: Option<i64>,
    /// Opaque provider/key-pool ids mapped to the last selected key position.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "keyPositions"
    )]
    pub key_positions: Option<Map<String, Value>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "hasUserMessage"
    )]
    pub has_user_message: Option<bool>,
    /// Owner stop/Esc policy survives host restarts.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "automaticWakeHeld"
    )]
    pub automatic_wake_held: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "firstUserMessage"
    )]
    pub first_user_message: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "lastAssistantMessage"
    )]
    pub last_assistant_message: Option<String>,
}

/// A session record with its transcript — `patch` and window math address the
/// entries by absolute host index.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionView {
    #[serde(flatten)]
    pub meta: SessionMeta,
    pub entries: Vec<SessionEntry>,
}

/// Saved-session list row (`SessionSummary`): denormalised so the picker
/// never parses `entries`.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<SessionProject>,
    pub id: String,
    pub title: String,
    pub preview: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "lastActivityAt"
    )]
    pub last_activity_at: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "workspaceRoot"
    )]
    pub workspace_root: Option<String>,
}

/// A page of older transcript addressed by absolute index
/// (`session.entries-range`).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEntriesRange {
    pub from: i64,
    pub to: i64,
    pub total: i64,
    pub entries: Vec<SessionEntry>,
}

/// A saved record with a transcript tail window (`session.load`).
///
/// `entriesFrom`/`totalEntries` are present only when the caller asked
/// for a window; their absence means the full transcript — the shape an
/// older client always received. A record that outgrows the frame cap
/// can therefore still be opened: the tail travels in the load answer and
/// older pages come from `session.entries-range`.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecordWindow {
    #[serde(flatten)]
    pub session: SessionView,
    /// Absolute host index of `session.entries[0]` for a windowed answer.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "entriesFrom"
    )]
    pub entries_from: Option<i64>,
    /// Full transcript length when `entries_from` is present.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "totalEntries"
    )]
    pub total_entries: Option<i64>,
}

/// Answer to `session.list`: the picker rows plus the screen the host
/// composed. A client prints `lines`; `sessions` stays for programmatic
/// consumers that want the data rather than the screen.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionListAnswer {
    pub sessions: Vec<SessionSummary>,
    pub lines: Vec<ScreenLine>,
}
