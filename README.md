# openbutler-protocol

The wire contract between the OpenButler daemon and its clients (CLI,
web, desktop, mobile, third-party). Shapes only: frame encoding, action
envelopes, responses, and the shared session/state types. Every rule,
validation and computation lives in the daemon — this crate never decides
anything, it only defines what the messages look like.

## Contract rules

- Field names and frame layouts are byte-stable: changing them is a
  breaking change for every consumer and needs a version bump.
- `conformance/` holds round-trip vectors; `tests/` proves encode →
  decode identity against them.
- Consumers pin a git revision (pre-release) or a published version
  (stable); the daemon and the CLI build against the same revision.

## Build

```
cargo test
```
