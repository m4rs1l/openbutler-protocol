//! The action catalog: every name a client may place in `DaemonRequest.action`.
//!
//! The envelope carries the action as a string, so without this table the
//! contract would declare no surface of its own: a client would have to read
//! the host's source to learn what it can call, and the host would keep its
//! own list somewhere else. Here the surface is named once, in the crate both
//! sides depend on, and these questions are answered per entry:
//!
//! - [`Action::exposure`] — may a signed-in remote connection call it, or does
//!   it require the host machine's own identity (the pipe or socket)?
//! - [`Action::mutates`] — does it change stored state or the machine?
//! - [`Action::view_only`] — may a read-only attachment (a subagent view) call
//!   it?
//! - [`Action::capability`] — which capability key the action requires; roles
//!   are named bundles of these keys and the dispatch gate checks the key,
//!   never a role name.
//! - [`Action::streams`] — does its answer open a live stream of frames, so a
//!   transport that carries one request and one answer cannot serve it?
//! - [`Action::commands`] — when present, which exposure and mutation rules
//!   apply to each subcommand of this action?
//!
//! A name in this table is a promise: the host handles it. The host pins the
//! other direction with a test of its own — every routed name is catalogued
//! and every catalogued name is routed — so a name cannot be advertised
//! without an implementation, and an implementation cannot exist off the
//! books. Frame steps that precede the request (`login`, `auth`, `pair`) are
//! not actions: they are admission, decided before any action is read.

use serde_json::{Value, json};

/// Who may call an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exposure {
    /// The host machine's own identity: the local pipe or Unix socket, where
    /// the operating system already proved who is asking. A remote
    /// connection never holds this, whatever its account.
    Local,
    /// Any connection that authenticated — a signed-in remote session as much
    /// as the local client the owner started.
    Remote,
}

impl Exposure {
    /// The wire spelling, used by the API reference and by clients that
    /// render the catalog.
    pub fn as_str(self) -> &'static str {
        match self {
            Exposure::Local => "local",
            Exposure::Remote => "remote",
        }
    }
}

/// The authority for one subcommand of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandExposure {
    /// The subcommand name as it travels in the action's payload.
    pub name: &'static str,
    /// Who may call this subcommand.
    pub exposure: Exposure,
    /// Whether this subcommand changes stored state or the machine.
    pub mutates: bool,
}

impl CommandExposure {
    /// Builds a const subcommand entry.
    pub const fn new(name: &'static str, exposure: Exposure, mutates: bool) -> Self {
        Self {
            name,
            exposure,
            mutates,
        }
    }
}

/// The capability key an action requires.
///
/// This is the unit roles are made of: a role is a named bundle of capability
/// keys, and every permission check asks for a key — never for a role name —
/// so roles stay pure data (a new role or a wider bundle is a row insert, not
/// a code change). The dispatch gate denies by default: an action whose key
/// the caller's role does not hold is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    /// Own the chat sessions: create, send, steer, prune them.
    SessionsWrite,
    /// Read the chat sessions.
    SessionsRead,
    /// See every chat session regardless of ownership: the scope selector
    /// the session-ownership filter reads (no action declares it - it is
    /// a question about a connection, not an operation).
    SessionsAny,
    /// The host's configuration, tool permissions and integrations.
    SettingsManage,
    /// The host process and its maintenance surface.
    HostManage,
    /// The user accounts.
    UsersManage,
    /// The provider credential store.
    KeysManage,
    /// The operational log, the ledgers and the audit chain.
    LogsRead,
    /// The provider/model catalog and the skills list.
    CatalogRead,
    /// The status and report surfaces every client reads.
    StatusRead,
    /// The notification inbox.
    Notifications,
    /// Actions on the caller's own account (wire name: `self`).
    Identity,
}

impl Capability {
    /// The wire and database spelling of the key.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionsWrite => "sessions.write",
            Self::SessionsRead => "sessions.read",
            Self::SessionsAny => "sessions.any",
            Self::SettingsManage => "settings.manage",
            Self::HostManage => "host.manage",
            Self::UsersManage => "users.manage",
            Self::KeysManage => "keys.manage",
            Self::LogsRead => "logs.read",
            Self::CatalogRead => "catalog.read",
            Self::StatusRead => "status.read",
            Self::Notifications => "notifications",
            Self::Identity => "self",
        }
    }

    /// Every declared key, in declaration order: the set role data is seeded
    /// from and the parity list a newly added key must pass.
    pub const ALL: &'static [Capability] = &[
        Self::SessionsWrite,
        Self::SessionsRead,
        Self::SessionsAny,
        Self::SettingsManage,
        Self::HostManage,
        Self::UsersManage,
        Self::KeysManage,
        Self::LogsRead,
        Self::CatalogRead,
        Self::StatusRead,
        Self::Notifications,
        Self::Identity,
    ];

    /// The keys the machine identity holds on the host pipe: the local
    /// admin surface - host and account maintenance, configuration, the
    /// credential store, the read surfaces and the connection's own
    /// identity. The session and notification keys are deliberately
    /// absent: agent work belongs to a signed-in account.
    pub const MACHINE_ADMIN: &'static [Capability] = &[
        Self::HostManage,
        Self::UsersManage,
        Self::SettingsManage,
        Self::KeysManage,
        Self::StatusRead,
        Self::LogsRead,
        Self::CatalogRead,
        Self::Identity,
    ];
}

/// One callable action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    /// The name exactly as it travels in `DaemonRequest.action`.
    pub name: &'static str,
    /// Who may call it.
    pub exposure: Exposure,
    /// Whether it changes stored state or the machine.
    pub mutates: bool,
    /// Whether a read-only attachment may call it.
    pub view_only: bool,
    /// The capability key the action requires; roles are bundles of these.
    pub capability: Capability,
    /// Whether its answer opens a live stream of frames. A transport that
    /// carries one request and one answer (the browser bridge) cannot serve
    /// such an action and says so instead of answering half of it.
    pub streams: bool,
    /// Per-subcommand authority, present only when it differs from the
    /// action-level summary.
    pub commands: Option<&'static [CommandExposure]>,
}

impl Action {
    /// Builds a catalog entry. Const so the table below stays a plain list.
    /// The capability is a required parameter on purpose: a new action cannot
    /// compile without declaring which key it needs.
    pub const fn new(
        name: &'static str,
        exposure: Exposure,
        mutates: bool,
        view_only: bool,
        capability: Capability,
    ) -> Self {
        Self {
            name,
            exposure,
            mutates,
            view_only,
            capability,
            streams: false,
            commands: None,
        }
    }

    /// Builds an entry whose answer opens a live stream of frames.
    pub const fn streaming(
        name: &'static str,
        exposure: Exposure,
        mutates: bool,
        view_only: bool,
        capability: Capability,
    ) -> Self {
        Self {
            name,
            exposure,
            mutates,
            view_only,
            capability,
            streams: true,
            commands: None,
        }
    }

    /// Adds per-subcommand authority to an entry.
    pub const fn with_commands(mut self, commands: &'static [CommandExposure]) -> Self {
        self.commands = Some(commands);
        self
    }

    /// The entry as a JSON object, for the generated API reference and for
    /// clients that show the surface without linking this crate.
    pub fn to_json(&self) -> Value {
        let mut value = json!({
            "name": self.name,
            "exposure": self.exposure.as_str(),
            "mutates": self.mutates,
            "viewOnly": self.view_only,
            "capability": self.capability.as_str(),
            "streams": self.streams,
        });
        if let Some(commands) = self.commands {
            value["commands"] = Value::Object(
                commands
                    .iter()
                    .map(|command| {
                        (
                            command.name.to_owned(),
                            json!({
                                "exposure": command.exposure.as_str(),
                                "mutates": command.mutates,
                            }),
                        )
                    })
                    .collect(),
            );
        }
        value
    }
}

use Exposure::{Local, Remote};

const MCP_COMMANDS: &[CommandExposure] = &[
    CommandExposure::new("list", Remote, false),
    CommandExposure::new("add", Local, true),
    CommandExposure::new("remove", Local, true),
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
    // Accounts, keys and permissions.
    Action::new("admin.backup", Remote, true, false, Capability::HostManage),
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
    Action::new(
        "mcp.manage",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    )
    .with_commands(MCP_COMMANDS),
    // Schedules and team.
    Action::new(
        "schedule.manage",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    )
    .with_commands(SCHEDULE_COMMANDS),
    // Telegram (deferred; the host answers with a refusal while the channel
    // is out of scope).
    Action::new(
        "telegram.status",
        Remote,
        false,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "telegram.pair",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
    Action::new(
        "telegram.test",
        Remote,
        true,
        false,
        Capability::SettingsManage,
    ),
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

/// The catalog entry for `name`, or `None` when the name is not an action.
pub fn find(name: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.name == name)
}

/// Whether `name` is a catalogued action.
pub fn is_known(name: &str) -> bool {
    find(name).is_some()
}
