//! The observability family's request payloads: the ledger feeds, the
//! retry/prune surfaces, usage, logs and audit — validated here in the
//! daemon's historical order with its exact sentences. Stamp and order
//! fields (RFC 3339, the platform path check) stay daemon-side: they
//! validate after these fields in the original sequence, and the split
//! keeps that sequence byte for byte.

use serde_json::{Map, Value};

use crate::error::ValidationError;
use crate::eventlog::LogLevel;
use crate::payload::{parse_duration, require_string};

use super::Payload;

/// `ledger.events` / `ledger.actions` — the feed clamps silently
/// daemon-side; the wire value passes through untouched.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct LedgerEventsPayload {
    pub limit: Option<Value>,
}

impl Payload for LedgerEventsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            limit: payload.get("limit").cloned(),
        })
    }
}

/// `ledger.actions` — the same clamp passthrough.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq)]
#[schemars(rename_all = "camelCase")]
pub struct LedgerActionsPayload {
    pub limit: Option<Value>,
}

impl Payload for LedgerActionsPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            limit: payload.get("limit").cloned(),
        })
    }
}

/// `events.retry` — the failed event to requeue.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct EventsRetryPayload {
    pub event_id: String,
}

impl Payload for EventsRetryPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            event_id: require_string(payload.get("eventId"), "eventId", 64)?,
        })
    }
}

/// `ledger.prune` — kind, then the retention window, then the write
/// flag; the duration grammar is [`crate::payload::parse_duration`].
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct LedgerPrunePayload {
    pub kind: String,
    pub older_than: String,
    /// Derived from `older_than` by the shared grammar; not a wire field.
    #[schemars(skip)]
    pub milliseconds: i64,
    pub apply: bool,
}

impl Payload for LedgerPrunePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let kind = payload.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind != "events" && kind != "actions" {
            return Err(ValidationError::PayloadKind);
        }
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
            kind: kind.to_owned(),
            older_than,
            milliseconds,
            apply,
        })
    }
}

/// `usage.report` — the window and the two optional string filters
/// (the daemon's `days_of` / `optional_string`, moved verbatim).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct UsageReportPayload {
    pub days: i64,
    pub session: Option<String>,
    pub model: Option<String>,
}

impl Payload for UsageReportPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let days = match payload.get("days") {
            None | Some(Value::Null) => 30,
            Some(value) => match value.as_i64() {
                Some(days) if (1..=3650).contains(&days) => days,
                _ => return Err(ValidationError::PayloadDaysRange),
            },
        };
        let session = optional_filter(payload, "session", 512)?;
        let model = optional_filter(payload, "model", 512)?;
        Ok(Self {
            days,
            session,
            model,
        })
    }
}

/// An optional filter: absent or `null` means "no filter"; anything
/// else must pass the envelope's string gate.
fn optional_filter(
    payload: &Map<String, Value>,
    name: &'static str,
    max_bytes: usize,
) -> Result<Option<String>, ValidationError> {
    match payload.get(name) {
        None | Some(Value::Null) => Ok(None),
        value => require_string(value, name, max_bytes).map(Some),
    }
}

/// `logs.query` — limit, the four string filters and the level, in the
/// daemon's order; `since`/`until`/`order` extract leniently and stay
/// validated daemon-side, after these fields as they always were.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct LogsQueryPayload {
    pub limit: u64,
    pub event: Option<String>,
    pub session: Option<String>,
    pub code: Option<String>,
    pub category: Option<String>,
    pub level: Option<LogLevel>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub order: Option<String>,
}

impl Payload for LogsQueryPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => 20,
            Some(Value::Number(number)) => match number.as_u64() {
                Some(value) if (1..=1000).contains(&value) => value,
                _ => {
                    return Err(ValidationError::PayloadLimitWhole { min: 1, max: 1000 });
                }
            },
            Some(_) => {
                return Err(ValidationError::PayloadLimitWhole { min: 1, max: 1000 });
            }
        };
        let event = optional_filter(payload, "event", 128)?;
        let session = optional_filter(payload, "session", 128)?;
        let code = optional_filter(payload, "code", 128)?;
        let category = optional_filter(payload, "category", 128)?;
        let level = match payload.get("level") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => {
                Some(LogLevel::parse(text).ok_or(ValidationError::PayloadLevel)?)
            }
            Some(_) => return Err(ValidationError::PayloadLevel),
        };
        Ok(Self {
            limit,
            event,
            session,
            code,
            category,
            level,
            since: payload
                .get("since")
                .and_then(Value::as_str)
                .map(str::to_owned),
            until: payload
                .get("until")
                .and_then(Value::as_str)
                .map(str::to_owned),
            order: payload
                .get("order")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// `logs.set-level` — the category shape, the level closed set, and
/// the empty combo, exactly as the daemon's `set_level` answered them.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct LogsSetLevelPayload {
    pub category: Option<String>,
    pub level: Option<LogLevel>,
}

impl Payload for LogsSetLevelPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let category = match payload.get("category") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if is_category(text) => Some(text.clone()),
            Some(_) => return Err(ValidationError::PayloadCategoryShape),
        };
        let level = match payload.get("level") {
            Some(Value::String(text)) => {
                Some(LogLevel::parse(text).ok_or(ValidationError::PayloadLevel)?)
            }
            Some(Value::Null) if category.is_some() => None,
            _ => return Err(ValidationError::PayloadLevel),
        };
        if category.is_none() && level.is_none() {
            return Err(ValidationError::PayloadLevel);
        }
        Ok(Self { category, level })
    }
}

/// The daemon's category rule, moved verbatim: a single lowercase
/// segment under 64 bytes, without a dot.
fn is_category(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && !text.contains('.')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// `logs.tail` — `lines` validates here; `file` (the platform path
/// check), `level`, `event` and `format` extract leniently and stay
/// validated daemon-side, in the original order after `lines`.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct LogsTailPayload {
    pub lines: u64,
    pub file: Option<String>,
    pub level: Option<String>,
    pub event: Option<String>,
    pub format: Option<String>,
}

impl Payload for LogsTailPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let lines = match payload.get("lines") {
            None => 100,
            Some(Value::Number(number)) => match number.as_u64() {
                Some(value) if (1..=100_000).contains(&value) => value,
                _ => return Err(ValidationError::PayloadLinesWhole { max: 100_000 }),
            },
            Some(_) => return Err(ValidationError::PayloadLinesWhole { max: 100_000 }),
        };
        Ok(Self {
            lines,
            file: payload
                .get("file")
                .and_then(Value::as_str)
                .map(str::to_owned),
            level: payload
                .get("level")
                .and_then(Value::as_str)
                .map(str::to_owned),
            event: payload
                .get("event")
                .and_then(Value::as_str)
                .map(str::to_owned),
            format: payload
                .get("format")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// `audit.query` — limit and the three text filters, in the daemon's
/// order; the RFC 3339 stamps and `order` validate daemon-side after
/// them, exactly as before.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct AuditQueryPayload {
    pub limit: u64,
    pub event: Option<String>,
    pub actor: Option<String>,
    pub result: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub order: Option<String>,
}

impl Payload for AuditQueryPayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        let limit = match payload.get("limit") {
            None | Some(Value::Null) => 20,
            Some(Value::Number(number)) => match number.as_u64() {
                Some(value) if (1..=1000).contains(&value) => value,
                _ => {
                    return Err(ValidationError::PayloadLimitWhole { min: 1, max: 1000 });
                }
            },
            Some(_) => {
                return Err(ValidationError::PayloadLimitWhole { min: 1, max: 1000 });
            }
        };
        let event = optional_filter(payload, "event", 128)?;
        let actor = optional_filter(payload, "actor", 128)?;
        let result = optional_filter(payload, "result", 128)?;
        Ok(Self {
            limit,
            event,
            actor,
            result,
            since: payload
                .get("since")
                .and_then(Value::as_str)
                .map(str::to_owned),
            until: payload
                .get("until")
                .and_then(Value::as_str)
                .map(str::to_owned),
            order: payload
                .get("order")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// `skills.list` carries no payload fields.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct SkillsListPayload {}

impl Payload for SkillsListPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}
