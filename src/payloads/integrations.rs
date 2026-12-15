//! The integrations family and the catalog's remaining actions: the
//! notifications inbox, the catalog pickers, the runtime saves,
//! permissions, mcp and schedule — validated here in the daemon's
//! historical order with its exact sentences. The two deep ladders
//! (`schedule.manage`'s input grammar, `permissions.manage`'s flag
//! grammar) keep validating daemon-side; only their top-level shape
//! lives here.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::ValidationError;
use crate::notifications::{BODY_MAX, DEDUPE_KEY_MAX, TITLE_MAX};
use crate::payload::{require_integer, require_string};
use crate::runtime::{ApprovalPolicy, ApprovalsReviewer, SandboxMode};

use super::Payload;

/// `catalog.listProviders` carries no payload fields.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct CatalogListProvidersPayload {}

impl Payload for CatalogListProvidersPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// `catalog.listModels` — the provider to list.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct CatalogListModelsPayload {
    pub provider: String,
}

impl Payload for CatalogListModelsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            provider: require_string(payload.get("provider"), "provider", 128)?,
        })
    }
}

/// `catalog.listToolModels` — the optional provider/filter/limit.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct CatalogListToolModelsPayload {
    pub provider: Option<String>,
    pub filter: Option<String>,
    pub limit: Option<u64>,
}

impl Payload for CatalogListToolModelsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let provider = optional(payload, "provider", 128)?;
        let filter = optional(payload, "filter", 256)?;
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_integer(Some(value), "limit", 0, 100_000)?),
        };
        Ok(Self {
            provider,
            filter,
            limit,
        })
    }
}

/// An optional bounded string filter: absent or null means none.
fn optional(
    payload: &Map<String, Value>,
    name: &'static str,
    max_bytes: usize,
) -> Result<Option<String>, ValidationError> {
    match payload.get(name) {
        None | Some(Value::Null) => Ok(None),
        value => require_string(value, name, max_bytes).map(Some),
    }
}

/// `auto_review.approve` — an absent index lists the denials.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct AutoReviewApprovePayload {
    pub index: Option<u64>,
}

impl Payload for AutoReviewApprovePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let index = match payload.get("index") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_integer(Some(value), "index", 1, 1_000)?),
        };
        Ok(Self { index })
    }
}

/// `workspace.acknowledge-root` — the workspace record to acknowledge;
/// a missing id stays the store's answer, never a payload refusal.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct WorkspaceAcknowledgeRootPayload {
    pub id: String,
}

impl Payload for WorkspaceAcknowledgeRootPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            id: payload
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        })
    }
}

/// `runtime.save-reasoning` — the reasoning variant to remember.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct RuntimeSaveReasoningPayload {
    pub variant_id: String,
}

impl Payload for RuntimeSaveReasoningPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            variant_id: require_string(payload.get("variantId"), "variantId", 256)?,
        })
    }
}

/// `runtime.save-show-reasoning` — the visibility flag, required.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct RuntimeSaveShowReasoningPayload {
    pub visible: bool,
}

impl Payload for RuntimeSaveShowReasoningPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let visible = match payload.get("visible") {
            Some(Value::Bool(flag)) => *flag,
            _ => return Err(ValidationError::PayloadVisibleBool),
        };
        Ok(Self { visible })
    }
}

/// `runtime.save-approval-mode` — the closed mode set.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct RuntimeSaveApprovalModePayload {
    pub mode: String,
}

impl Payload for RuntimeSaveApprovalModePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let mode = payload.get("mode").and_then(Value::as_str);
        match mode {
            Some(mode @ ("workspace" | "auto-review" | "full-access")) => Ok(Self {
                mode: mode.to_owned(),
            }),
            _ => Err(ValidationError::PayloadApprovalModeSet),
        }
    }
}

/// `notifications.emit` — the inbox row, in the daemon's order; null
/// means the documented default for `body` and `level`.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct NotificationsEmitPayload {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub level: String,
    pub session: Option<String>,
    pub dedupe_key: Option<String>,
    pub extra: Option<Map<String, Value>>,
}

impl Payload for NotificationsEmitPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let kind = require_string(payload.get("kind"), "kind", 64)?;
        let title = require_string(payload.get("title"), "title", TITLE_MAX)?;
        let body = match payload.get("body") {
            None | Some(Value::Null) => String::new(),
            Some(value) => require_string(Some(value), "body", BODY_MAX)?,
        };
        let level = match payload.get("level") {
            None | Some(Value::Null) => "info".to_owned(),
            Some(value) => require_string(Some(value), "level", 16)?,
        };
        let session = optional(payload, "session", 64)?;
        let dedupe_key = optional(payload, "dedupeKey", DEDUPE_KEY_MAX)?;
        let extra = match payload.get("extra") {
            None | Some(Value::Null) => None,
            Some(Value::Object(map)) => Some(map.clone()),
            Some(_) => return Err(ValidationError::PayloadExtraObject),
        };
        Ok(Self {
            kind,
            title,
            body,
            level,
            session,
            dedupe_key,
            extra,
        })
    }
}

/// `notifications.list` — the inbox window.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct NotificationsListPayload {
    pub limit: u64,
    pub unread_only: bool,
    pub kind: Option<String>,
}

impl Payload for NotificationsListPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => 20,
            Some(value) => value
                .as_u64()
                .ok_or(ValidationError::PayloadNotificationsLimit)?,
        };
        let unread_only = match payload.get("unreadOnly") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(ValidationError::PayloadUnreadOnly),
        };
        let kind = optional(payload, "kind", 64)?;
        Ok(Self {
            limit,
            unread_only,
            kind,
        })
    }
}

/// `notifications.mark-read` — one id or the whole inbox; the combo
/// gate answers when neither target is present.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct NotificationsMarkReadPayload {
    pub all: bool,
    pub notification_id: Option<String>,
}

impl Payload for NotificationsMarkReadPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let all = match payload.get("all") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(ValidationError::PayloadMarkAll),
        };
        let notification_id = optional(payload, "notificationId", 64)?;
        if !all && notification_id.is_none() {
            return Err(ValidationError::PayloadMarkTarget);
        }
        Ok(Self {
            all,
            notification_id,
        })
    }
}

/// `permissions.set-mode` — the four accepted spellings (`ask` is the
/// v1 value that migrates to the folder-scoped default).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct PermissionsSetModePayload {
    pub mode: String,
}

impl Payload for PermissionsSetModePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        match payload.get("mode").and_then(Value::as_str) {
            Some(mode @ ("workspace" | "ask" | "auto-review" | "full-access")) => Ok(Self {
                mode: mode.to_owned(),
            }),
            _ => Err(ValidationError::PayloadApprovalModeSet),
        }
    }
}

/// `permissions.manage` — the flag grammar (timeouts, review model)
/// stays daemon-side; this documents the top-level shape.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct PermissionsManagePayload {
    pub mode: Option<String>,
    pub review_timeout_seconds: Option<Value>,
    pub approval_timeout_seconds: Option<Value>,
    pub review_model: Option<String>,
}

impl Payload for PermissionsManagePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            mode: payload
                .get("mode")
                .and_then(Value::as_str)
                .map(str::to_owned),
            review_timeout_seconds: payload.get("reviewTimeoutSeconds").cloned(),
            approval_timeout_seconds: payload.get("approvalTimeoutSeconds").cloned(),
            review_model: payload
                .get("reviewModel")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// `schedule.manage` — the envelope object; the per-command grammar
/// (add/remove/list, the schedule shape) is the daemon's ladder.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct ScheduleManagePayload {
    pub input: Map<String, Value>,
}

impl Payload for ScheduleManagePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        match payload.get("input").and_then(Value::as_object) {
            Some(input) => Ok(Self {
                input: input.clone(),
            }),
            None => Err(ValidationError::PayloadInputObject),
        }
    }
}

/// `mcp.manage` — the command set, validated early: the ladder's
/// remote-refusal only ever fires for in-set commands, so the split
/// cannot change which sentence a request meets first.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct McpManagePayload {
    pub command: Option<String>,
    /// The account whose MCP set the command addresses. Absent means
    /// the caller's own account for reads; writes from a trusted local
    /// caller must name the target account (the daemon refuses a
    /// write without one in its own sentence).
    pub account: Option<String>,
}

impl Payload for McpManagePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let account = match payload.get("account") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "account", 256)?),
        };
        match payload.get("command").and_then(Value::as_str) {
            None => Ok(Self {
                command: None,
                account,
            }),
            Some(command @ ("list" | "add" | "remove")) => Ok(Self {
                command: Some(command.to_owned()),
                account,
            }),
            Some(_) => Err(ValidationError::PayloadMcpCommand),
        }
    }
}

/// `oauth.begin` — start the authorization-code flow for one HTTP
/// MCP server of one account. The answer carries the authorization
/// URL; the pending flow (verifier, state, issuer) is daemon state.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct OAuthBeginPayload {
    pub server_id: String,
    pub account: Option<String>,
}

impl Payload for OAuthBeginPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            server_id: require_string(payload.get("serverId"), "serverId", 256)?,
            account: match payload.get("account") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_string(Some(value), "account", 256)?),
            },
        })
    }
}

/// `oauth.complete` — finish the flow from the callback URL the
/// user pasted back after approving in their browser.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct OAuthCompletePayload {
    pub server_id: String,
    pub account: Option<String>,
    pub callback_url: String,
}

impl Payload for OAuthCompletePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            server_id: require_string(payload.get("serverId"), "serverId", 256)?,
            account: match payload.get("account") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_string(Some(value), "account", 256)?),
            },
            callback_url: require_string(payload.get("callbackUrl"), "callbackUrl", 4096)?,
        })
    }
}

/// `sandbox.network` — one account's sandbox egress: read the mode
/// and allowlist (`get`, the default when no command is sent), set
/// the mode (`set` + network), or edit the allowlist (`allow` /
/// `remove` + domain). The spelled mode and domain validity are
/// the daemon's call; this layer only shapes the request.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SandboxNetworkPayload {
    pub command: String,
    /// The account whose sandbox is addressed. Absent means the
    /// caller's own account; naming another account is refused by
    /// the daemon unless the caller is the machine identity.
    pub account: Option<String>,
    /// The target mode for `set` (off / restricted / open).
    pub network: Option<String>,
    /// The domain for `allow` / `remove`.
    pub domain: Option<String>,
}

impl Payload for SandboxNetworkPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let command = match payload.get("command") {
            None | Some(Value::Null) => "get".to_owned(),
            Some(value) => {
                let command = require_string(Some(value), "command", 32)?;
                match command.as_str() {
                    "get" | "set" | "allow" | "remove" => command,
                    _ => return Err(ValidationError::PayloadSandboxCommand),
                }
            }
        };
        Ok(Self {
            command,
            account: match payload.get("account") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_string(Some(value), "account", 256)?),
            },
            network: match payload.get("network") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_string(Some(value), "network", 32)?),
            },
            domain: match payload.get("domain") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_string(Some(value), "domain", 253)?),
            },
        })
    }
}

/// An optional `sandboxMode` axis: absent or null means "leave it",
/// anything else must spell one of the three closed values.
pub(super) fn optional_sandbox_mode(
    payload: &Map<String, Value>,
) -> Result<Option<SandboxMode>, ValidationError> {
    match payload.get("sandboxMode") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| ValidationError::PayloadSandboxMode),
    }
}

/// An optional `approvalPolicy` axis, granular object included.
pub(super) fn optional_approval_policy(
    payload: &Map<String, Value>,
) -> Result<Option<ApprovalPolicy>, ValidationError> {
    match payload.get("approvalPolicy") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| ValidationError::PayloadApprovalPolicy),
    }
}

/// An optional `approvalsReviewer` axis.
pub(super) fn optional_approvals_reviewer(
    payload: &Map<String, Value>,
) -> Result<Option<ApprovalsReviewer>, ValidationError> {
    match payload.get("approvalsReviewer") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| ValidationError::PayloadApprovalsReviewer),
    }
}

/// `settings.set-policy` — any subset of the policy axes as the
/// host seed defaults for new sessions, plus the reviewer timeouts
/// and model the flag grammar already carried (`permissions.manage`).
/// The timeout values stay lenient here (the daemon's ladder owns
/// their grammar, exactly as it did); the axes are closed sets.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct SetPolicyPayload {
    pub sandbox_mode: Option<SandboxMode>,
    pub approval_policy: Option<ApprovalPolicy>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
    pub review_timeout_seconds: Option<Value>,
    pub approval_timeout_seconds: Option<Value>,
    pub review_model: Option<String>,
}

impl Payload for SetPolicyPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            sandbox_mode: optional_sandbox_mode(payload)?,
            approval_policy: optional_approval_policy(payload)?,
            approvals_reviewer: optional_approvals_reviewer(payload)?,
            review_timeout_seconds: payload.get("reviewTimeoutSeconds").cloned(),
            approval_timeout_seconds: payload.get("approvalTimeoutSeconds").cloned(),
            review_model: payload
                .get("reviewModel")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// `runtime.save-policy` — the caller's account seed axes (the
/// successor of `runtime.save-approval-mode`): each axis is written
/// only when present, and only ever seeds new sessions.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct RuntimeSavePolicyPayload {
    pub sandbox_mode: Option<SandboxMode>,
    pub approval_policy: Option<ApprovalPolicy>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
}

impl Payload for RuntimeSavePolicyPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            sandbox_mode: optional_sandbox_mode(payload)?,
            approval_policy: optional_approval_policy(payload)?,
            approvals_reviewer: optional_approvals_reviewer(payload)?,
        })
    }
}

/// `session.set-policy` — stamp axes onto one session: the named
/// session, or the attached one when `sessionId` is absent. Absent
/// axes keep their stored values.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionSetPolicyPayload {
    pub session_id: Option<String>,
    pub sandbox_mode: Option<SandboxMode>,
    pub approval_policy: Option<ApprovalPolicy>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
}

impl Payload for SessionSetPolicyPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let session_id = match payload.get("sessionId") {
            None | Some(Value::Null) => None,
            value => Some(require_string(value, "sessionId", 64)?),
        };
        Ok(Self {
            session_id,
            sandbox_mode: optional_sandbox_mode(payload)?,
            approval_policy: optional_approval_policy(payload)?,
            approvals_reviewer: optional_approvals_reviewer(payload)?,
        })
    }
}

/// `rules.manage` pattern bounds (the per-account MCP discipline:
/// closed and bounded): token positions, alternatives per position,
/// and the byte cap of one token.
pub const RULE_PATTERN_MAX_TOKENS: usize = 32;
pub const RULE_PATTERN_MAX_ALTERNATIVES: usize = 32;
pub const RULE_TOKEN_MAX_BYTES: usize = 256;
pub const RULE_JUSTIFICATION_MAX_BYTES: usize = 512;

/// One command-prefix rule's decision.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleDecision {
    Allow,
    Prompt,
    Forbidden,
}

/// `rules.manage` — add, list, or remove one per-account command
/// prefix rule (the MCP-management shape: the caller's own account
/// unless `account` names another, which the daemon refuses unless
/// the caller is the machine identity). A pattern is one token
/// position per entry, each entry the literal alternatives that
/// position accepts; a single-element entry is a literal token.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct RulesManagePayload {
    pub command: Option<String>,
    pub account: Option<String>,
    pub pattern: Option<Vec<Vec<String>>>,
    pub decision: Option<RuleDecision>,
    pub justification: Option<String>,
    pub rule_id: Option<String>,
}

impl Payload for RulesManagePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let account = match payload.get("account") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "account", 256)?),
        };
        let command = match payload.get("command").and_then(Value::as_str) {
            None => None,
            Some(command @ ("list" | "add" | "remove")) => Some(command.to_owned()),
            Some(_) => return Err(ValidationError::PayloadRulesCommand),
        };
        let pattern = match payload.get("pattern") {
            None | Some(Value::Null) => None,
            Some(value) => Some(parse_rule_pattern(value)?),
        };
        let decision = match payload.get("decision") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                serde_json::from_value(value.clone())
                    .map_err(|_| ValidationError::PayloadRuleDecision)?,
            ),
        };
        let justification = match payload.get("justification") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(
                Some(value),
                "justification",
                RULE_JUSTIFICATION_MAX_BYTES,
            )?),
        };
        let rule_id = match payload.get("ruleId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "ruleId", 64)?),
        };
        // Per-command requirements ride with the command: an add
        // without its pattern or decision, and a remove without its
        // rule id, cannot be acted on.
        match command.as_deref() {
            Some("add") => {
                if pattern.is_none() {
                    return Err(ValidationError::PayloadRulePattern);
                }
                if decision.is_none() {
                    return Err(ValidationError::PayloadRuleDecision);
                }
            }
            Some("remove") if rule_id.is_none() => {
                return Err(ValidationError::PayloadString {
                    name: "ruleId",
                    max_bytes: 64,
                });
            }
            _ => {}
        }
        Ok(Self {
            command,
            account,
            pattern,
            decision,
            justification,
            rule_id,
        })
    }
}

/// One rule pattern: a non-empty list of positions, each a non-empty
/// list of bounded literal alternatives.
fn parse_rule_pattern(value: &Value) -> Result<Vec<Vec<String>>, ValidationError> {
    let Some(positions) = value.as_array() else {
        return Err(ValidationError::PayloadRulePattern);
    };
    if positions.is_empty() || positions.len() > RULE_PATTERN_MAX_TOKENS {
        return Err(ValidationError::PayloadRulePattern);
    }
    let mut pattern = Vec::with_capacity(positions.len());
    for position in positions {
        let Some(alternatives) = position.as_array() else {
            return Err(ValidationError::PayloadRulePattern);
        };
        if alternatives.is_empty() || alternatives.len() > RULE_PATTERN_MAX_ALTERNATIVES {
            return Err(ValidationError::PayloadRulePattern);
        }
        let mut tokens = Vec::with_capacity(alternatives.len());
        for token in alternatives {
            let Some(text) = token.as_str() else {
                return Err(ValidationError::PayloadRulePattern);
            };
            if text.is_empty() || text.len() > RULE_TOKEN_MAX_BYTES {
                return Err(ValidationError::PayloadRulePattern);
            }
            tokens.push(text.to_owned());
        }
        pattern.push(tokens);
    }
    Ok(pattern)
}

/// One stored rule in a `rules.manage` answer, as the daemon
/// composes it. `justification` is omitted while empty; `account`
/// rides only on machine-identity listings that name an account.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleRecord {
    pub id: String,
    pub pattern: Vec<Vec<String>>,
    pub decision: RuleDecision,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub justification: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

/// The `rules.manage` list answer.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesListAnswer {
    pub rules: Vec<RuleRecord>,
}
