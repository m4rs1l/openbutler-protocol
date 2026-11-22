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
        r"\\.\pipe\openbutler-cd990f99fa84fe78a5d0c0a1"
    );
    assert_eq!(
        first.data_dir(),
        Path::new(r"C:\Users\demo\AppData\Local\openbutler")
    );

    let second = endpoint_for(Path::new(r"C:\Users\demo\AppData\Local\Temp\ob-proto-vec"));
    assert_eq!(
        second.socket_name(),
        r"\\.\pipe\openbutler-1508ab3e9333a74e44ee8e34"
    );
}

#[cfg(not(windows))]
#[test]
fn derives_the_unix_socket_under_the_data_dir() {
    let resolved = endpoint_for(Path::new("/var/lib/openbutler"));
    assert_eq!(resolved.socket_name(), "/var/lib/openbutler/daemon.sock");
    assert!(matches!(resolved.target(), Endpoint::UnixSocket(_)));
}
