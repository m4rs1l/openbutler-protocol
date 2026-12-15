//! The product update engine: signed release manifest, bounded fetching,
//! artifact verification, safe archive extraction and one journaled apply
//! transaction across daemon, cli and executor with rollback.
//!
//! The engine is transport-agnostic and policy-free. It knows no GitHub
//! URLs, no asset-name conventions and no install paths: the signed
//! manifest declares every target, format, entry and hash, and the caller
//! owns lifecycle (service stop/start, health checks) plus the decision to
//! apply. Transport and integrity mechanics live here exactly once, so a
//! fix (like the User-Agent rule) cannot land in one binary and miss in
//! another.
//!
//! The legacy GitHub-release helpers at the bottom of this file remain only
//! until the daemon/executor migrate to the manifest engine; the new
//! [`manifest`] surface is the contract.

pub mod archive;
pub mod error;
pub mod journal;
pub mod manifest;
pub mod plan;
pub mod signature;
pub mod source;
pub mod transaction;

pub use archive::extract_declared;
pub use error::UpdateError;
pub use journal::{ComponentJournal, Journal, Phase};
pub use manifest::{
    ArchiveFormat, Asset, Components, Manifest, ProtocolRange, Target, UpdateAssets,
    compare_versions, host_target, parse_version_triple,
};
pub use plan::{InstallState, PlanDecision, PlanRefusal, UpdatePlan, plan};
pub use signature::{TrustedKey, verify_manifest};
pub use source::{
    HttpSource, ManifestSource, MemorySource, fetch_manifest, fetch_verified_artifact,
    version_staging_dir,
};
pub use transaction::{
    ApplyOutcome, ComponentDestinations, Lifecycle, StagedSet, execute, fetch_and_stage,
    journal_for, recover,
};

use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Why a bounded fetch refused, in transport terms.
#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    /// The request never completed (connect, TLS, read).
    Transport(String),
    /// The server answered a non-success status.
    HttpStatus(u16),
    /// A declared content length already over the ceiling.
    DeclaredTooLarge { declared: u64, ceiling: u64 },
    /// The streamed body crossed the ceiling.
    BodyTooLarge { ceiling: u64 },
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, format: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Transport(message) => format.write_str(message),
            FetchError::HttpStatus(status) => write!(format, "HTTP {status}"),
            FetchError::DeclaredTooLarge { declared, .. } => {
                write!(format, "declared length {declared} over the ceiling")
            }
            FetchError::BodyTooLarge { .. } => format.write_str("body over the ceiling"),
        }
    }
}

impl std::error::Error for FetchError {}

/// Builds the HTTP client every update fetch rides on. The
/// User-Agent is structural, not optional garnish: GitHub's API
/// rejects UA-less requests with 403, and a bare `Client::new()`
/// sends none.
pub fn http_client(user_agent: &str, timeout: Option<Duration>) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder().user_agent(user_agent);
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder
        .build()
        .map_err(|error| format!("cannot build the HTTP client: {error}"))
}

/// GET `url` through `client`, refusing any body over `ceiling`
/// bytes. The ceiling is enforced twice: a declared
/// `content-length` over the limit refuses before any body
/// arrives, and a chunked response is cut while it streams.
pub async fn get_bounded(
    client: &reqwest::Client,
    url: &str,
    ceiling: u64,
    user_agent: Option<&str>,
) -> Result<Vec<u8>, FetchError> {
    let mut request = client.get(url);
    if let Some(user_agent) = user_agent {
        request = request.header(reqwest::header::USER_AGENT, user_agent);
    }
    let mut response = request
        .send()
        .await
        .map_err(|error| FetchError::Transport(error.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(FetchError::HttpStatus(status.as_u16()));
    }
    if let Some(declared) = response.content_length()
        && declared > ceiling
    {
        return Err(FetchError::DeclaredTooLarge { declared, ceiling });
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| FetchError::Transport(error.to_string()))?
    {
        if body.len() as u64 + chunk.len() as u64 > ceiling {
            return Err(FetchError::BodyTooLarge { ceiling });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// A GitHub release index, as far as an update check reads it.
#[derive(Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// The latest-release URL for an `api_base` ROOT (production GitHub
/// or a loopback test server).
pub fn release_index_url(api_base: &str) -> String {
    format!("{}/releases/latest", api_base.trim_end_matches('/'))
}

/// Reads the latest release at `api_base` through a bounded fetch.
pub async fn latest_release(
    client: &reqwest::Client,
    api_base: &str,
    user_agent: Option<&str>,
    ceiling: u64,
) -> Result<Release, FetchError> {
    let body = get_bounded(client, &release_index_url(api_base), ceiling, user_agent).await?;
    serde_json::from_slice(&body)
        .map_err(|error| FetchError::Transport(format!("release index: {error}")))
}

/// The latest release's tag (`vX.Y.Z`) at `api_base`.
pub async fn latest_tag(
    client: &reqwest::Client,
    api_base: &str,
    user_agent: Option<&str>,
    ceiling: u64,
) -> Result<String, FetchError> {
    Ok(latest_release(client, api_base, user_agent, ceiling)
        .await?
        .tag_name)
}

/// `(major, minor, patch)` from a tag like `v0.0.13`.
pub fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.trim().trim_start_matches('v').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// The release asset name for one binary prefix and version:
/// `<prefix>-<version>-<os>-<arch>.tar.gz`, with the release
/// workflows' spellings (`darwin`, `amd64`, `arm64`).
pub fn platform_asset_name(prefix: &str, version: &str) -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{prefix}-{version}-{os}-{arch}.tar.gz")
}

/// The `SHA256SUMS` line for `file`: `<hex>  <file>`, lowercased.
pub fn expected_digest(sums: &[u8], file: &str) -> Option<String> {
    let text = std::str::from_utf8(sums).ok()?;
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .find(|parts| parts.len() >= 2 && parts[1] == file)
        .map(|parts| parts[0].to_ascii_lowercase())
}

/// The lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Verifies `bytes` against the `SHA256SUMS` body for `file`.
pub fn verify_digest(bytes: &[u8], sums: &[u8], file: &str) -> Result<(), String> {
    let expected =
        expected_digest(sums, file).ok_or_else(|| format!("SHA256SUMS does not list {file}."))?;
    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(format!(
            "checksum mismatch for {file} (expected {expected}, got {actual})."
        ));
    }
    Ok(())
}

/// Fetches `asset_name` and its `SHA256SUMS` from a release
/// download base (no trailing slash needed), refusing before a
/// byte is handed back on any mismatch.
pub async fn fetch_verified(
    client: &reqwest::Client,
    base_url: &str,
    asset_name: &str,
    ceiling: u64,
    user_agent: Option<&str>,
) -> Result<Vec<u8>, String> {
    let base = base_url.trim_end_matches('/');
    let sums = get_bounded(client, &format!("{base}/SHA256SUMS"), ceiling, user_agent)
        .await
        .map_err(|error| format!("could not fetch SHA256SUMS: {error}"))?;
    let bytes = get_bounded(client, &format!("{base}/{asset_name}"), ceiling, user_agent)
        .await
        .map_err(|error| format!("could not fetch {asset_name}: {error}"))?;
    verify_digest(&bytes, &sums, asset_name)?;
    Ok(bytes)
}

/// Give a freshly written binary the execute bit. `fs::write` and
/// `fs::copy` carry no execute permission on unix, and spawning
/// such a file fails with EPERM.
pub fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("executable bit on {}: {error}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Swap a staged binary into place, keeping the previous build
/// beside it as `.old` and returning that backup path. The running
/// binary is renamed aside first (the Windows answer to a locked
/// executable), the staged build is copied in, and any failure
/// rolls the previous build back into place.
pub fn swap_binary(exe: &Path, staged: &Path) -> Result<std::path::PathBuf, String> {
    let backup = exe.with_extension("old");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(exe, &backup)
        .map_err(|error| format!("Could not keep the previous build: {error}"))?;
    if let Err(error) = std::fs::copy(staged, exe) {
        let _ = std::fs::rename(&backup, exe);
        return Err(format!("Could not install the staged build: {error}"));
    }
    if let Err(error) = make_executable(exe) {
        let _ = std::fs::rename(&backup, exe);
        return Err(error);
    }
    Ok(backup)
}

/// Restores a backup from [`swap_binary`] over whatever sits at `exe`.
pub fn restore_binary(exe: &Path, backup: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(exe);
    std::fs::rename(backup, exe).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use std::io::{Read, Write};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Serves one canned HTTP response and captures the request head
    /// (method line + headers) the client sent.
    async fn serve_once(response: Vec<u8>) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("bound address");
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut head = vec![0u8; 8192];
            let mut request = String::new();
            loop {
                let read = socket.read(&mut head).await.expect("read request");
                if read == 0 {
                    break;
                }
                request.push_str(&String::from_utf8_lossy(&head[..read]));
                if request.contains("\r\n\r\n") {
                    break;
                }
            }
            socket.write_all(&response).await.expect("write response");
            request
        });
        (format!("http://{addr}/"), server)
    }

    /// Serves a small file map over loopback HTTP until dropped.
    fn serve_files(files: std::collections::HashMap<String, Vec<u8>>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let port = listener.local_addr().expect("addr").port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = [0u8; 4096];
                let read = stream.read(&mut request).unwrap_or(0);
                let text = String::from_utf8_lossy(&request[..read]);
                let path = text
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/')
                    .to_owned();
                let body = files.get(&path).cloned().unwrap_or_default();
                let status = if files.contains_key(&path) {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    #[tokio::test]
    async fn user_agent_rides_the_bounded_fetch() {
        // The 403 root cause, pinned: the declared UA must be on the wire.
        let (url, server) = serve_once(
            b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\nhello".to_vec(),
        )
        .await;
        let body = get_bounded(
            &reqwest::Client::new(),
            &url,
            1024,
            Some("openbutler-update/test"),
        )
        .await
        .expect("the bounded fetch succeeds");
        assert_eq!(body, b"hello");
        let request = server.await.expect("the server task");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("user-agent: openbutler-update/test"),
            "the declared user agent rides the request: {request}"
        );
    }

    #[tokio::test]
    async fn a_non_success_status_is_named() {
        let (url, server) = serve_once(
            b"HTTP/1.1 503 Nope\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_vec(),
        )
        .await;
        let error = get_bounded(&reqwest::Client::new(), &url, 1024, None)
            .await
            .expect_err("a 503 must refuse");
        assert_eq!(error, FetchError::HttpStatus(503));
        assert_eq!(error.to_string(), "HTTP 503");
        let _ = server.await;
    }

    #[tokio::test]
    async fn a_declared_length_over_the_ceiling_refuses_before_the_body() {
        let (url, server) = serve_once(
            b"HTTP/1.1 200 OK\r\ncontent-length: 999999\r\nconnection: close\r\n\r\n".to_vec(),
        )
        .await;
        let error = get_bounded(&reqwest::Client::new(), &url, 1024, None)
            .await
            .expect_err("a declared over-ceiling length must refuse");
        assert_eq!(
            error,
            FetchError::DeclaredTooLarge {
                declared: 999_999,
                ceiling: 1024,
            }
        );
        let _ = server.await;
    }

    #[tokio::test]
    async fn a_chunked_body_is_cut_at_the_ceiling() {
        let (url, server) = serve_once(
            b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n6\r\n123456\r\n6\r\n123456\r\n0\r\n\r\n"
                .to_vec(),
        )
        .await;
        let error = get_bounded(&reqwest::Client::new(), &url, 10, None)
            .await
            .expect_err("a streamed body over the ceiling must refuse");
        assert_eq!(error, FetchError::BodyTooLarge { ceiling: 10 });
        let _ = server.await;
    }

    #[tokio::test]
    async fn latest_release_resolves_the_tag_and_assets() {
        let mut files = std::collections::HashMap::new();
        files.insert(
            "releases/latest".to_owned(),
            br#"{"tag_name":"v9.9.9","assets":[{"name":"a.tar.gz","browser_download_url":"http://x/a.tar.gz"}]}"#
                .to_vec(),
        );
        let base = serve_files(files);
        let client =
            http_client("openbutler-update/test", Some(Duration::from_secs(5))).expect("client");
        let release = latest_release(&client, &base, Some("openbutler-update/test"), 1024)
            .await
            .expect("the index resolves");
        assert_eq!(release.tag_name, "v9.9.9");
        assert_eq!(release.assets[0].name, "a.tar.gz");
        assert_eq!(
            latest_tag(&client, &base, Some("openbutler-update/test"), 1024)
                .await
                .expect("the tag resolves"),
            "v9.9.9"
        );
    }

    #[tokio::test]
    async fn fetch_verified_returns_bytes_only_on_digest_match() {
        let asset = b"payload-bytes".to_vec();
        let mut files = std::collections::HashMap::new();
        files.insert(
            "SHA256SUMS".to_owned(),
            format!("{}  a.tar.gz\n", sha256_hex(&asset)).into_bytes(),
        );
        files.insert("a.tar.gz".to_owned(), asset.clone());
        let base = serve_files(files);
        let client = reqwest::Client::new();
        let got = fetch_verified(&client, &base, "a.tar.gz", 1024, None)
            .await
            .expect("the verified fetch succeeds");
        assert_eq!(got, asset);
    }

    #[tokio::test]
    async fn fetch_verified_refuses_a_digest_mismatch() {
        let mut files = std::collections::HashMap::new();
        files.insert("a.tar.gz".to_owned(), b"payload".to_vec());
        files.insert(
            "SHA256SUMS".to_owned(),
            format!("{}  a.tar.gz\n", "0".repeat(64)).into_bytes(),
        );
        let base = serve_files(files);
        let error = fetch_verified(&reqwest::Client::new(), &base, "a.tar.gz", 1024, None)
            .await
            .expect_err("a mismatch refuses");
        assert!(error.contains("checksum mismatch"), "{error}");
    }

    #[test]
    fn versions_parse_and_assets_name_by_platform_conventions() {
        assert_eq!(parse_version("v0.2.6"), Some((0, 2, 6)));
        assert_eq!(parse_version("0.2.6"), Some((0, 2, 6)));
        assert_eq!(parse_version("v1"), None);
        let name = platform_asset_name("openbutlerd", "0.2.6");
        assert!(name.starts_with("openbutlerd-0.2.6-"), "{name}");
        assert!(name.ends_with(".tar.gz"), "{name}");
        #[cfg(target_os = "macos")]
        assert!(name.contains("-darwin-"), "{name}");
        #[cfg(target_arch = "aarch64")]
        assert!(name.contains("-arm64"), "{name}");
        #[cfg(target_arch = "x86_64")]
        assert!(name.contains("-amd64"), "{name}");
    }

    #[test]
    fn digests_match_the_published_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let sums = format!("{}  a.tar.gz\n", sha256_hex(b"abc")).into_bytes();
        assert_eq!(expected_digest(&sums, "a.tar.gz"), Some(sha256_hex(b"abc")));
        assert_eq!(expected_digest(&sums, "missing"), None);
        assert!(verify_digest(b"abc", &sums, "a.tar.gz").is_ok());
        assert!(verify_digest(b"abd", &sums, "a.tar.gz").is_err());
    }

    #[test]
    fn swap_installs_the_staged_bytes_and_keeps_the_previous_build() {
        let dir = std::env::temp_dir().join(format!("ob-update-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let exe = dir.join("openbutlerd");
        let staged = dir.join("staged");
        std::fs::write(&exe, b"the-old-build").expect("exe fixture");
        std::fs::write(&staged, b"the-new-build").expect("staged fixture");

        let backup = swap_binary(&exe, &staged).expect("the swap succeeds");
        assert_eq!(std::fs::read(&exe).expect("exe reads"), b"the-new-build");
        assert_eq!(
            std::fs::read(&backup).expect("backup reads"),
            b"the-old-build"
        );

        restore_binary(&exe, &backup).expect("restore succeeds");
        assert_eq!(std::fs::read(&exe).expect("exe reads"), b"the-old-build");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
