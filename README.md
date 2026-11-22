# openbutler-protocol

The wire contract between the OpenButler daemon and its clients: frame
encoding, action envelopes, responses, and the shared session/state
types. Shapes only — every rule, validation and computation lives in
the daemon; this crate defines what the messages look like and nothing
else.

## Contract rules

- Field names and frame layouts are byte-stable: changing them is a
  breaking change for every consumer and needs a version bump.
- `conformance/` holds round-trip vectors; `tests/` proves encode →
  decode identity against them.
- Consumers pin a git revision while the wire is moving; published
  versions come with the stable release line.

## Layout

- `src/` — envelope, framing, and the session/runtime/ledger types.
- `conformance/` — the wire vectors the tests decode and re-encode.
- `tests/` — conformance and action-payload suites.

## Build

```
cargo test
```
