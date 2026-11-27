# Contributing

## The gate

Nothing lands unless the whole gate passes on the exact tree that is pushed:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

CI runs the same sequence on every push (`ci.yml`: lint, tests on Ubuntu and
Windows, a release build). This crate has no release artefacts of its own: it is
pinned by revision.

## Review before it leaves

Every change is read again in full against its objective before it is
committed: the diff itself, the tests that pin it, and the conformance vectors
it moves. A change that has not been reviewed this way is not finished.

## Commits

Conventional Commits, one logical change per commit, written about the change
itself rather than about the conversation that produced it.
