# Security policy

## Reporting a vulnerability

Report suspected vulnerabilities privately: GitHub's private vulnerability
reporting for this repository when it is enabled (Security → Report a
vulnerability), otherwise through the maintainer's GitHub profile. Do not
open a public issue. Include the affected component, a reproduction, and
the impact you expect; reports are acknowledged, and fixes and disclosure
timing are coordinated from there.

## Scope and trust model

This crate is the wire contract: shapes only, no rules and no decisions.
Security-sensitive behavior lives in the daemon — identity, admission,
session expiry, per-connection pacing, local-only actions — and the
conformance suite here pins the message forms those rules are applied to.
A vulnerability in framing or decoding affects every client, so parser
fixes are treated as contract changes: they land on main, and a wire-level
change bumps the crate's major version.

## Supported versions

Fixes land on the main branch; releases are cut from tagged commits and
each published crate version comes from one of those tags.

## Supply chain

`cargo deny check` runs in CI against `deny.toml` in this repository:
advisories from the rustsec database, an explicit license allow-list, no
version wildcards, and dependency sources pinned to the crates.io registry.
