//! Error types for framing and envelope validation.

/// Frame decoder failure. The message mirrors the TypeScript decoder exactly
/// so both sides report the same text when a peer breaks the cap.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// A frame (across all its chunks) exceeded the configured limit.
    #[error("IPC frame exceeded the 32 MB limit.")]
    ExceededLimit,
}

/// Envelope validation failure (`isDaemonRequest` / `isBasicResponse`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    /// Frame carried a version this host does not speak.
    #[error("Unsupported protocol version {actual}; this host speaks {expected}.")]
    WrongVersion { expected: u32, actual: u32 },
    /// `id` is empty or longer than 64 JS string length units.
    #[error("Request id must be 1-64 characters, got {actual}.")]
    InvalidIdLength { actual: usize },
    /// `action` is empty or longer than 64 JS string length units.
    #[error("Action must be 1-64 characters, got {actual}.")]
    InvalidActionLength { actual: usize },
    /// A response did not echo the requested version.
    #[error("Response version {actual} does not echo the requested version {expected}.")]
    ResponseVersionMismatch { expected: u32, actual: u32 },
    /// A response carried neither the success nor the failure shape.
    #[error("Response carries neither a result nor an error.")]
    MalformedResponse,
    /// A frame exceeded the JSON node or nesting budget before parsing.
    #[error("IPC frame exceeded the JSON structure budget.")]
    JsonBudget,
    /// A payload string failed `requireString`: missing, empty, not a string,
    /// or over the byte cap — one fixed message for all four.
    #[error("{name} must be a non-empty string under {max_bytes} bytes.")]
    PayloadString {
        name: &'static str,
        max_bytes: usize,
    },
    /// A payload number failed `requireInteger`: not a JS integer or outside
    /// the inclusive range — one fixed message for every failure mode.
    #[error("{name} must be an integer between {min} and {max}.")]
    PayloadInteger {
        name: &'static str,
        min: u64,
        max: u64,
    },
    /// `attach` refused the client kind (closed set).
    #[error("clientKind must be terminal or web.")]
    PayloadClientKind,
    /// `attach` refused the entries window (the daemon's `as_i64` gate:
    /// integral floats are refused here, unlike `requireInteger`).
    #[error("entriesWindow must be an integer between 1 and 2000.")]
    PayloadEntriesWindow,
    /// `attach` workspaceRoot passed the string gate but is not absolute.
    #[error(
        "workspaceRoot must be an absolute path on this host (got {got:?}). Omit workspaceRoot to use this host's default workspace."
    )]
    PayloadWorkspaceRootAbsolute { got: String },
    /// `attach` originId carried non-ASCII bytes.
    #[error("originId must be ASCII.")]
    PayloadOriginAscii,
    /// `attach` isolatedSession was present and not a boolean.
    #[error("isolatedSession must be a boolean.")]
    PayloadIsolatedSessionBool,
    /// `attach` newChatSession was present and not `true`.
    #[error("newChatSession must be true.")]
    PayloadNewChatTrue,
    /// `session.search` includeOutputs was present and not a boolean.
    #[error("includeOutputs must be a boolean.")]
    PayloadIncludeOutputsBool,
    /// `session.new` projectId was neither null nor a string.
    #[error("Invalid project ID.")]
    PayloadProjectId,
    /// `session.approve` decision was outside the closed set.
    #[error("Approval decision must be allow, deny, or always.")]
    PayloadApprovalDecision,
    /// `session.compact` recovery was present and not a boolean.
    #[error("recovery must be a boolean.")]
    PayloadRecoveryBool,
    /// `session.queue` queueAction was outside the closed set.
    #[error("Invalid queue action.")]
    PayloadQueueAction,
    /// `session.answer` answer text exceeded the byte ceiling.
    #[error("answer must be at most 10000 characters.")]
    PayloadAnswerTooLong,
    /// `session.answer` answer was neither a string nor null.
    #[error("answer must be a string or null.")]
    PayloadAnswerShape,
    /// `stop` restart was present and not a boolean.
    #[error("restart must be a boolean.")]
    PayloadRestartBool,
    /// `sessions.prune` apply was present and not a boolean.
    #[error("apply must be a boolean.")]
    PayloadApplyBool,
    /// A shared pruning duration failed the grammar (`<digits><m|h|d|w>`).
    #[error("Invalid duration \"{got}\". Use a value like 30d, 12h, 90m, or 2w.")]
    PayloadDurationInvalid { got: String },
    /// `keys.add` keys was missing or not an array of strings.
    #[error("keys must be an array of strings.")]
    PayloadKeysShape,
    /// `keys.add` carried more entries than one call accepts.
    #[error("keys must carry at most {max} entries.")]
    PayloadKeysCount { max: usize },
    /// One key exceeded the credential byte cap.
    #[error("a key is longer than a credential can be.")]
    PayloadKeyTooLong,
    /// `settings.set-listen` listen was missing or neither string nor null.
    #[error("listen must be a host:port address or null.")]
    PayloadListenShape,
    /// `settings.set-agent-computer` op was missing or outside the closed set.
    #[error("op must be enable, disable, or remove.")]
    PayloadAgentComputerOp,
    /// `settings.set-backup-schedule` everySeconds was present but not a whole number.
    #[error("everySeconds must be a whole number of seconds.")]
    PayloadBackupEverySeconds,
    /// `settings.set-update` enabled was missing or not a boolean.
    #[error("enabled must be a boolean.")]
    PayloadEnabledBool,
    /// `settings.set-trusted-paths` paths was missing or neither list nor null.
    #[error("paths must be a list of absolute paths or null.")]
    PayloadPathsShape,
    /// A trusted-paths entry was an empty string.
    #[error("paths entries must be non-empty.")]
    PayloadPathsEntryEmpty,
    /// A trusted-paths entry was a relative path.
    #[error("paths entries must be absolute (got {got:?}).")]
    PayloadPathsEntryAbsolute { got: String },
    /// A whole-number `limit` field was out of range or not whole
    /// (`as_u64` semantics: integral floats are refused).
    #[error("limit must be a whole number between {min} and {max}.")]
    PayloadLimitWhole { min: u64, max: u64 },
    /// `logs.tail` lines was out of range or not whole.
    #[error("lines must be a whole number between 1 and {max}.")]
    PayloadLinesWhole { max: u64 },
    /// A level name outside the five the log surfaces speak.
    #[error("level must be error, warn, info, debug, or trace.")]
    PayloadLevel,
    /// `logs.set-level` category was not a single lowercase segment.
    #[error("category must be a single lowercase segment under 64 bytes, without a dot.")]
    PayloadCategoryShape,
    /// `ledger.prune` kind was outside the closed set.
    #[error("kind must be events or actions.")]
    PayloadKind,
    /// `usage.report` days was out of range or not whole
    /// (`as_i64` semantics: integral floats are refused).
    #[error("days must be a whole number between 1 and 3650.")]
    PayloadDaysRange,
    /// `schedule.manage` input was missing or not an object.
    #[error("input must be an object.")]
    PayloadInputObject,
    /// `notifications.emit` extra was present and not an object.
    #[error("extra must be an object.")]
    PayloadExtraObject,
    /// `runtime.save-show-reasoning` visible was missing or not a boolean.
    #[error("visible must be a boolean.")]
    PayloadVisibleBool,
    /// A mode was outside the accepted spellings.
    #[error("mode must be workspace, auto-review, or full-access.")]
    PayloadApprovalModeSet,
    /// `notifications.list` unreadOnly was present and not a boolean.
    #[error("unreadOnly must be true or false.")]
    PayloadUnreadOnly,
    /// `notifications.mark-read` all was present and not a boolean.
    #[error("all must be true or false.")]
    PayloadMarkAll,
    /// `notifications.mark-read` named neither a notification nor the inbox.
    #[error("pass notificationId to mark one notification, or all: true to mark the inbox read.")]
    PayloadMarkTarget,
    /// `notifications.list` limit was present and not a whole number.
    #[error("limit must be a whole number.")]
    PayloadNotificationsLimit,
    /// `settings.models` command was outside the closed set.
    #[error("command must be add or remove.")]
    PayloadModelsCommand,
    /// `settings.setup` removeProviders was not an array of at most
    /// 32 provider id strings.
    #[error("removeProviders must be an array of at most 32 provider ids.")]
    PayloadRemoveProvidersShape,
    /// `mcp.manage` command was outside the closed set.
    #[error("mcp.manage action must be list, add, or remove.")]
    PayloadMcpCommand,
    /// `sandbox.network` command was outside the closed set.
    #[error("sandbox.network action must be get, set, allow, or remove.")]
    PayloadSandboxCommand,
    /// `status` actions was present, non-null, and not an array of strings.
    #[error("actions must be an array of action names.")]
    PayloadActionsShape,
    /// `sandboxMode` was outside the closed axis set.
    #[error("sandboxMode must be read-only, workspace-write, or danger-full-access.")]
    PayloadSandboxMode,
    /// `approvalPolicy` was outside the closed axis set (a granular
    /// object must carry every category as a boolean).
    #[error("approvalPolicy must be on-request, never, or granular.")]
    PayloadApprovalPolicy,
    /// `approvalsReviewer` was outside the closed axis set.
    #[error("approvalsReviewer must be user or auto-review.")]
    PayloadApprovalsReviewer,
    /// `rules.manage` command was outside the closed set.
    #[error("rules.manage action must be add, list, or remove.")]
    PayloadRulesCommand,
    /// `rules.manage` pattern was missing, empty, or violated the
    /// token/alternative bounds.
    #[error("pattern must be a non-empty list of token alternatives.")]
    PayloadRulePattern,
    /// `rules.manage` decision was outside the closed set.
    #[error("decision must be allow, prompt, or forbidden.")]
    PayloadRuleDecision,
}
