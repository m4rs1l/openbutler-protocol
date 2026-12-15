//! The action catalog: every action the host accepts, in domain order,
//! plus the command sub-tables the `mcp.manage` and `schedule.manage`
//! actions carry.

use super::{Action, Capability, CommandExposure, Exposure};

use Exposure::{Local, Remote};

const MCP_COMMANDS: &[CommandExposure] = &[
    CommandExposure::new("list", Remote, false),
    CommandExposure::new("add", Remote, true),
    CommandExposure::new("remove", Remote, true),
];

const SCHEDULE_COMMANDS: &[CommandExposure] = &[
    CommandExposure::new("capabilities", Remote, false),
    CommandExposure::new("list", Remote, false),
    CommandExposure::new("log", Remote, false),
    CommandExposure::new("run", Remote, true),
    CommandExposure::new("add", Remote, true),
    CommandExposure::new("update", Remote, true),
    CommandExposure::new("remove", Remote, true),
    CommandExposure::new("enable", Remote, true),
    CommandExposure::new("disable", Remote, true),
];

const RULES_COMMANDS: &[CommandExposure] = &[
    CommandExposure::new("list", Remote, false),
    CommandExposure::new("add", Remote, true),
    CommandExposure::new("remove", Remote, true),
];

/// Every action the host accepts, in domain order.
pub const ACTIONS: &[Action] = &[
    // Host state.
    Action::new("status", Remote, false, true, Capability::StatusRead),
    Action::new("whoami", Remote, false, true, Capability::Identity),
    // The informed root warning's ack: any signed-in owner stamps their
    // own workspace record once (owner-scoped in the handler).
    Action::new(
        "workspace.acknowledge-root",
        Remote,
        true,
        false,
        Capability::Identity,
    ),
    Action::new("stop", Remote, true, false, Capability::HostManage),
    // The connection's own session: sign out without touching the account.
    Action::new("auth.logout", Remote, true, false, Capability::Identity),
    // The caller's own device sessions: who signed in, and the door out -
    // the stolen-token recovery a user can run from any of their devices.
    Action::new("device.list", Remote, false, true, Capability::Identity),
    Action::new("device.revoke", Remote, true, false, Capability::Identity),
    // The caller's enrolled origin machines (packaging spec section
    // 6): a read-only listing the daemon computes from durable
    // enrollments plus live flags.
    Action::new(
        "executor.origins",
        Remote,
        false,
        true,
        Capability::Identity,
    ),
    Action::new("about.report", Remote, false, true, Capability::StatusRead),
    Action::new("config.report", Remote, false, true, Capability::StatusRead),
    Action::new(
        "settings.reload",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.setup",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.setup.review",
        Remote,
        false,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.models",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // The agent computer switch: an account-plane admin operation a
    // signed-in remote admin may call, unlike set-listen below which
    // stays on the host machine.
    Action::new(
        "settings.set-agent-computer",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // The snapshot schedule switch: the schedule loop lives in the
    // daemon, so the setting belongs to the host the client dials
    // (Remote, like set-agent-computer), not to this machine.
    Action::new(
        "settings.set-backup-schedule",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.set-listen",
        Local,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.set-trusted-paths",
        Local,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "settings.set-update",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // The host seed policy axes: any subset, replacing the
    // axes half of permissions.manage (which stays until the
    // daemon's removal pass).
    Action::new(
        "settings.set-policy",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // Accounts, keys and permissions.
    Action::new("admin.backup", Remote, true, false, Capability::HostManage),
    Action::new(
        "admin.backup-list",
        Remote,
        false,
        false,
        Capability::HostManage,
    ),
    Action::new(
        "admin.backup-delete",
        Local,
        true,
        false,
        Capability::HostManage,
    ),
    Action::new(
        "admin.backup-restore",
        Local,
        true,
        false,
        Capability::HostManage,
    ),
    // User accounts: who may sign in, and with which role (account
    // management itself needs `users.manage`).
    Action::new("user.list", Remote, false, false, Capability::UsersManage),
    Action::new("user.add", Remote, true, false, Capability::UsersManage),
    Action::new("user.passwd", Remote, true, false, Capability::Identity),
    Action::new("user.remove", Remote, true, false, Capability::UsersManage),
    Action::new("user.disable", Remote, true, false, Capability::UsersManage),
    Action::new("user.enable", Remote, true, false, Capability::UsersManage),
    Action::new("keys.list", Remote, false, true, Capability::KeysManage),
    Action::new("keys.add", Remote, true, false, Capability::KeysManage),
    Action::new("keys.remove", Remote, true, false, Capability::KeysManage),
    Action::new(
        "permissions.set-mode",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "permissions.manage",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // The model catalog.
    Action::new(
        "catalog.listProviders",
        Remote,
        false,
        true,
        Capability::CatalogRead,
    ),
    Action::new(
        "catalog.listModels",
        Remote,
        false,
        true,
        Capability::CatalogRead,
    ),
    Action::new(
        "catalog.listToolModels",
        Remote,
        false,
        true,
        Capability::CatalogRead,
    ),
    // Chats.
    Action::streaming("attach", Remote, false, false, Capability::SessionsRead),
    Action::new(
        "session.list",
        Remote,
        false,
        true,
        Capability::SessionsRead,
    ),
    Action::new(
        "session.search",
        Remote,
        false,
        true,
        Capability::SessionsRead,
    ),
    Action::new(
        "session.load",
        Remote,
        false,
        false,
        Capability::SessionsRead,
    ),
    Action::new(
        "session.entries-range",
        Remote,
        false,
        true,
        Capability::SessionsRead,
    ),
    Action::new(
        "session.find-attachment",
        Remote,
        false,
        true,
        Capability::SessionsRead,
    ),
    Action::new(
        "session.new",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.select-model",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.flush",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.add-entry",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.send",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.approve",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.stop",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.compact",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.queue",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.answer",
        Remote,
        true,
        true,
        Capability::SessionsWrite,
    ),
    Action::new(
        "session.command",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    // Per-session runtime choices.
    Action::new(
        "runtime.save-reasoning",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new(
        "runtime.save-show-reasoning",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new(
        "runtime.save-approval-mode",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    // The account seed axes replacing the approval-mode save.
    Action::new(
        "runtime.save-policy",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    // Stamp axes onto one session (named, or the attached one).
    Action::new(
        "session.set-policy",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    // Review and the ledgers.
    Action::new(
        "auto_review.approve",
        Remote,
        true,
        false,
        Capability::SessionsWrite,
    ),
    Action::new("ledger.events", Remote, false, false, Capability::LogsRead),
    Action::new("ledger.actions", Remote, false, false, Capability::LogsRead),
    Action::new("ledger.prune", Remote, true, false, Capability::HostManage),
    Action::new("events.retry", Remote, true, false, Capability::HostManage),
    Action::new("usage.report", Remote, false, true, Capability::StatusRead),
    // Skills, MCP servers and the tool surface.
    Action::new("skills.list", Remote, false, false, Capability::CatalogRead),
    Action::new("mcp.manage", Remote, true, false, Capability::McpManage)
        .with_commands(MCP_COMMANDS),
    // OAuth for HTTP MCP servers the account authorized: begin
    // returns the authorization URL, complete finishes the exchange
    // from the pasted callback. Same capability, same owner rules as
    // mcp.manage (the daemon enforces them in the handler).
    Action::new("oauth.begin", Remote, true, false, Capability::McpManage),
    Action::new("oauth.complete", Remote, true, false, Capability::McpManage),
    // Per-account sandbox network: mode (off / restricted / open)
    // and the egress allowlist. Every account manages its own;
    // the daemon enforces the own-account rule in the handler. The
    // identity key is the gate: every signed-in account and the
    // machine identity hold it, nobody else does.
    Action::new("sandbox.network", Remote, true, false, Capability::Identity),
    // Per-account command-prefix rules for the approval gate:
    // own account by default, the machine identity names another.
    // The identity key is the gate, like sandbox.network.
    Action::new("rules.manage", Remote, true, false, Capability::Identity)
        .with_commands(RULES_COMMANDS),
    // Schedules and team.
    Action::new(
        "schedule.manage",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    )
    .with_commands(SCHEDULE_COMMANDS),
    // The host's own files and process.
    Action::new("logs.tail", Local, false, false, Capability::LogsRead),
    // The log system's query surface: the daemon serves its own log over
    // any authenticated connection (an admin reads logs from anywhere),
    // and the runtime level is a state change the daemon owns.
    Action::new("logs.query", Remote, false, true, Capability::LogsRead),
    Action::new(
        "logs.set-level",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    // The audit chain's read surface: append-only evidence, served
    // record by record over an authenticated connection.
    Action::new("audit.query", Remote, false, true, Capability::LogsRead),
    Action::new(
        "notifications.emit",
        Remote,
        true,
        false,
        Capability::Notifications,
    ),
    Action::new(
        "notifications.list",
        Remote,
        false,
        true,
        Capability::Notifications,
    ),
    Action::new(
        "notifications.mark-read",
        Remote,
        true,
        false,
        Capability::Notifications,
    ),
    Action::new("sessions.prune", Local, true, false, Capability::HostManage),
    // Login entry: the one machine change that outlives the process. The
    // host writes it so the guard that refuses a foreign value, the unit
    // text and the Run command line all live beside the host.
    Action::new("daemon.enable", Local, true, false, Capability::HostManage),
    Action::new("daemon.disable", Local, true, false, Capability::HostManage),
    // The account's agent container: create/start/stop/inspect/logs go
    // through the control plane, the only process that holds the docker
    // socket (spec phase 4). Payloads are validated before any call.
    Action::new("sandbox", Local, true, false, Capability::HostManage),
    // One command, host-side: the synchronized check, the download it
    // stages, and the swap the running host applies to itself (the
    // operator never reaches for a shell on the host).
    Action::new("daemon.update", Remote, true, false, Capability::HostManage),
];
