//! The notification contract: one human-facing inbox, produced and read
//! through the daemon.
//!
//! Three planes stay separate on purpose: the operational log is for
//! diagnostics, the audit chain is security evidence, and a notification
//! is one thing only — a person should know or act on something. The
//! inbox lives in the daemon (state, identity, redaction and the read
//! state all belong there); a client emits and reads through these
//! actions and renders what comes back.

use serde::{Deserialize, Serialize};

/// The levels a notification may carry — human attention levels, not the
/// operational log's five.
pub const LEVELS: [&str; 3] = ["info", "warn", "error"];

/// The title ceiling in characters (UTF-8 bytes).
pub const TITLE_MAX: usize = 200;
/// The body ceiling in characters (UTF-8 bytes).
pub const BODY_MAX: usize = 4096;
/// The dedupe key ceiling — one key, one notification, ever.
pub const DEDUPE_KEY_MAX: usize = 512;

/// A kind names what happened in `category.thing` shape — the same rule
/// the event catalog keeps, so one naming discipline spans both planes.
pub fn is_valid_kind(kind: &str) -> bool {
    crate::eventlog::is_valid_event_name(kind)
}

/// One inbox row as every client sees it. The daemon composes this; a
/// client renders it and computes nothing.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationView {
    /// The notification id (`notif-` prefix).
    pub id: String,
    /// What happened, `category.thing`.
    pub kind: String,
    /// `info`, `warn` or `error`.
    pub level: String,
    /// The short headline.
    pub title: String,
    /// The longer text; empty when the title says everything.
    pub body: String,
    /// The session this notification points at, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Who produced it: `local`, a session id, or `daemon`.
    pub source: String,
    /// When it was produced (RFC 3339, UTC).
    pub created_at: String,
    /// Whether someone has read it.
    pub read: bool,
}
