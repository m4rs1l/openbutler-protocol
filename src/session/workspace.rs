//! The workspace an attachment runs against: which root, on which
//! execution host, and how it was chosen. The owning account stays on
//! the daemon's record and never travels on the wire.

use serde::{Deserialize, Serialize};

/// Where tool calls for this workspace execute. The wire spelling is
/// stable; the backend behind `container` is the install's boundary
/// (docker today, an OS-native sandbox where one exists).
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionHost {
    /// The machine the client runs on (today's local spawn).
    #[serde(rename = "client")]
    Client,
    /// The account's sandbox boundary.
    #[serde(rename = "container")]
    Container,
}

/// How the workspace came to exist.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceKind {
    /// The user picked a folder at session start.
    #[serde(rename = "selected")]
    Selected,
    /// The agent's own temporary playground (the no-selection fallback).
    #[serde(rename = "scratch")]
    Scratch,
}

/// The workspace as a client sees it on the attach answer.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceView {
    /// The record id sessions bind to.
    pub id: String,
    /// Where this workspace executes.
    pub host: ExecutionHost,
    /// How it was chosen.
    pub kind: WorkspaceKind,
    /// The root path on the executing host.
    pub root: String,
    /// When the owner acknowledged the informed root warning for this
    /// root (`None` = not yet). Additive: older answers omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_warning_ack: Option<i64>,
}

/// The workspace choice an attach request carries (spec: remote client
/// executor, faz8a task2). Both keys are optional and additive: a client
/// that names no folder and no origin attaches exactly as before, and a
/// daemon that predates `originId` ignores it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachSelection {
    /// The folder picked at session start (absent = no selection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_root: Option<String>,
    /// The machine the folder lives on (absent = the daemon stamps its
    /// own machine id). Opaque, at most64 ASCII bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_id: Option<String>,
}
