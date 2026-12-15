# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `openbutler-update` crate: the shared GitHub-release update
  core (bounded fetching with a declared User-Agent, latest
  release lookup, checksum-verified downloads, atomic binary
  replacement with rollback) consumed by the daemon and executor
  self-update paths.

## [0.1.0] - 2026-12-13

### Changed

- The dead v2 job surface is removed: `job.classify` / `job.offer`,
  `ClassifyRequest`, `ClassifyAnswer`, `ScopeAnswer`, `JobOffer` and
  `JobResume` have had no sender or receiver since the bridge
  redesign (the daemon classifies lexically and hands the origin one
  `job.run` command). `JobResult.result` is removed with them; it was
  always `None`.

### Added

- `shell` module: the one shell-resolution kernel (candidate order,
  launcher flags, dialect of an executable name) shared by the daemon
  and the executor, so the two cannot drift apart.

## [0.1.1] - 2026-12-14

### Added

- `sandbox.network` action: one account's sandbox egress mode
  (off / restricted / open) and domain allowlist, gated on the
  identity capability with the own-account rule in the daemon.
- Origin HTTP relay addressing: `HostedServerInfo.url` for http
  origin servers the executor dials itself, the matching
  `McpServerDef` relay fields, and the sidecar door pair
  (`host-open-request` event / `host.opened` command) the sidecar
  uses to open one relay session per HTTP connection.

### Changed

- Job cancellation is a typed `JobCancel` payload carrying the
  job id, stamped at the negotiated executor-door version.

## [Unreleased]

### Added

- `settings.set-agent-computer` - the agent computer feature switch:
  `{op}` is `enable`, `disable`, or `remove` (SettingsManage, callable
  by a signed-in remote admin). The payload type, the closed op
  grammar, and its refusal sentence (`PayloadAgentComputerOp`) land
  with the catalog entry; the schema artifact is regenerated.
- `executor.hello` negotiation shapes: `HelloRequest` /
  `HelloAnswer`, the `executor.hello` frame name, and
  `select_common_version` (highest common wire version, `None` on
  disjoint or inverted ranges). Additive only; the legacy
  auth-first flow is unchanged.

### Changed

- `daemon.install` / `daemon.uninstall` are renamed to `daemon.enable`
  / `daemon.disable`: `install` reads as "fetch and set up the program"
  (apt, brew), while this pair only writes or removes the sign-in
  entry. The family now speaks the service manager's vocabulary
  end to end - `start`, `stop`, `restart`, `status`, `enable`,
  `disable` - and no backward-compat alias carries the old names.

### Added

- `whoami` answers who this connection is: the account (or the machine
  on the pipe), its role, and the door it came through - the identity
  line a client prints for the operator, behind the `self` key.

### Removed

- `admin.create` is gone: account creation is one surface. The first
  account on an empty host becomes the admin through `user.add`
  whatever role the payload asks for; later accounts take the role they
  are given. Its `audit.admin_created` event leaves the catalogue with
  it — `user.add` records `audit.user_added` either way.

### Added

- `sessions.any`: the scope key the session-ownership filter reads - an
  admin holds it (seeded with the catalog) and a member does not, so
  "sees every session" becomes a key instead of a role-name check. No
  action declares it; it is a question about a connection, not an
  operation.
- `device.list` and `device.revoke` (remote, `self`): the caller's own
  device sessions - who signed in from where, and the door out of one
  of them. The stolen-token recovery a user can run from any of their
  remaining devices; another account's sessions are not reachable
  through these two.

## [0.0.6] - 2026-12-05

### Added

- `DEFAULT_LISTEN_PORT` (8317) and `DEFAULT_CONTROL_PLANE_PORT` (8318),
  exported at the crate root: the product's default endpoints pinned
  once, so door and plane addresses cannot drift between the clients
  and the host.
- `AccountFile`: the account username moved out of `BackendTarget` into
  its own record - registration says where, the account says who, and a
  legacy target that still carries the username keeps loading (the
  unknown key is ignored) until the next sign-in writes the split.
- `auth.logout` (remote, mutating, `self`): the acting connection signs
  itself out - the host revokes the device session behind its token in
  the same call. The key exists for exactly this: every account signs
  out of its own sessions.

### Changed

- `stop` (and its `restart` flag) is a Remote action: the exposure
  carries it to every admitted connection and the capability decides -
  an admin may stop or restart the host from anywhere, exactly like
  restarting Jellyfin from its own panel. Local-only remains for the
  identity and process actions (`admin.create`, `daemon.install`,
  `daemon.uninstall`, `logs.tail`, `sessions.prune`,
  `settings.set-listen`).
- A refused session now points at `openbutler login`: registration and
  sign-in are two acts, and the sentence names the one that fits.

## [0.0.5] - 2026-12-03

### Added

- `daemon.update` (remote, mutating, `host.manage`): the update command as
  one host-side pipeline - a synchronized check against the release index,
  the download it stages when a patch is newer, and the swap applied to the
  running host itself. The operator runs the command from anywhere; the host
  stops, keeps the previous binary as `.old`, spawns the new build (the
  start lock holds the newcomer until the old host exits) and answers before
  shutting down.

## [0.0.4] - 2026-12-02

### Added

- The `Capability` key on every catalog entry: each action now declares the
  one capability key it requires (`sessions.write`, `settings.manage`,
  `host.manage`, ... — 66 actions, 11 keys, exact mapping pinned by a test).
  Roles are named bundles of these keys and permission checks ask for a key,
  never for a role name, so new roles stay pure data. The key is a required
  constructor parameter: an action cannot be declared without one.
- `capability` in the rendered catalog JSON (`GET /api/actions`), so clients
  and third-party tooling can display what each action needs.
- An optional `user` field on the audit record: the `usr-` id behind the
  actor when a signed-in session acted. Absent on old records and on the
  host pipe, with a serialization skip that keeps every pre-existing chain
  hash verifiable.
- The account surface (`user.*`): `user.list` (remote, read-only, not
  view-only) plus `user.add`, `user.remove`, `user.disable` and
  `user.enable` (remote, mutating) — all five carrying `users.manage`, so
  managing who may sign in sits behind one capability key.
- `DaemonStatus.capabilities`: the acting account's capability keys travel
  in the host's own `status` answer, so a client renders the surface it may
  show from the host instead of guessing from the catalog (defaulted and
  skipped while empty; both generations round-trip in the pinned test).
- `settings.set-update` (remote, mutating, `settings.manage`): the update
  retrieval switch over the wire — `{enabled: true|false}` saves
  `updateEnabled` through the settings pair and reloads the live copy, so
  an admin flips patch retrieval from any client, not only the host's
  editor.

### Removed

- `session.select-project` and the `projects.json` registry it bound from:
  the action left the catalog (its capability pin and docs row went with
  it); the record's `SessionProject` field stays for sessions that carry
  one.

## [0.0.3] - 2026-12-01

### Added

- The notification contract (`notifications`): the `NotificationView`
  shape, the three human attention levels (`info`/`warn`/`error`), the
  `category.thing` kind rule and the title/body/dedupe ceilings — one
  inbox surface for every producer and reader.
- The `notifications.emit` action (remote, mutating, not view-only): any
  signed-in session may put a notification in the inbox; a view-only
  session may not.
- The `notifications.list` action (remote, read-only, view-only): the
  inbox with its unread count, readable by a read-only session.
- The `notifications.mark-read` action (remote, mutating): one
  `notificationId` or the whole inbox.

### Changed

- `admin.backup` moved from local to remote exposure: the snapshot belongs
  to the backend that holds the data, wherever that backend runs. A client
  asks its own backend (auto-discovered on this machine, or the one it
  connected to), and the daemon decides - there is no client-side notion of
  a "local only" target.

- `status`, `about.report`, `usage.report` and `keys.list` are now
  view-only reads: the view_only flag answers "may a read-only session
  call this" for every action, and these four are reads. The daemon's
  view-only gate consults that flag regardless of the pre-attach
  partition, so the flag cannot be bypassed by routing (a view-only
  session could previously reach mutating pre-attach actions).

## [0.0.2] - 2026-12-01

### Added

- The `admin.backup` action (local exposure, mutating): asks the host to
  snapshot its own data directory into `backups/<timestamp>`. The host
  machine's files stay a host-machine concern, so a remote session never
  holds it.
- The event log contract (`eventlog`): the 12-field `LogRecord` schema,
  the five `LogLevel`s (adding `trace`), the `category.action` event-name
  rule and the additive event catalog (`EVENTS`). Legacy flat lines
  (`schema` 0) keep parsing.
- The `logs.query` action (remote exposure, read-only): the host serves
  filtered records from its own log over any authenticated connection.
- The `logs.set-level` action (remote exposure, mutating): the runtime log
  level changes through the daemon; the admin account governs it like any
  other runtime state.
- The audit contract (`audit`): the `AuditRecord` shape with its
  tamper-evident hash chain (SHA-256 over the previous hash and the
  canonical body), the chain walker, and eight `audit.*` catalog entries
  covering login, admin creation, keys, permissions, settings, backup,
  autostart and pruning.
- The `audit.query` action (remote exposure, read-only): the host serves
  its append-only audit chain over any authenticated connection.
- The `audit.refused` catalog entry: a connection asked for something its
  authority does not cover (exposure and view-only refusals become
  evidence too).

## [0.0.1] - 2026-11-30

### Changed

- The attach answer names the binding `bindingKey` instead of `workspaceKey`.
  The workspace concept left the product, so the field that ties a
  connection to one session directory now says what it is; every later
  session-bound request echoes the same key. The wire version stays at 2:
  the products are 0.0.x, so a mismatch between an old client and a new
  host is expected and does not need a number of its own.

### Removed

- WebStatus and DaemonStatus.web. The daemon no longer embeds a browser  surface: it is a backend, so the status answer has no web listener to  report. The field was optional and skipped when absent, so a client that  never read it is unaffected; a client that did reads a host that serves no  web, which is now the only state.
- The web.report action, with the surface it reported (53 actions to 52).

### Added

- Strict response and event contracts. `DaemonResponse` rejects simultaneous
  `result`/`error` fields and inconsistent `ok` values during deserialization;
  `validate_event` applies the same version gate to unsolicited frames.
  Conformance fixtures are registered from one macro, checked against the
  directory automatically, and include shared negative envelope vectors.
- Bounded, typed remote admission. `AdmissionFrame` ignores unknown fields
  without building a value tree, `MAX_ADMISSION_FRAME_BYTES` caps the first
  frame at 64 KiB, and admission ids/tokens now share the envelope limits.
  `check_json_budget` rejects excessive JSON node counts or nesting before
  deserialization, and `FrameDecoder::pending` lets a bounded admission
  decoder hand an unfinished tail to the regular decoder.

- The action catalog. `Action`, `Exposure`, `ACTIONS` and `find` declare
  every name a client may put in `DaemonRequest.action` in one place, each
  with the three facts a client and the host both need: whether a signed-in
  remote connection may call it or it needs the host machine's own identity,
  whether it changes stored state, whether a read-only attachment may use
  it, and whether its answer opens a live stream of frames - the browser
  bridge serves one request and one answer, so a streaming action (attach)
  is refused there by the catalog fact rather than by a hard-coded name.
  Additive: the envelope and every existing payload are unchanged.

- Optional per-subcommand action authority. `Action::with_commands` supplies
  const `CommandExposure` metadata, and `Action::to_json` emits a `commands`
  object only when it is present. `mcp.manage` now declares `list` as remote
  and read-only and `add`/`remove` as local mutations; `schedule.manage`
  distinguishes its non-mutating commands from its mutations. Other catalog
  entries keep their existing JSON shape.

- The session.search action. SessionSearchRequest carries the
  keywords and the paging knobs, SessionSearchMatch the ids that open a hit
  plus the tier that produced it, and SessionSearchAnswer the rows, the
  keywords actually searched and dropped, and the screen the host composed -
  so a client prints lines instead of rebuilding the table. Additive: a
  client that never sends the action is unaffected.
- The `review` call kind and its `object` answer. `SidecarCall` gains `kind`
  and `schema`, and `SidecarEvent` gains `Object { id, object }`: one
  schema-constrained decision, which the auto-review judge needs. Absent
  `kind` still means an ordinary chat step, so the command bytes of a chat
  call are unchanged and an older sidecar reads them as before.

- The wire contract as a standalone crate: frame encoding for the IPC
  transport, the request and response envelopes, the admission first frames
  (`pair`, `auth`), and the shared state types both sides read.
- Endpoint discovery as the shared client dial rule: one place decides
  whether a client reaches the host over the named pipe, the Unix socket or
  a TCP address, so a client never reimplements the choice.
- `SessionRecordWindow`: a `session.load` answer carries the tail of a
  transcript plus `entriesFrom` and `totalEntries` markers, so a record over
  the frame cap can be paged instead of refused. An answer without the
  markers still means the whole record.
- `ScreenLine` and `Tone`: a typed answer can carry the host's finished
  screen, one line per entry with its tone, so a client applies its glyph
  palette instead of deciding what a line says.
- `SessionListAnswer`: the session picker's rows and their screen travel
  together.
- `DaemonStatus.lines` and `DaemonStatus.web`: the status answer carries the
  host's own screen, and a host serving the web surface publishes its bind
  address and pair URL.
- `login` as the device bootstrap frame, with `LoginSuccess { deviceId, token,
  expiresAt }`: an account username and password travel once per device and
  the host answers with a session token, so a client never needs a credential
  minted by hand on the host. `auth` stays the per-connection frame; `pair` and
  `PairSuccess` remain classified until the host switches to accounts, and the
  slice that wires `login` removes them.
- Five fixed sign-in answers: `SESSION_REFUSED` (unknown, expired, or revoked
  session), `LOGIN_FAILED` (never says which half was wrong), `LOGIN_THROTTLED`
  (fixed wording, no interpolated number), `NO_ACCOUNT`, and
  `TOO_MANY_DEVICES`.
- Shape caps for the new frame: `MAX_USERNAME_LENGTH`, `MAX_DEVICE_LENGTH`,
  `MAX_PASSWORD_LENGTH` bound the work an unauthenticated frame can ask for,
  and `MAX_SESSIONS_PER_ACCOUNT` fixes the device ceiling the host enforces.
- `BackendTarget`: the client-side record (host, port, username, device) that
  every client stores its own copy of, so the clients cannot drift apart. It
  carries no credential; the session token lives in a separate private file.

### Changed

- `REMOTE_FIRST_FRAME_REFUSED` now names `login` as the bootstrap frame, so a
  refused caller is told what to send instead of being pointed at `auth` alone.

### Fixed

- The handshake vector names twelve providers. The daemon's registry gained
  `@ai-sdk/gateway`, but the vector and the test that pins it still listed
  eleven, so the contract document contradicted the implementation.
- The crate docs no longer point at `docs/index.md`, which this repository
  does not contain; they name `README.md`, where the contract rules live.

[Unreleased]: https://github.com/m4rs1l/openbutler-protocol/commits/main
[0.0.3]: https://github.com/m4rs1l/openbutler-protocol/releases/tag/v0.0.3
[0.0.2]: https://github.com/m4rs1l/openbutler-protocol/releases/tag/v0.0.2
[0.0.1]: https://github.com/m4rs1l/openbutler-protocol/releases/tag/v0.0.1
