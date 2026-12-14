//! The Node sidecar door: commands (host → sidecar) and events
//! (sidecar → host) over newline-delimited JSON on stdin/stdout.
//!
//! The Rust side owns the agent loop, retries, queueing and cancellation;
//! the sidecar is a stateless model transport — one process, many calls,
//! no conversation state. Unknown event types are ignored and logged by
//! the decoder (forward compatibility); a line that is not JSON, or that
//! exceeds the line cap, is a protocol violation and kills the process.
//! Source decision record: `docs/sidecar-door.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The door's own protocol version, negotiated at the handshake.
pub const SIDECAR_PROTOCOL_VERSION: u32 = 1;

/// One provider entry in a call. `key` must be on the sidecar's embedded
/// allowlist — an unknown key is refused, never used as a package name.
/// `api_key` travels only over stdin and is never logged or persisted.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarProvider {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

/// A tool handed to the SDK as a schema only: there is no `execute`
/// channel in the contract, so the SDK cannot run its own loop — the
/// host receives the call and decides.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarTool {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub parameters: Value,
}

/// What the host asked for. `Call` is an ordinary chat step; `Review` is one
/// schema-constrained decision (the auto-review judge).
#[derive(
    schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum SidecarCallKind {
    /// One chat step: text, reasoning, tool calls.
    #[default]
    Call,
    /// One structured decision: the answer arrives as an `object` event.
    Review,
}

impl SidecarCallKind {
    /// Absence on the wire means `call`, so the key is skipped for it.
    fn is_call(&self) -> bool {
        matches!(self, Self::Call)
    }
}

/// One model call. `messages` is the AI SDK message array kept as opaque
/// JSON: the typed extraction lands with the agent-loop slice, and the
/// door's job is a lossless pass-through (providerOptions, reasoning
/// parts and cache marks included).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarCall {
    pub id: String,
    pub provider: SidecarProvider,
    pub model: String,
    pub messages: Value,
    /// The assembled system prompt. Absent on calls that carry none —
    /// the key never appears on the wire then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(default)]
    pub tools: Vec<SidecarTool>,
    /// Output ceiling for this request (the compaction engine's summary
    /// budget). Absent on ordinary chat calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u64>,
    /// Request-level provider options (reasoning effort, cache metadata)
    /// the source passes with side requests like compaction. Absent on
    /// ordinary chat calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_options: Option<Value>,
    /// The call's flavour. Absent means `call`; the key never appears on that
    /// wire, so an older sidecar keeps reading the same command.
    #[serde(default, skip_serializing_if = "SidecarCallKind::is_call")]
    pub kind: SidecarCallKind,
    /// The JSON Schema a `review` answer must satisfy (the decision shape).
    /// Absent on ordinary calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<Value>,
}

/// One MCP server definition the host resolved for a call: env and
/// header values are already resolved from the host's variables by
/// the daemon (definitions themselves store names only). The sidecar
/// caches connections by the hash of this shape per account.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerDef {
    pub id: String,
    /// `stdio`, `http` or `sse` — the transport the sidecar connects.
    pub transport: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The definition carries an OAuth block: the daemon resolves a
    /// fresh access token per turn and injects the Authorization
    /// header before the sidecar sees the definition.
    #[serde(default)]
    pub oauth: bool,
    /// Origin-scope relay: the daemon already opened a hosted
    /// session for this server on its origin machine; the sidecar
    /// connects through that session instead of spawning anything.
    /// Absent on every daemon-home definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_session_id: Option<String>,
    /// Relay-HTTP addressing (origin-scope HTTP servers): the
    /// daemon opens one byte-relay session per HTTP connection
    /// through the origin, which dials `relay_url` itself — header
    /// values never leave that machine, the executor injects them.
    /// `relay_origin` names the origin machine; the workspace root
    /// and definition hash scope the session like a stdio relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_workspace_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_config_hash: Option<String>,
}

/// One tool an MCP server announces (its raw definition, unchanged).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub input_schema: Value,
}

/// One server's discovery outcome: its tools, or the sentence its
/// connection failed with (one dead server never fails the list).
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpListedServer {
    pub id: String,
    pub tools: Vec<McpToolDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Host → sidecar commands.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum SidecarCommand {
    #[serde(rename = "call")]
    Call(Box<SidecarCall>),
    #[serde(rename = "cancel")]
    Cancel { id: String },
    /// Discover one account's MCP tools (connecting what the pool
    /// lacks). Answered by an `mcp-tools` event for `request_id`.
    #[serde(rename = "mcp.list")]
    McpList {
        request_id: String,
        account_key: String,
        servers: Vec<McpServerDef>,
    },
    /// Invoke one MCP tool. Answered by an `mcp-result` event (or the
    /// shared `error` event) for `request_id`.
    #[serde(rename = "mcp.call")]
    McpCall {
        request_id: String,
        account_key: String,
        servers: Vec<McpServerDef>,
        server_id: String,
        tool: String,
        arguments: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout_ms: Option<u64>,
    },
    /// Origin stdin bytes for a relay transport, forwarded by the
    /// daemon from the origin executor. Unsolicited: it answers no
    /// request, it feeds the session's message pump.
    #[serde(rename = "host.data")]
    HostData {
        session_id: String,
        data_base64: String,
    },
    /// An origin hosted process ended; its relay transport closes.
    #[serde(rename = "host.closed")]
    HostClosed {
        session_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Answer to a sidecar `host-open-request`: the session the
    /// daemon opened on the origin (or why it could not).
    #[serde(rename = "host.opened")]
    HostOpened {
        request_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
}

/// The sidecar's startup announcement. The host refuses to send calls
/// until this arrives and validates: protocol version match, and the
/// requested provider keys present in the allowlist report.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarReady {
    pub protocol_version: u32,
    pub ai_sdk_version: String,
    pub providers: Vec<String>,
}

/// Error classes the host makes policy decisions from. `Other` catches
/// unknown kinds so a newer sidecar never breaks the door.
#[derive(schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SidecarErrorKind {
    Auth,
    RateLimit,
    ContextOverflow,
    Network,
    Aborted,
    InvalidRequest,
    #[serde(other)]
    Other,
}

/// Sidecar → host events. Field names are camelCase on the wire; each
/// carries the call id it belongs to.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum SidecarEvent {
    #[serde(rename = "ready")]
    Ready(SidecarReady),
    #[serde(rename = "text-delta")]
    TextDelta { id: String, delta: String },
    #[serde(rename = "reasoning-delta")]
    ReasoningDelta {
        id: String,
        delta: String,
        /// The provider's thinking signature when it arrives on this part
        /// (Anthropic signature, OpenAI encrypted reasoning) — forwarded
        /// untouched so multi-step turns can echo it back.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
    },
    #[serde(rename = "tool-call")]
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_id: Option<String>,
    },
    /// The one structured answer a `review` call produces. `finish`
    /// follows it, exactly like a chat step.
    #[serde(rename = "object")]
    Object { id: String, object: Value },
    #[serde(rename = "usage")]
    Usage {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        completion_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reasoning_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total_tokens: Option<u64>,
        /// The input-token split the accounting row stores (`usage.inputTokenDetails`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        no_cache_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cache_read_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cache_write_tokens: Option<u64>,
        /// The output-text split (`usage.outputTokenDetails.textTokens`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text_tokens: Option<u64>,
        /// Raw provider usage, where an inline cost may sit
        /// (`usage.raw`, forwarded untouched).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raw: Option<Value>,
    },
    #[serde(rename = "finish")]
    Finish {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finish_reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider_metadata: Option<Value>,
        /// The provider's own response id (`finish-step.response.id`) →
        /// the usage row's `generation_id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        response_id: Option<String>,
    },
    /// Discovery answer for one `mcp.list` command.
    #[serde(rename = "mcp-tools")]
    McpTools {
        request_id: String,
        servers: Vec<McpListedServer>,
    },
    /// One `mcp.call` result, verbatim from the server.
    #[serde(rename = "mcp-result")]
    McpResult { request_id: String, result: Value },
    /// The sidecar asks the daemon to open one relay session for
    /// an origin HTTP server (one per HTTP connection; the origin
    /// dials the definition's address itself). Answered by a
    /// `host.opened` command for `request_id`.
    #[serde(rename = "host-open-request")]
    HostOpenRequest {
        request_id: String,
        origin: String,
        server_id: String,
        workspace_root: String,
        config_hash: String,
    },
    /// Relay transport bytes for the daemon to forward to the
    /// origin executor as `host.input`. Unsolicited by any call.
    #[serde(rename = "host-data")]
    HostData {
        session_id: String,
        data_base64: String,
    },
    /// A relay transport closed; the daemon ends its session.
    #[serde(rename = "host-close")]
    HostClose { session_id: String },
    #[serde(rename = "error")]
    Error {
        id: String,
        kind: SidecarErrorKind,
        retryable: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_after_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn mcp_commands_and_events_round_trip_camel_case() {
        let servers = vec![McpServerDef {
            id: "echo".to_owned(),
            transport: "stdio".to_owned(),
            command: Some("npx".to_owned()),
            args: vec!["-y".to_owned(), "pkg".to_owned()],
            env: BTreeMap::from([("TOKEN".to_owned(), "resolved-value".to_owned())]),
            cwd: None,
            url: None,
            headers: BTreeMap::new(),
            oauth: false,
            relay_session_id: None,
            relay_url: None,
            relay_origin: None,
            relay_workspace_root: None,
            relay_config_hash: None,
        }];
        let command = SidecarCommand::McpList {
            request_id: "mcp-list-1".to_owned(),
            account_key: "usr-1".to_owned(),
            servers: servers.clone(),
        };
        let wire = serde_json::to_string(&command).expect("encode");
        assert!(wire.contains("\"requestId\""), "{wire}");
        assert!(wire.contains("\"accountKey\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarCommand>(&wire).expect("decode"),
            command
        );

        let call = SidecarCommand::McpCall {
            request_id: "mcp-call-1".to_owned(),
            account_key: "usr-1".to_owned(),
            servers,
            server_id: "echo".to_owned(),
            tool: "echo".to_owned(),
            arguments: serde_json::json!({ "text": "hi" }),
            timeout_ms: Some(30_000),
        };
        let wire = serde_json::to_string(&call).expect("encode");
        assert!(wire.contains("\"mcp.call\""), "{wire}");
        assert!(wire.contains("\"serverId\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarCommand>(&wire).expect("decode"),
            call
        );

        let event = SidecarEvent::McpTools {
            request_id: "mcp-list-1".to_owned(),
            servers: vec![McpListedServer {
                id: "echo".to_owned(),
                tools: vec![McpToolDef {
                    name: "echo".to_owned(),
                    description: Some("Echo".to_owned()),
                    input_schema: serde_json::json!({ "type": "object" }),
                }],
                error: None,
            }],
        };
        let wire = serde_json::to_string(&event).expect("encode");
        assert!(wire.contains("\"mcp-tools\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarEvent>(&wire).expect("decode"),
            event
        );

        let open_request = SidecarEvent::HostOpenRequest {
            request_id: "open-1".to_owned(),
            origin: "org-1".to_owned(),
            server_id: "lan".to_owned(),
            workspace_root: "/repo".to_owned(),
            config_hash: "def456".to_owned(),
        };
        let wire = serde_json::to_string(&open_request).expect("encode");
        assert!(wire.contains("\"host-open-request\""), "{wire}");
        assert!(wire.contains("\"workspaceRoot\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarEvent>(&wire).expect("decode"),
            open_request
        );

        let opened = SidecarCommand::HostOpened {
            request_id: "open-1".to_owned(),
            session_id: Some("sess-9".to_owned()),
            error: None,
        };
        let wire = serde_json::to_string(&opened).expect("encode");
        assert!(wire.contains("\"host.opened\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarCommand>(&wire).expect("decode"),
            opened
        );
    }

    #[test]
    fn host_relay_commands_and_events_round_trip() {
        let relay_def = McpServerDef {
            id: "client:echo".to_owned(),
            transport: "relay".to_owned(),
            command: None,
            args: Vec::new(),
            env: BTreeMap::new(),
            cwd: None,
            url: None,
            headers: BTreeMap::new(),
            oauth: false,
            relay_session_id: Some("s-1".to_owned()),
            relay_url: None,
            relay_origin: None,
            relay_workspace_root: None,
            relay_config_hash: None,
        };
        let wire = serde_json::to_string(&relay_def).expect("encode");
        assert!(wire.contains("\"relaySessionId\":\"s-1\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<McpServerDef>(&wire).expect("decode"),
            relay_def
        );

        let command = SidecarCommand::HostData {
            session_id: "s-1".to_owned(),
            data_base64: "e30=".to_owned(),
        };
        let wire = serde_json::to_string(&command).expect("encode");
        assert!(wire.contains("\"host.data\""), "{wire}");
        assert!(wire.contains("\"dataBase64\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarCommand>(&wire).expect("decode"),
            command
        );

        let closed = SidecarCommand::HostClosed {
            session_id: "s-1".to_owned(),
            error: Some("process exited".to_owned()),
        };
        let wire = serde_json::to_string(&closed).expect("encode");
        assert!(wire.contains("\"host.closed\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarCommand>(&wire).expect("decode"),
            closed
        );

        let event = SidecarEvent::HostData {
            session_id: "s-1".to_owned(),
            data_base64: "aGk=".to_owned(),
        };
        let wire = serde_json::to_string(&event).expect("encode");
        assert!(wire.contains("\"host-data\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarEvent>(&wire).expect("decode"),
            event
        );

        let close = SidecarEvent::HostClose {
            session_id: "s-1".to_owned(),
        };
        let wire = serde_json::to_string(&close).expect("encode");
        assert!(wire.contains("\"host-close\""), "{wire}");
        assert_eq!(
            serde_json::from_str::<SidecarEvent>(&wire).expect("decode"),
            close
        );
    }
}
