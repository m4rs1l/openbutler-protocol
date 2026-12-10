//! Control-plane status shapes.

use serde::{Deserialize, Serialize};

use crate::screen::ScreenLine;
use crate::util::{de_trio_option, trio_absent};

/// Answer to a `status` request on a current host (TS `DaemonStatus`).
///
/// Field semantics worth keeping:
/// - `unresponsive`: the pid is alive but IPC is dead — counts are unknown,
///   they are *not* zero.
/// - `entry`: the host's entry script (source or bundle) for vintage checks.
/// - `build_id`: the running host's build identity (its own version). It is
///   informational: clients compare protocol versions, never these strings,
///   and *absent* means an older host that did not report one (see
///   [`crate::util::de_trio_option`]).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonStatus {
    pub pid: u32,
    pub started_at: String,
    pub connected_clients: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedules: Option<u32>,
    /// Present only as `true`; counts are unknown in this state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresponsive: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    #[serde(
        default,
        deserialize_with = "de_trio_option",
        skip_serializing_if = "trio_absent"
    )]
    pub build_id: Option<Option<String>>,
    /// The status screen, composed by the host. Defaulted and skipped while
    /// empty so a host that predates the field still round-trips its own
    /// shape; a client prints it and decides nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<ScreenLine>,
    /// The capability keys the acting account holds: the host's answer to
    /// "what does this connection see", so a client renders its surface
    /// from the host instead of guessing from the catalog. Defaulted and
    /// skipped while empty so an older host round-trips untouched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// A host that predates the field answers untouched (deny-by-default
    /// clients fall back to the catalog), and a host that reports the keys
    /// carries them verbatim.
    #[test]
    fn the_capability_list_round_trips_both_generations() {
        let legacy = r#"{"pid":7,"startedAt":"t","connectedClients":1}"#;
        let status: DaemonStatus = serde_json::from_str(legacy).expect("legacy shape");
        assert!(status.capabilities.is_empty());

        let current = r#"{"pid":7,"startedAt":"t","connectedClients":1,"capabilities":["sessions.read","status.read"]}"#;
        let status: DaemonStatus = serde_json::from_str(current).expect("current shape");
        assert_eq!(status.capabilities, ["sessions.read", "status.read"]);
        let encoded = serde_json::to_string(&status).expect("encodes");
        assert!(encoded.contains("capabilities"));
    }
}
