//! Deterministic JSON Schema export of the wire contract.
//!
//! One checked-in artifact (`schema/openbutler.schema.json`) carries the
//! wire version, the action catalog exactly as `GET /api/actions` serves
//! it, and the JSON Schema definitions of every type a client meets. The
//! freshness test in `tests/schema.rs` fails on drift, so the artifact a
//! language SDK generates from can never go stale silently.

use schemars::JsonSchema;
use serde_json::{Value, json};

use crate::action::ACTIONS;
use crate::constants::DAEMON_PROTOCOL_VERSION;

/// The wire types a client meets, named for the generated definitions.
/// Every field pulls its type — and everything those types reference —
/// into the exported `$defs`.
#[derive(JsonSchema)]
#[allow(dead_code)]
pub struct WireTypes<'wire> {
    // envelope
    pub request: crate::envelope::DaemonRequest,
    pub response: crate::envelope::DaemonResponse,
    pub event: crate::envelope::DaemonEvent,
    pub notification: crate::envelope::DaemonNotification,
    // admission and auth
    pub first_frame: crate::auth::FirstFrame<'wire>,
    pub auth_success: crate::auth::AuthSuccess,
    pub login_success: crate::auth::LoginSuccess,
    pub pair_success: crate::auth::PairSuccess,
    pub admission_frame: crate::auth::AdmissionFrame,
    // session
    pub session_entry: crate::entry::SessionEntry,
    pub session_entry_meta: crate::entry::SessionEntryMeta,
    pub session_project: crate::entry::SessionProject,
    pub attach_result: crate::session::AttachResult,
    pub entries_range_request: crate::session::EntriesRangeRequest,
    pub inline_attachment: crate::session::InlineAttachment,
    pub session_entries_patch: crate::session::SessionEntriesPatch,
    pub session_entries_range: crate::session::SessionEntriesRange,
    pub session_list_answer: crate::session::SessionListAnswer,
    pub session_patch: crate::session::SessionPatch,
    pub session_record_window: crate::session::SessionRecordWindow,
    pub session_search_answer: crate::session::SessionSearchAnswer,
    pub session_search_match: crate::session::SessionSearchMatch,
    pub session_search_request: crate::session::SessionSearchRequest,
    pub session_snapshot_data: crate::session::SessionSnapshotData,
    pub session_summary: crate::session::SessionSummary,
    pub session_view: crate::session::SessionView,
    // runtime
    pub approval_mode: crate::runtime::ApprovalMode,
    pub daemon_status: crate::runtime::DaemonStatus,
    pub local_client_kind: crate::runtime::LocalClientKind,
    pub runtime_view_data: crate::runtime::RuntimeViewData,
    // event log, audit, ledger
    pub log_level: crate::eventlog::LogLevel,
    pub log_record: crate::eventlog::LogRecord,
    pub log_event: crate::eventlog::LogEvent,
    pub audit_record: crate::audit::AuditRecord,
    pub ledger_event: crate::ledger::LedgerEvent,
    pub ledger_action: crate::ledger::LedgerAction,
    // jobs and sidecar
    pub classify_request: crate::job::ClassifyRequest,
    pub scope_answer: crate::job::ScopeAnswer,
    pub classify_answer: crate::job::ClassifyAnswer,
    pub job_offer: crate::job::JobOffer,
    pub job_output: crate::job::JobOutput,
    pub job_result: crate::job::JobResult,
    pub job_resume: crate::job::JobResume,
    pub sidecar_provider: crate::sidecar::SidecarProvider,
    pub sidecar_tool: crate::sidecar::SidecarTool,
    pub sidecar_call_kind: crate::sidecar::SidecarCallKind,
    pub sidecar_call: crate::sidecar::SidecarCall,
    pub sidecar_command: crate::sidecar::SidecarCommand,
    pub sidecar_ready: crate::sidecar::SidecarReady,
    pub sidecar_error_kind: crate::sidecar::SidecarErrorKind,
    pub sidecar_event: crate::sidecar::SidecarEvent,
    // notifications, screen, backend
    pub notification_view: crate::notifications::NotificationView,
    pub tone: crate::screen::Tone,
    pub screen_line: crate::screen::ScreenLine,
    pub backend_target: crate::backend::BackendTarget,
    pub account_file: crate::backend::AccountFile,
}

/// The artifact bytes: `{ wireVersion, actions, definitions }`, keys in
/// sorted order (serde_json's map is a BTreeMap without `preserve_order`),
/// pretty-printed, newline-terminated — byte-identical on every run.
pub fn schema_json() -> String {
    let root = schemars::schema_for!(WireTypes<'static>);
    let root_value = serde_json::to_value(&root).unwrap_or(Value::Null);
    let definitions = root_value
        .get("$defs")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let actions: Vec<Value> = ACTIONS.iter().map(|action| action.to_json()).collect();
    let artifact = json!({
        "actions": actions,
        "definitions": definitions,
        "wireVersion": DAEMON_PROTOCOL_VERSION,
    });
    let mut text = serde_json::to_string_pretty(&artifact).unwrap_or_default();
    text.push('\n');
    text
}
