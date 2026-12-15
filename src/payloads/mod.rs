//! Typed request payloads: one struct per action, shaped like the wire
//! field-for-field and parsed through the shared validators in
//! [`crate::payload`], so a refusal sentence cannot drift from the
//! daemon's historical behavior. A future SDK encodes these same
//! shapes; enforcement runs here, inside the daemon process.

use serde_json::{Map, Value};

use crate::error::ValidationError;

/// One action's request payload.
pub trait Payload: Sized {
    /// Parses the envelope's payload object. Unknown keys are ignored —
    /// the envelope carries connection-level keys (`clientName`,
    /// `clientVersion`) beside every action's own fields.
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError>;
}

pub mod identity;
pub mod integrations;
pub mod observability;
pub mod session;
pub use identity::{DeviceListPayload, DeviceRevokePayload, ExecutorOriginsPayload};

/// The schema definition name for an action's payload, once its family
/// adopts typed parsing; `None` marks an action still on free-form
/// payloads. The bijection test ends the rollout by requiring `Some`
/// for every catalog entry.
pub fn schema_name(action: &str) -> Option<&'static str> {
    match action {
        "about.report" => Some("AboutReportPayload"),
        "admin.backup" => Some("AdminBackupPayload"),
        "admin.backup-delete" => Some("BackupDeletePayload"),
        "admin.backup-list" => Some("BackupListPayload"),
        "admin.backup-restore" => Some("BackupRestorePayload"),
        "attach" => Some("AttachPayload"),
        "audit.query" => Some("AuditQueryPayload"),
        "auto_review.approve" => Some("AutoReviewApprovePayload"),
        "auth.logout" => Some("AuthLogoutPayload"),
        "catalog.listModels" => Some("CatalogListModelsPayload"),
        "catalog.listProviders" => Some("CatalogListProvidersPayload"),
        "catalog.listToolModels" => Some("CatalogListToolModelsPayload"),
        "config.report" => Some("ConfigReportPayload"),
        "daemon.disable" => Some("DaemonDisablePayload"),
        "daemon.enable" => Some("DaemonEnablePayload"),
        "daemon.update" => Some("DaemonUpdatePayload"),
        "device.list" => Some("DeviceListPayload"),
        "device.revoke" => Some("DeviceRevokePayload"),
        "events.retry" => Some("EventsRetryPayload"),
        "executor.origins" => Some("ExecutorOriginsPayload"),
        "keys.add" => Some("KeysAddPayload"),
        "keys.list" => Some("KeysListPayload"),
        "keys.remove" => Some("KeysRemovePayload"),
        "ledger.actions" => Some("LedgerActionsPayload"),
        "ledger.events" => Some("LedgerEventsPayload"),
        "ledger.prune" => Some("LedgerPrunePayload"),
        "logs.query" => Some("LogsQueryPayload"),
        "logs.set-level" => Some("LogsSetLevelPayload"),
        "logs.tail" => Some("LogsTailPayload"),
        "mcp.manage" => Some("McpManagePayload"),
        "oauth.begin" => Some("OAuthBeginPayload"),
        "oauth.complete" => Some("OAuthCompletePayload"),
        "notifications.emit" => Some("NotificationsEmitPayload"),
        "notifications.list" => Some("NotificationsListPayload"),
        "notifications.mark-read" => Some("NotificationsMarkReadPayload"),
        "permissions.manage" => Some("PermissionsManagePayload"),
        "permissions.set-mode" => Some("PermissionsSetModePayload"),
        "rules.manage" => Some("RulesManagePayload"),
        "runtime.save-policy" => Some("RuntimeSavePolicyPayload"),
        "runtime.save-approval-mode" => Some("RuntimeSaveApprovalModePayload"),
        "runtime.save-reasoning" => Some("RuntimeSaveReasoningPayload"),
        "runtime.save-show-reasoning" => Some("RuntimeSaveShowReasoningPayload"),
        "sandbox" => Some("SandboxPayload"),
        "sandbox.network" => Some("SandboxNetworkPayload"),
        "schedule.manage" => Some("ScheduleManagePayload"),
        "session.add-entry" => Some("SessionAddEntryPayload"),
        "session.answer" => Some("SessionAnswerPayload"),
        "session.approve" => Some("SessionApprovePayload"),
        "session.command" => Some("SessionCommandPayload"),
        "session.compact" => Some("SessionCompactPayload"),
        "session.entries-range" => Some("EntriesRangeRequest"),
        "session.find-attachment" => Some("SessionFindAttachmentPayload"),
        "session.flush" => Some("SessionFlushPayload"),
        "session.list" => Some("SessionListPayload"),
        "session.load" => Some("SessionLoadPayload"),
        "session.new" => Some("SessionNewPayload"),
        "session.queue" => Some("SessionQueuePayload"),
        "session.search" => Some("SessionSearchPayload"),
        "session.set-policy" => Some("SessionSetPolicyPayload"),
        "session.select-model" => Some("SessionSelectModelPayload"),
        "session.send" => Some("SessionSendPayload"),
        "session.stop" => Some("SessionStopPayload"),
        "sessions.prune" => Some("SessionsPrunePayload"),
        "settings.reload" => Some("SettingsReloadPayload"),
        "settings.set-agent-computer" => Some("SetAgentComputerPayload"),
        "settings.set-backup-schedule" => Some("SetBackupSchedulePayload"),
        "settings.set-listen" => Some("SetListenPayload"),
        "settings.set-policy" => Some("SetPolicyPayload"),
        "settings.set-trusted-paths" => Some("SetTrustedPathsPayload"),
        "settings.set-update" => Some("SetUpdatePayload"),
        "settings.setup" => Some("SettingsSetupPayload"),
        "settings.setup.review" => Some("SettingsSetupPayload"),
        "settings.models" => Some("SettingsModelsPayload"),
        "skills.list" => Some("SkillsListPayload"),
        "status" => Some("StatusPayload"),
        "stop" => Some("StopPayload"),
        "user.add" => Some("UserAddPayload"),
        "user.disable" => Some("UserDisablePayload"),
        "user.enable" => Some("UserEnablePayload"),
        "user.list" => Some("UserListPayload"),
        "user.passwd" => Some("UserPasswdPayload"),
        "user.remove" => Some("UserRemovePayload"),
        "usage.report" => Some("UsageReportPayload"),
        "whoami" => Some("WhoamiPayload"),
        "workspace.acknowledge-root" => Some("WorkspaceAcknowledgeRootPayload"),
        _ => None,
    }
}
