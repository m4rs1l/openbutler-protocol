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
    pub sandbox_mode: crate::runtime::SandboxMode,
    pub approval_policy: crate::runtime::ApprovalPolicy,
    pub approvals_reviewer: crate::runtime::ApprovalsReviewer,
    pub granular_policy: crate::runtime::GranularPolicy,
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
    pub executor_subscribe_ack: crate::job::ExecutorSubscribeAck,
    pub executor_origin_row: crate::payloads::identity::ExecutorOriginRow,
    pub executor_origins_response: crate::payloads::identity::ExecutorOriginsResponse,
    pub job_output: crate::job::JobOutput,
    pub job_result: crate::job::JobResult,
    pub job_run: crate::job::JobRun,
    pub job_sandbox: crate::job::JobSandbox,
    pub host_open: crate::job::HostOpen,
    pub host_input: crate::job::HostInput,
    pub host_close: crate::job::HostClose,
    pub host_opened: crate::job::HostOpened,
    pub host_data: crate::job::HostData,
    pub host_closed: crate::job::HostClosed,
    pub hosted_server_info: crate::job::HostedServerInfo,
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
    // command rules answers
    pub rule_decision: crate::payloads::integrations::RuleDecision,
    pub rule_record: crate::payloads::integrations::RuleRecord,
    pub rules_list_answer: crate::payloads::integrations::RulesListAnswer,
}

/// Every typed payload, one field per definition the SDK generates
/// from the artifact's `payloadSchema` references.
#[derive(JsonSchema)]
#[allow(dead_code)]
pub struct PayloadTypes {
    // identity family
    pub about_report: crate::payloads::identity::AboutReportPayload,
    pub admin_backup: crate::payloads::identity::AdminBackupPayload,
    pub backup_delete: crate::payloads::identity::BackupDeletePayload,
    pub backup_list: crate::payloads::identity::BackupListPayload,
    pub backup_restore: crate::payloads::identity::BackupRestorePayload,
    pub auth_logout: crate::payloads::identity::AuthLogoutPayload,
    pub config_report: crate::payloads::identity::ConfigReportPayload,
    pub daemon_disable: crate::payloads::identity::DaemonDisablePayload,
    pub daemon_enable: crate::payloads::identity::DaemonEnablePayload,
    pub daemon_update: crate::payloads::identity::DaemonUpdatePayload,
    pub device_list: crate::payloads::identity::DeviceListPayload,
    pub device_revoke: crate::payloads::identity::DeviceRevokePayload,
    pub executor_origins: crate::payloads::identity::ExecutorOriginsPayload,
    pub keys_add: crate::payloads::identity::KeysAddPayload,
    pub keys_list: crate::payloads::identity::KeysListPayload,
    pub keys_remove: crate::payloads::identity::KeysRemovePayload,
    pub sandbox: crate::payloads::identity::SandboxPayload,
    pub sessions_prune: crate::payloads::identity::SessionsPrunePayload,
    pub set_agent_computer: crate::payloads::identity::SetAgentComputerPayload,
    pub set_backup_schedule: crate::payloads::identity::SetBackupSchedulePayload,
    pub set_listen: crate::payloads::identity::SetListenPayload,
    pub set_trusted_paths: crate::payloads::identity::SetTrustedPathsPayload,
    pub set_update: crate::payloads::identity::SetUpdatePayload,
    pub settings_reload: crate::payloads::identity::SettingsReloadPayload,
    pub settings_setup: crate::payloads::identity::SettingsSetupPayload,
    pub settings_models: crate::payloads::identity::SettingsModelsPayload,
    pub status: crate::payloads::identity::StatusPayload,
    pub stop: crate::payloads::identity::StopPayload,
    pub user_add: crate::payloads::identity::UserAddPayload,
    pub user_disable: crate::payloads::identity::UserDisablePayload,
    pub user_enable: crate::payloads::identity::UserEnablePayload,
    pub user_list: crate::payloads::identity::UserListPayload,
    pub user_passwd: crate::payloads::identity::UserPasswdPayload,
    pub user_remove: crate::payloads::identity::UserRemovePayload,
    pub whoami: crate::payloads::identity::WhoamiPayload,
    // session family
    pub attach: crate::payloads::session::AttachPayload,
    pub entries_range: crate::session::EntriesRangeRequest,
    pub session_add_entry: crate::payloads::session::SessionAddEntryPayload,
    pub session_answer: crate::payloads::session::SessionAnswerPayload,
    pub session_approve: crate::payloads::session::SessionApprovePayload,
    pub session_command: crate::payloads::session::SessionCommandPayload,
    pub session_compact: crate::payloads::session::SessionCompactPayload,
    pub session_find_attachment: crate::payloads::session::SessionFindAttachmentPayload,
    pub session_flush: crate::payloads::session::SessionFlushPayload,
    pub session_list: crate::payloads::session::SessionListPayload,
    pub session_load: crate::payloads::session::SessionLoadPayload,
    pub session_new: crate::payloads::session::SessionNewPayload,
    pub session_queue: crate::payloads::session::SessionQueuePayload,
    pub session_search: crate::payloads::session::SessionSearchPayload,
    pub session_select_model: crate::payloads::session::SessionSelectModelPayload,
    pub session_send: crate::payloads::session::SessionSendPayload,
    pub session_set_policy: crate::payloads::integrations::SessionSetPolicyPayload,
    pub session_stop: crate::payloads::session::SessionStopPayload,
    // observability family
    pub audit_query: crate::payloads::observability::AuditQueryPayload,
    pub events_retry: crate::payloads::observability::EventsRetryPayload,
    pub ledger_actions: crate::payloads::observability::LedgerActionsPayload,
    pub ledger_events: crate::payloads::observability::LedgerEventsPayload,
    pub ledger_prune: crate::payloads::observability::LedgerPrunePayload,
    pub logs_query: crate::payloads::observability::LogsQueryPayload,
    pub logs_set_level: crate::payloads::observability::LogsSetLevelPayload,
    pub logs_tail: crate::payloads::observability::LogsTailPayload,
    pub skills_list: crate::payloads::observability::SkillsListPayload,
    pub usage_report: crate::payloads::observability::UsageReportPayload,
    // integrations and leftovers
    pub auto_review_approve: crate::payloads::integrations::AutoReviewApprovePayload,
    pub catalog_list_models: crate::payloads::integrations::CatalogListModelsPayload,
    pub catalog_list_providers: crate::payloads::integrations::CatalogListProvidersPayload,
    pub catalog_list_tool_models: crate::payloads::integrations::CatalogListToolModelsPayload,
    pub mcp_manage: crate::payloads::integrations::McpManagePayload,
    pub oauth_begin: crate::payloads::integrations::OAuthBeginPayload,
    pub oauth_complete: crate::payloads::integrations::OAuthCompletePayload,
    pub sandbox_network: crate::payloads::integrations::SandboxNetworkPayload,
    pub notifications_emit: crate::payloads::integrations::NotificationsEmitPayload,
    pub notifications_list: crate::payloads::integrations::NotificationsListPayload,
    pub notifications_mark_read: crate::payloads::integrations::NotificationsMarkReadPayload,
    pub permissions_manage: crate::payloads::integrations::PermissionsManagePayload,
    pub permissions_set_mode: crate::payloads::integrations::PermissionsSetModePayload,
    pub rules_manage: crate::payloads::integrations::RulesManagePayload,
    pub runtime_save_policy: crate::payloads::integrations::RuntimeSavePolicyPayload,
    pub set_policy: crate::payloads::integrations::SetPolicyPayload,
    pub runtime_save_approval_mode: crate::payloads::integrations::RuntimeSaveApprovalModePayload,
    pub runtime_save_reasoning: crate::payloads::integrations::RuntimeSaveReasoningPayload,
    pub runtime_save_show_reasoning: crate::payloads::integrations::RuntimeSaveShowReasoningPayload,
    pub schedule_manage: crate::payloads::integrations::ScheduleManagePayload,
    pub workspace_acknowledge_root: crate::payloads::integrations::WorkspaceAcknowledgeRootPayload,
}

/// The artifact bytes: `{ wireVersion, actions, definitions }`, keys in
/// sorted order (serde_json's map is a BTreeMap without `preserve_order`),
/// pretty-printed, newline-terminated — byte-identical on every run.
/// Each action entry carries `payloadSchema`, the definition name the
/// SDK generates its request type from.
pub fn schema_json() -> String {
    let core = schemars::schema_for!(WireTypes<'static>);
    let payload_root = schemars::schema_for!(PayloadTypes);
    let core_value = serde_json::to_value(&core).unwrap_or(Value::Null);
    let payload_value = serde_json::to_value(&payload_root).unwrap_or(Value::Null);
    let mut definitions = core_value
        .get("$defs")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let (Some(target), Some(source)) = (
        definitions.as_object_mut(),
        payload_value.get("$defs").and_then(Value::as_object),
    ) {
        for (key, value) in source {
            target.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    let actions: Vec<Value> = ACTIONS
        .iter()
        .map(|action| {
            let mut entry = action.to_json();
            if let Some(name) = crate::payloads::schema_name(action.name) {
                entry["payloadSchema"] = json!(name);
            }
            entry
        })
        .collect();
    let artifact = json!({
        "actions": actions,
        "definitions": definitions,
        "wireVersion": DAEMON_PROTOCOL_VERSION,
    });
    let mut text = serde_json::to_string_pretty(&artifact).unwrap_or_default();
    text.push('\n');
    text
}
