//! Incremental change frames: the transcript patch, the state snapshot, and
//! the patch envelope that carries them.

use serde::{Deserialize, Serialize};

use super::entry::SessionEntry;
use super::run::RunState;
use super::view::{SessionMeta, SessionView};
use crate::runtime::RuntimeViewData;

/// One queued message reference inside a delta patch.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedEntry {
    pub index: i64,
    pub entry: SessionEntry,
}

/// Which stream a text continuation belongs to. The host labels every
/// delta with the entry it grows, so a client never infers it from the
/// index; an older host that predates the field reads as `text`.
#[derive(
    schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum TextDeltaKind {
    /// The assistant answer.
    #[default]
    Text,
    /// A reasoning/thinking stream: shown only when the host says so.
    Reasoning,
}

impl TextDeltaKind {
    /// Whether this is the ordinary answer stream (the one an older frame
    /// implies when the field is absent).
    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text)
    }
}

/// One text continuation inside a delta patch.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDelta {
    pub index: i64,
    pub delta: String,
    /// Absent on an older host, and omitted for ordinary text so a plain
    /// frame keeps its old bytes; present as `reasoning` when it is one.
    #[serde(default, skip_serializing_if = "TextDeltaKind::is_text")]
    pub kind: TextDeltaKind,
}

/// Incremental transcript change (TS `SessionEntriesPatch`).
///
/// All indices are absolute host indices; the client translates them into its
/// window, drops anything below it, and trims its front when the window
/// doubles.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SessionEntriesPatch {
    /// Append new entries and/or rewrite existing ones in place.
    Delta {
        append: Vec<SessionEntry>,
        replace: Vec<IndexedEntry>,
        #[serde(rename = "appendText")]
        append_text: Vec<TextDelta>,
    },
    /// Replace the whole transcript (session switch, compaction).
    #[serde(rename = "replace-all")]
    ReplaceAll { entries: Vec<SessionEntry> },
}

/// Wire snapshot of a session (TS `SessionSnapshotData`): the record with
/// entries, the run state, and the window markers.
///
/// `entriesFrom`/`totalEntries` are present only when the host sent a tail
/// window; their absence means *full transcript*, which is what an older
/// client that never asked for a window always received.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshotData {
    pub session: SessionView,
    #[serde(flatten)]
    pub run: RunState,
    /// Absolute host index of `session.entries[0]` for a windowed frame.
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

/// Incremental session state (TS `SessionPatchData`): the record *without*
/// entries, an optional entries patch, the run state, and the runtime view.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPatch {
    pub session: SessionMeta,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "entriesPatch"
    )]
    pub entries_patch: Option<SessionEntriesPatch>,
    #[serde(flatten)]
    pub run: RunState,
    pub runtime: RuntimeViewData,
}
