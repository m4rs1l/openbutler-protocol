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
}
