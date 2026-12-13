//! The identity family's request payloads: device sessions first, with
//! user/keys/auth actions joining as their dispatch arms adopt typed
//! parsing.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::constants::{MAX_PASSWORD_LENGTH, MAX_USERNAME_LENGTH};
use crate::envelope::js_length;
use crate::error::ValidationError;
use crate::payload::{parse_duration, require_string};

use super::Payload;

/// `device.list` carries no payload fields; the connection's account is
/// the only input. Braced (not unit) so the JSON Schema reads as an
/// empty object, which is what travels on the wire.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct DeviceListPayload {}

impl Payload for DeviceListPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// `executor.origins` carries no payload fields; the connection's
/// account scopes the listing. Braced like `DeviceListPayload` so
/// the schema reads as an empty object.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct ExecutorOriginsPayload {}

impl Payload for ExecutorOriginsPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// One enrolled origin machine in an `executor.origins` answer: the
/// daemon computes the row (including liveness from its registry);
/// clients render it as-is. `label`/`platform` are absent until the
/// origin's first subscribe recorded them.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorOriginRow {
    pub origin_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// Whether an executor for this origin is subscribed right now.
    pub live: bool,
}

/// The `executor.origins` answer payload.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorOriginsResponse {
    pub origins: Vec<ExecutorOriginRow>,
}

/// `device.revoke`: the device session to revoke.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct DeviceRevokePayload {
    pub session_id: String,
}

impl Payload for DeviceRevokePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            session_id: require_string(payload.get("sessionId"), "sessionId", 64)?,
        })
    }
}

/// The wire caps of the identity family, owned here (the daemon reads
/// them from this module after adoption).
pub const MAX_PROVIDER_BYTES: usize = 128;
pub const MAX_KEYS_PER_CALL: usize = 32;
pub const MAX_KEY_BYTES: usize = 8 * 1024;

/// An action that carries no payload fields: the struct exists for the
/// schema and the bijection pin; its parse accepts anything.
macro_rules! empty_payload {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
            #[schemars(rename_all = "camelCase")]
            pub struct $name {}

            impl Payload for $name {
                fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
                    Ok(Self {})
                }
            }
        )+
    };
}

empty_payload!(
    /// `whoami` — the connection's own identity.
    WhoamiPayload,
    /// `about.report` — build and version facts.
    AboutReportPayload,
    /// `keys.list` — the stored key surface.
    KeysListPayload,
    /// `user.list` — the account surface.
    UserListPayload,
    /// `auth.logout` — revoke this connection's session.
    AuthLogoutPayload,
    /// `admin.backup` — snapshot the host's data.
    AdminBackupPayload,
    /// `admin.backup-list` — the snapshot roster, newest first.
    BackupListPayload,
    /// `daemon.enable` — write the login entry on the host.
    DaemonEnablePayload,
    /// `daemon.update` — the staged swap on this host.
    DaemonUpdatePayload,
    /// `daemon.disable` — refused with the control-plane sentence.
    DaemonDisablePayload,
    /// `settings.reload` — re-read the stored settings.
    SettingsReloadPayload,
);

/// `config.report` — the effective configuration surface. The
/// optional `limit`/`filter` bound the provider rows the daemon
/// composes (the `providers list` surface); absent means the
/// full report, as before.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct ConfigReportPayload {
    pub limit: Option<u64>,
    pub filter: Option<String>,
}

impl Payload for ConfigReportPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_u64().filter(|limit| (1..=1000).contains(limit)) {
                Some(limit) => Some(limit),
                None => {
                    return Err(ValidationError::PayloadLimitWhole { min: 1, max: 1000 });
                }
            },
        };
        let filter = match payload.get("filter") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_string(Some(value), "filter", 256)?),
        };
        Ok(Self { limit, filter })
    }
}

/// `status` — the host answers from its own state; the optional
/// `actions` list is the client stating the actions it knows, refused
/// when it is present, non-null, and not an array of strings.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct StatusPayload {
    pub actions: Option<Vec<String>>,
}

impl Payload for StatusPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let actions = match payload.get("actions") {
            None | Some(Value::Null) => None,
            Some(Value::Array(names)) => {
                if !names.iter().all(Value::is_string) {
                    return Err(ValidationError::PayloadActionsShape);
                }
                Some(
                    names
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                )
            }
            Some(_) => return Err(ValidationError::PayloadActionsShape),
        };
        Ok(Self { actions })
    }
}

/// `stop` — `restart` validates when present; an absent flag is an
/// ordinary stop.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct StopPayload {
    pub restart: bool,
}

impl Payload for StopPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let restart = match payload.get("restart") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(ValidationError::PayloadRestartBool),
        };
        Ok(Self { restart })
    }
}

/// `user.add` — username, password, role, in that order.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UserAddPayload {
    pub username: String,
    pub password: String,
    pub role: String,
}

impl Payload for UserAddPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            username: require_string(payload.get("username"), "username", MAX_USERNAME_LENGTH * 4)?,
            password: require_string(payload.get("password"), "password", MAX_PASSWORD_LENGTH * 4)?,
            role: require_string(payload.get("role"), "role", 64)?,
        })
    }
}

/// `user.remove` — the account to remove.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UserRemovePayload {
    pub username: String,
}

impl Payload for UserRemovePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            username: require_string(payload.get("username"), "username", MAX_USERNAME_LENGTH * 4)?,
        })
    }
}

/// `user.disable` — the account to sign off.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UserDisablePayload {
    pub username: String,
}

impl Payload for UserDisablePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            username: require_string(payload.get("username"), "username", MAX_USERNAME_LENGTH * 4)?,
        })
    }
}

/// `user.enable` — the account to let sign in again.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UserEnablePayload {
    pub username: String,
}

impl Payload for UserEnablePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            username: require_string(payload.get("username"), "username", MAX_USERNAME_LENGTH * 4)?,
        })
    }
}

/// `user.passwd` — the caller's own current and next password.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UserPasswdPayload {
    pub current: String,
    pub next: String,
}

impl Payload for UserPasswdPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            current: require_string(payload.get("current"), "current", MAX_PASSWORD_LENGTH * 4)?,
            next: require_string(payload.get("next"), "next", MAX_PASSWORD_LENGTH * 4)?,
        })
    }
}

/// `keys.add` — the provider first, then the credential array with its
/// count and per-key caps (the old `payload_keys`, moved verbatim).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct KeysAddPayload {
    pub provider: String,
    pub keys: Vec<String>,
}

impl Payload for KeysAddPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let provider = require_string(payload.get("provider"), "provider", MAX_PROVIDER_BYTES)?;
        let Some(value) = payload.get("keys") else {
            return Err(ValidationError::PayloadKeysShape);
        };
        let Some(items) = value.as_array() else {
            return Err(ValidationError::PayloadKeysShape);
        };
        if items.len() > MAX_KEYS_PER_CALL {
            return Err(ValidationError::PayloadKeysCount {
                max: MAX_KEYS_PER_CALL,
            });
        }
        let mut keys = Vec::with_capacity(items.len());
        for item in items {
            let Some(text) = item.as_str() else {
                return Err(ValidationError::PayloadKeysShape);
            };
            if js_length(text) > MAX_KEY_BYTES {
                return Err(ValidationError::PayloadKeyTooLong);
            }
            keys.push(text.to_owned());
        }
        Ok(Self { provider, keys })
    }
}

/// `keys.remove` — the provider whose keys are dropped.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct KeysRemovePayload {
    pub provider: String,
}

impl Payload for KeysRemovePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            provider: require_string(payload.get("provider"), "provider", MAX_PROVIDER_BYTES)?,
        })
    }
}

/// `sessions.prune` — the retention window and the write flag. The
/// duration grammar itself lives in [`crate::payload::parse_duration`];
/// the caller re-parses it for the milliseconds it needs.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SessionsPrunePayload {
    pub older_than: String,
    /// Derived from `older_than` by the shared grammar; not a wire field.
    #[schemars(skip)]
    pub milliseconds: i64,
    pub apply: bool,
}

impl Payload for SessionsPrunePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let older_than = payload
            .get("olderThan")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let Some(milliseconds) = parse_duration(&older_than) else {
            return Err(ValidationError::PayloadDurationInvalid { got: older_than });
        };
        let apply = match payload.get("apply") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(ValidationError::PayloadApplyBool),
        };
        Ok(Self {
            older_than,
            milliseconds,
            apply,
        })
    }
}

/// `settings.set-listen` — the host:port target or null to clear. The
/// grammar check (`parse_listen_target`) stays in the daemon: it only
/// ever runs for strings, so the two validations are disjoint.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SetListenPayload {
    pub listen: Option<String>,
}

impl Payload for SetListenPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let listen = match payload.get("listen") {
            None => return Err(ValidationError::PayloadListenShape),
            Some(Value::Null) => None,
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => return Err(ValidationError::PayloadListenShape),
        };
        Ok(Self { listen })
    }
}

/// `settings.set-agent-computer` — what happens to the agent computer
/// (the per-account docker containers) on this host.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentComputerOp {
    Enable,
    Disable,
    Remove,
}

/// `settings.set-agent-computer` — enable provisions every account's
/// container, disable stops them all, remove deletes the containers
/// with all sandbox data. The closed op set is the whole grammar;
/// docker presence is validated daemon-side at enable time.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SetAgentComputerPayload {
    pub op: AgentComputerOp,
}

impl Payload for SetAgentComputerPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let op = match payload.get("op") {
            Some(Value::String(text)) => match text.as_str() {
                "enable" => AgentComputerOp::Enable,
                "disable" => AgentComputerOp::Disable,
                "remove" => AgentComputerOp::Remove,
                _ => return Err(ValidationError::PayloadAgentComputerOp),
            },
            _ => return Err(ValidationError::PayloadAgentComputerOp),
        };
        Ok(Self { op })
    }
}

/// `settings.set-update` — the update flag, required.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SetUpdatePayload {
    pub enabled: bool,
}

impl Payload for SetUpdatePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let enabled = match payload.get("enabled") {
            Some(Value::Bool(flag)) => *flag,
            _ => return Err(ValidationError::PayloadEnabledBool),
        };
        Ok(Self { enabled })
    }
}

/// `admin.backup-delete` / `admin.backup-restore` — the snapshot id
/// the operator named (date-time plus the 4-char suffix, or a legacy
/// stamp directory name). Existence and integrity are the daemon's
/// to prove; the wire shape only carries the id.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct BackupDeletePayload {
    pub id: String,
}

impl Payload for BackupDeletePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            id: require_string(payload.get("id"), "id", 64)?,
        })
    }
}

/// `admin.backup-restore` — see [`BackupDeletePayload`] for the id.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct BackupRestorePayload {
    pub id: String,
}

impl Payload for BackupRestorePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            id: require_string(payload.get("id"), "id", 64)?,
        })
    }
}

/// `settings.set-backup-schedule` — the automatic snapshot switch:
/// `enabled` required; `everySeconds` absent/null means the daemon's
/// default interval (the daemon owns the range validation, like the
/// listen target).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SetBackupSchedulePayload {
    pub enabled: bool,
    pub every_seconds: Option<u64>,
}

impl Payload for SetBackupSchedulePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let enabled = match payload.get("enabled") {
            Some(Value::Bool(flag)) => *flag,
            _ => return Err(ValidationError::PayloadEnabledBool),
        };
        let every_seconds = match payload.get("everySeconds") {
            None | Some(Value::Null) => None,
            Some(Value::Number(number)) => match number.as_u64() {
                Some(seconds) => Some(seconds),
                None => return Err(ValidationError::PayloadBackupEverySeconds),
            },
            Some(_) => return Err(ValidationError::PayloadBackupEverySeconds),
        };
        Ok(Self {
            enabled,
            every_seconds,
        })
    }
}

/// `settings.set-trusted-paths` — a list of non-empty absolute paths,
/// or null to clear (the old `parse_paths`, moved verbatim).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SetTrustedPathsPayload {
    pub paths: Vec<String>,
}

impl Payload for SetTrustedPathsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let paths = match payload.get("paths") {
            None => return Err(ValidationError::PayloadPathsShape),
            Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => {
                let mut paths = Vec::with_capacity(items.len());
                for item in items {
                    let Some(text) = item.as_str() else {
                        return Err(ValidationError::PayloadPathsShape);
                    };
                    if text.is_empty() {
                        return Err(ValidationError::PayloadPathsEntryEmpty);
                    }
                    let candidate = std::path::Path::new(text);
                    if !candidate.is_absolute() && !candidate.has_root() {
                        return Err(ValidationError::PayloadPathsEntryAbsolute {
                            got: text.to_owned(),
                        });
                    }
                    paths.push(text.to_owned());
                }
                paths
            }
            Some(_) => return Err(ValidationError::PayloadPathsShape),
        };
        Ok(Self { paths })
    }
}

/// `settings.setup` / `settings.setup.review` — the provider upsert
/// and removal shape; the deep entry grammar stays with the daemon's
/// `SetupPayload`, which owns the atomic save. There is no default
/// provider or model anywhere in this contract: a session carries
/// the pair it was opened with.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct SettingsSetupPayload {
    pub providers: Value,
    pub remove_providers: Vec<String>,
}

impl Payload for SettingsSetupPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let remove_providers = match payload.get("removeProviders") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) if items.len() <= 32 => {
                let mut ids = Vec::with_capacity(items.len());
                for item in items {
                    ids.push(require_string(Some(item), "removeProviders", 256)?);
                }
                ids
            }
            Some(_) => return Err(ValidationError::PayloadRemoveProvidersShape),
        };
        Ok(Self {
            providers: payload.get("providers").cloned().unwrap_or(Value::Null),
            remove_providers,
        })
    }
}

/// `settings.models` — add or remove one custom model id on a
/// configured provider's own model list.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SettingsModelsPayload {
    pub command: String,
    pub provider: String,
    pub model: String,
}

impl Payload for SettingsModelsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let command = match payload.get("command") {
            Some(Value::String(command)) if command == "add" || command == "remove" => {
                command.clone()
            }
            _ => return Err(ValidationError::PayloadModelsCommand),
        };
        let provider = require_string(payload.get("provider"), "provider", 256)?;
        let model = require_string(payload.get("model"), "model", 512)?;
        Ok(Self {
            command,
            provider,
            model,
        })
    }
}

/// `sandbox` — the op ladder's selector; the op-specific shapes
/// (`CreateRequest` and friends) stay with the daemon's sandbox
/// module, which validates them per op.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SandboxPayload {
    pub op: String,
}

impl Payload for SandboxPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            op: payload
                .get("op")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        })
    }
}
