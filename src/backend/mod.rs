//! The client-side storage records: where a client points, and who it signs
//! in as — two files, deliberately apart.
//!
//! Neither file holds a credential. The session token lives in a third,
//! private file, so these records can be read, copied, diffed, and printed
//! without exposing anything. The split is the point: a target and an
//! identity are shareable, a token is not. Registration (the target) is
//! long-lived; the account names who `login` authenticates as.
//!
//! Every client (CLI, web, mobile) stores its own copy of this shape: a phone
//! cannot read a laptop's file and must not need to. What is shared is the
//! shape itself, defined here so the clients cannot drift apart. The daemon
//! never reads it.

use serde::{Deserialize, Serialize};

/// The target record's current `version` value.
pub const BACKEND_TARGET_VERSION: u32 = 1;

/// The account record's current `version` value.
pub const ACCOUNT_FILE_VERSION: u32 = 1;

/// One stored backend: the address the client dials. Registration only —
/// the account it signs in as lives in [`AccountFile`], and the session
/// token in the private credential file.
///
/// Ranges the writer is responsible for: `host` is an address or name of
/// 1..=255 bytes, `port` is 1..=65535, `device` is 1..=64 JS string length
/// units. `saved_at` is the client's own stamp (ISO-8601, millisecond, `Z`)
/// and is informational.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendTarget {
    /// [`BACKEND_TARGET_VERSION`]; a newer client may write a higher one.
    pub version: u32,
    /// The daemon's address (a tailnet IP, a loopback IP, or a name).
    pub host: String,
    /// The daemon's TCP port.
    pub port: u16,
    /// The client's own name for itself, sent as `login`'s `device` label.
    pub device: String,
    /// When the client wrote the record.
    pub saved_at: String,
}

impl BackendTarget {
    /// Builds a record at the current version.
    pub fn new(
        host: impl Into<String>,
        port: u16,
        device: impl Into<String>,
        saved_at: impl Into<String>,
    ) -> Self {
        Self {
            version: BACKEND_TARGET_VERSION,
            host: host.into(),
            port,
            device: device.into(),
            saved_at: saved_at.into(),
        }
    }
}

/// One stored account: the username `login` presents. Written at sign-in,
/// kept across sign-outs so the next `login` knows who to ask a password
/// for; never a credential.
///
/// Ranges the writer is responsible for: `username` is 1..=64 JS string
/// length units. `saved_at` is informational, same rule as the target.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountFile {
    /// [`ACCOUNT_FILE_VERSION`]; a newer client may write a higher one.
    pub version: u32,
    /// The account username the client signs in with.
    pub username: String,
    /// When the client wrote the record.
    pub saved_at: String,
}

impl AccountFile {
    /// Builds a record at the current version.
    pub fn new(username: impl Into<String>, saved_at: impl Into<String>) -> Self {
        Self {
            version: ACCOUNT_FILE_VERSION,
            username: username.into(),
            saved_at: saved_at.into(),
        }
    }
}
