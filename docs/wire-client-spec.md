# The wire client spec

Everything a client needs to speak to an OpenButler daemon, with the
test or vector that pins each rule. A language SDK implements exactly
this; nothing here is optional, and nothing here is undecided — where a
rule lives in code, the citation names it.

Contracts are proven twice: semantic round-trips in `conformance/`
(decode → re-encode identity, malformed rejection) and behavior tests in
the daemon's `crates/daemon/tests/`. Cite both when a rule has both.

## Doors

- **HTTP door** — `POST /api/{action}` carries one request and one
  envelope with `Authorization: Bearer <token>`. Every HTTP request is
  classified `remote`, so `exposure: local` actions are refused with the
  action's own sentence (daemon `dispatch::route`, exposure gate).
  Pinned by `action_catalog.rs` (daemon) and the catalog metadata in
  `openbutler-protocol/tests/action_catalog.rs`.
- **WebSocket door** — `/ws` carries newline-delimited JSON frames, both
  requests and the event stream. A loopback peer is treated as the
  machine's own door (local admin capability set); a non-loopback peer
  is `remote` (daemon `supervisor.rs`). Pinned by `auth_plane.rs`
  (admission over `/ws`).
- **Local pipe** — the host pipe (named pipe on Windows, unix socket
  elsewhere) is the machine identity. Not required for SDK v1.

## Authentication

1. `POST /api/login` trades the account password for a device session
   token.
2. Over a framed door (WS or pipe) the **first frame** carries that
   token — the exact frame is `conformance/auth-first-frame.json`,
   exercised by `openbutler-protocol/tests/conformance.rs` and the
   admission paths in `auth_plane.rs`.
3. Refusals fail closed: an unknown or disabled account holds an empty
   key set and every capability-gated action denies (daemon
   `dispatch::route`, capability gate; `capability_gate.rs`).

## Envelope

- Requests are `{version, id, action, ...payload}`; `id` and `action`
  are 1–64 JS string length units. `validate_request` in
  `openbutler-protocol/src/envelope.rs` owns the gate; vectors:
  `conformance/envelope-negative.json`.
- The host refuses a frame whose `version` differs from
  `DAEMON_PROTOCOL_VERSION` — a mixed-version pair fails loudly instead
  of misreading a field (same vectors).
- JSON object key order and whitespace are not part of the contract.

## attach and binding

1. `attach` answers `bindingKey`; every later session-bound request
   echoes it verbatim. The host refuses a mismatch (daemon
   `binding_gate`). Vectors: `conformance/request-attach.json`,
   `conformance/attach-result.json`; sentences pinned by
   `crates/daemon/tests/attach.rs`.
2. `attach`'s six position-stable top fields validate in payload order
   (`clientKind`, `entriesWindow`, `workspaceRoot`, `originId`,
   `isolatedSession`, `newChatSession`); the branch ladder validates
   its own fields where it always did — pinned by
   `crates/daemon/tests/attach.rs` and
   `openbutler-protocol/tests/payloads_session.rs`.

## Framing

- Frames are newline-delimited JSON (`FrameDecoder`,
  `openbutler-protocol/src/frame.rs`), capped by
  `MAX_DAEMON_FRAME_BYTES`; a frame over the cap is refused with the
  decoder's sentence. Pinned by `frame_property.rs`.
- `POST /api/{action}` refuses `streams` actions with a sentence that
  names `/ws` — streams exist only on the WebSocket door. Pinned by
  `http_api.rs` (the `/ws` assertion).

## Streaming

- On `/ws` the daemon pushes `DaemonEvent` frames (snapshot, patches,
  deltas, error, finish) after the response envelope. Reassembly order
  and the delta kinds are the protocol's session/patch types
  (`SessionEntriesPatch`, `TextDelta`, …) with vectors under
  `conformance/` (`event-snapshot.json`, `patch-delta.json`,
  `sidecar-event-*.json`); end-to-end behavior pinned by
  `sidecar_door.rs` and `fanout.rs`.

## Payload rules

- Every action's request payload parses through
  `openbutler_protocol::payloads::Payload::parse` with the daemon's
  historical sentences; the per-action pin suites are
  `payloads.rs`, `payloads_session.rs`, `payloads_admin.rs`,
  `payloads_observability.rs`, `payloads_integrations.rs`
  (protocol) and `payload_sentences.rs`, `payload_session.rs`,
  `payload_identity.rs`, `payload_observability.rs`,
  `payload_integrations.rs` (daemon, through `handle()`).
- `requireString` / `requireInteger` semantics: one fixed sentence per
  failure mode; `requireInteger` accepts integral floats
  (`Number.isInteger`), while the surfaces that always used `as_i64` /
  `as_u64` keep refusing them (`entriesWindow`, `limit`, `days`) —
  pinned by the suites above.
- Every catalog action has a typed payload and a `payloadSchema` entry
  in `schema/openbutler.schema.json` — pinned by
  `payload_bijection.rs` and `tests/schema.rs`.

## Reading the catalog

`GET /api/actions` (unauthenticated) returns the full catalog — each
action's `exposure`, `mutates`, `viewOnly`, `capability`, `streams` and
optional per-command rules. The same catalog is embedded in the schema
artifact. `GET /api/health` answers readiness plus wire and build
identity.
