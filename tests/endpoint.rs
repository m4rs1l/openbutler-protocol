//! Endpoint derivation — the recorded vectors, computed once from the
//! sha256 rule and pinned so both sides keep deriving the same name.

use std::path::Path;

#[cfg(not(windows))]
use openbutler_protocol::endpoint::Endpoint;
use openbutler_protocol::endpoint::endpoint_for;

#[cfg(windows)]
#[test]
fn derives_the_recorded_pipe_names() {
    // sha256(lowercased data dir)[..12] — vectors computed 2026-11-22.
    let first = endpoint_for(Path::new(r"C:\Users\demo\AppData\Local\openbutler"));
    assert_eq!(
        first.socket_name(),
        r"\\.\pipe\openbutlerd-cd990f99fa84fe78a5d0c0a1"
    );
    assert_eq!(
        first.data_dir(),
        Path::new(r"C:\Users\demo\AppData\Local\openbutler")
    );

    let second = endpoint_for(Path::new(r"C:\Users\demo\AppData\Local\Temp\ob-proto-vec"));
    assert_eq!(
        second.socket_name(),
        r"\\.\pipe\openbutlerd-1508ab3e9333a74e44ee8e34"
    );
}

#[cfg(not(windows))]
#[test]
fn derives_the_unix_socket_under_the_data_dir() {
    let resolved = endpoint_for(Path::new("/var/lib/openbutler"));
    assert_eq!(resolved.socket_name(), "/var/lib/openbutler/daemon.sock");
    assert!(matches!(resolved.target(), Endpoint::UnixSocket(_)));
}

/// The namespace is the product's, never the directory's. A foreign data
/// directory - legacy's own, a stale env, a moved install - still derives
/// an `openbutlerd-` door, so a legacy daemon listening on `openbutler-`
/// can never be reached by dialing this name. This is the pin for the
/// 2026-12-17 incident: a stale `OPENBUTLER_DATA_DIR` pointed at the
/// legacy directory and the old prefix reached legacy's pipe.
#[cfg(windows)]
#[test]
fn even_a_foreign_data_dir_stays_in_our_namespace() {
    let foreign = endpoint_for(Path::new(r"C:\Users\demo\AppData\Local\openbutler"));
    let name = foreign.socket_name();
    assert!(
        name.starts_with(r"\\.\pipe\openbutlerd-"),
        "our namespace, whatever the directory: {name}"
    );
    assert!(
        !name.starts_with(r"\\.\pipe\openbutler-"),
        "the legacy namespace is never derived: {name}"
    );
}
