#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The log actions in the catalog: exposure and authority per entry.
//!
//! These pins fail until `logs.query` and `logs.set-level` exist in the
//! action catalog — the log system's query surface is part of the contract.

use openbutler_protocol::{Exposure, find};

#[test]
fn logs_query_reads_the_daemons_own_log_over_any_authenticated_connection() {
    let action = find("logs.query").expect("logs.query must be catalogued");
    assert_eq!(action.exposure, Exposure::Remote);
    assert!(!action.mutates, "a query changes nothing");
    assert!(action.view_only, "a read-only view may read the log");
    assert!(!action.streams, "one request, one answer");
}

#[test]
fn logs_set_level_mutates_runtime_state_and_is_not_view_only() {
    let action = find("logs.set-level").expect("logs.set-level must be catalogued");
    assert_eq!(action.exposure, Exposure::Remote);
    assert!(action.mutates, "it changes the runtime level");
    assert!(!action.view_only, "a read-only view may not change levels");
    assert!(!action.streams);
}

#[test]
fn logs_tail_stays_local_and_read_only() {
    let action = find("logs.tail").expect("logs.tail must stay catalogued");
    assert_eq!(action.exposure, Exposure::Local);
    assert!(!action.mutates);
}

#[test]
fn audit_query_reads_the_chain_over_any_authenticated_connection() {
    let action = find("audit.query").expect("audit.query must be catalogued");
    assert_eq!(action.exposure, Exposure::Remote);
    assert!(!action.mutates, "reading the chain changes nothing");
    assert!(action.view_only, "a read-only view may read the audit log");
    assert!(!action.streams, "one request, one answer");
}
