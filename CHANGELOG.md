# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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

### Fixed

- The handshake vector names twelve providers. The daemon's registry gained
  `@ai-sdk/gateway`, but the vector and the test that pins it still listed
  eleven, so the contract document contradicted the implementation.
- The crate docs no longer point at `docs/index.md`, which this repository
  does not contain; they name `README.md`, where the contract rules live.

[Unreleased]: https://github.com/m4rs1l/openbutler-protocol/commits/main
