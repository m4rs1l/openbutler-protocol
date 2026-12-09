//! Session state on the wire: records, snapshots, patches, and paging.
//!
//! Split by authority so each file owns exactly one concern:
//! [`view`] holds the saved record and its list row, [`run`] the live turn
//! state, [`patch`] the incremental changes, [`entry`] the transcript union,
//! [`read`] the three disk-authoritative reads (payloads, page math, inline
//! attachment filter), [`attach`] the handshake that delivers the first
//! snapshot, and [`workspace`] the view that travels on that answer.

pub mod attach;
pub mod entry;
pub mod patch;
pub mod read;
pub mod run;
pub mod search;
pub mod view;
pub mod workspace;

pub use attach::AttachResult;
pub use patch::{
    IndexedEntry, SessionEntriesPatch, SessionPatch, SessionSnapshotData, TextDelta, TextDeltaKind,
};
pub use read::{EntriesRangeRequest, InlineAttachment};
pub use run::{
    PendingQuestion, QueuedMessage, QueuedMessageBrief, RunState, ToolCallRequest, ToolChange,
    ToolData, ToolEffect, ToolNetwork, ToolOutbound, ToolReversible,
};
pub use search::{SessionSearchAnswer, SessionSearchMatch, SessionSearchRequest};
pub use view::{
    SessionEntriesRange, SessionListAnswer, SessionMeta, SessionRecordWindow, SessionSummary,
    SessionView,
};
pub use workspace::{AttachSelection, ExecutionHost, WorkspaceKind, WorkspaceView};
