//! Runtime view: what the active runtime offers this attachment.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The technical execution boundary a session runs inside
/// (`sandboxMode`): where commands and file tools may write.
#[derive(
    schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxMode {
    ReadOnly,
    #[default]
    WorkspaceWrite,
    DangerFullAccess,
}

/// Per-category prompt switches for the granular approval policy:
/// `true` lets that prompt category surface, `false` auto-rejects it.
/// Every category is present on the wire; the default surfaces all
/// of them (the `on-request` behaviour, split per category).
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GranularPolicy {
    pub sandbox_approval: bool,
    pub rules: bool,
    pub mcp: bool,
    pub request_permissions: bool,
    pub skill_scripts: bool,
}

impl Default for GranularPolicy {
    fn default() -> Self {
        Self {
            sandbox_approval: true,
            rules: true,
            mcp: true,
            request_permissions: true,
            skill_scripts: true,
        }
    }
}

/// When the agent must stop and ask (`approvalPolicy`). The granular
/// variant travels as a `granular`-keyed object.
#[derive(
    schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalPolicy {
    #[default]
    OnRequest,
    Never,
    Granular(GranularPolicy),
}

/// Who answers when a prompt surfaces (`approvalsReviewer`).
#[derive(
    schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalsReviewer {
    #[default]
    User,
    AutoReview,
}

/// Which local surface owns a socket (TS `LocalClientKind`).
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalClientKind {
    Terminal,
    Web,
}

/// Whether the model's reasoning is available, unsupported, or simply
/// unmapped by the adapter (TS `ReasoningSupport`).
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReasoningSupport {
    Available,
    ModelUnsupported,
    AdapterUnmapped,
}

/// One selectable reasoning level with its provider payload
/// (TS `ReasoningVariant`: `{id, label, providerOptions}`).
///
/// `providerOptions` is a namespace-keyed object whose values are themselves
/// JSON objects (`Record<string, Record<string, JSONValue>>`); the inner
/// objects ride as [`Value`] to keep the wire bytes identical.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningVariant {
    pub id: String,
    pub label: String,
    pub provider_options: Map<String, Value>,
}

/// A display-only reasoning level reference on a saved session
/// (`{id, label}` — no provider payload).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningLabel {
    pub id: String,
    pub label: String,
}

/// View of the active runtime, as sent in `snapshot` events and attach
/// results (TS `RuntimeViewData`).
///
/// The TypeScript interface also carries *function* members
/// (`saveReasoningPreference`, `saveShowReasoningPreference`,
/// `saveApprovalModePreference`, `reportRetry`). `JSON.stringify` never emits
/// function values, so they are absent from the wire and omitted here; serde
/// ignores them if a peer ever sends anything under those names anyway.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeViewData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_session_attachments: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_projects: Option<bool>,
    pub workspace_root: String,
    pub model_name: String,
    /// Absent until the host supplies one; readers fall back to `provider_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_name: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    #[serde(deserialize_with = "Option::<i64>::deserialize")]
    pub context_window_tokens: Option<i64>,
    /// The head's configured compaction budget; absent means the identity
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custodian_context_limit_tokens: Option<i64>,
    pub supports_vision: bool,
    pub reasoning_variants: Vec<ReasoningVariant>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub reasoning_metadata_source: Option<String>,
    pub reasoning_support: ReasoningSupport,
    /// Resolved against the runtime's model — already usable as-is.
    pub reasoning_default: String,
    /// The machine's raw stored preference, unresolved; each chat resolves it
    /// against the levels its own model offers.
    pub reasoning_preference: String,
    pub show_reasoning_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_titles: Option<bool>,
    /// The resolved policy triple for this attachment, composed by the
    /// host: the sandbox boundary, when prompts surface, and who
    /// answers them. Each axis is absent until the host supplies it;
    /// the session stamp is the per-session authority this view
    /// reports resolved.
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
}
