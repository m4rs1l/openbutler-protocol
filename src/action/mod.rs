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
//! books. Frame steps that precede the request (`hello`, `login`, `auth`,
//! `pair`) are not actions: they are admission, decided before any action is
//! read.

mod catalog;

pub use catalog::ACTIONS;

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
    /// The caller's own per-account MCP servers (definitions whose
    /// stdio servers execute inside the account's sandbox): managing
    /// them is a granted permission, never a member default.
    McpManage,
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
            Self::McpManage => "mcp.manage",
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
        Self::McpManage,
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
        Self::McpManage,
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

/// The catalog entry for `name`, or `None` when the name is not an action.
pub fn find(name: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.name == name)
}

/// Whether `name` is a catalogued action.
pub fn is_known(name: &str) -> bool {
    find(name).is_some()
}
