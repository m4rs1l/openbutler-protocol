//! Manifest and artifact fetching behind a small source trait. HTTP is the
//! production source; the in-memory source serves fixtures and tests. The
//! engine never knows which server stands behind a URL.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::FetchError;
use crate::UpdateError;
use crate::manifest::{Asset, Manifest};
use crate::signature::{TrustedKey, verify_manifest};

/// Default ceiling for a manifest document.
pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
/// Default ceiling for a detached signature document.
pub const MAX_SIGNATURE_BYTES: u64 = 64 * 1024;

/// Fetches bytes by URL. Implementations enforce bounded reads.
pub trait ManifestSource: Send + Sync {
    /// Fetches `url`, refusing any body over `ceiling` bytes.
    fn fetch(
        &self,
        url: &str,
        ceiling: u64,
    ) -> impl std::future::Future<Output = Result<Vec<u8>, FetchError>> + Send;
}

/// Production source: bounded HTTP with a mandatory User-Agent (GitHub's API
/// rejects UA-less requests with 403).
pub struct HttpSource {
    client: reqwest::Client,
    user_agent: String,
}

impl HttpSource {
    /// Builds the HTTP source used by every fetch.
    pub fn new(user_agent: &str) -> Result<Self, UpdateError> {
        let client = crate::http_client(user_agent, Some(std::time::Duration::from_secs(60)))
            .map_err(UpdateError::Signature)?;
        Ok(Self {
            client,
            user_agent: user_agent.to_owned(),
        })
    }
}

impl ManifestSource for HttpSource {
    async fn fetch(&self, url: &str, ceiling: u64) -> Result<Vec<u8>, FetchError> {
        crate::get_bounded(&self.client, url, ceiling, Some(&self.user_agent)).await
    }
}

/// Fixture source: exact URL strings mapped to canned bytes. A missing URL
/// is a 404, so tests prove no other URL was ever requested.
#[derive(Debug, Default)]
pub struct MemorySource {
    files: BTreeMap<String, Vec<u8>>,
}

impl MemorySource {
    /// Builds a fixture source from url→bytes pairs.
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Self {
        Self { files }
    }
}

impl ManifestSource for MemorySource {
    async fn fetch(&self, url: &str, ceiling: u64) -> Result<Vec<u8>, FetchError> {
        let body = self
            .files
            .get(url)
            .cloned()
            .ok_or(FetchError::HttpStatus(404))?;
        if body.len() as u64 > ceiling {
            return Err(FetchError::BodyTooLarge { ceiling });
        }
        Ok(body)
    }
}

/// Fetches and verifies a manifest plus its detached signature.
pub async fn fetch_manifest<S: ManifestSource>(
    source: &S,
    manifest_url: &str,
    signature_url: &str,
    trusted_keys: &[TrustedKey],
) -> Result<Manifest, UpdateError> {
    let manifest_bytes = source.fetch(manifest_url, MAX_MANIFEST_BYTES).await?;
    let signature_bytes = source.fetch(signature_url, MAX_SIGNATURE_BYTES).await?;
    let signature_text = String::from_utf8_lossy(&signature_bytes).into_owned();
    verify_manifest(&manifest_bytes, &signature_text, trusted_keys)
}

/// Fetches one artifact and enforces the size and hash the manifest
/// declares for it, before a single byte is handed back.
pub async fn fetch_verified_artifact<S: ManifestSource>(
    source: &S,
    asset: &Asset,
) -> Result<Vec<u8>, UpdateError> {
    let bytes = source.fetch(&asset.url, asset.size).await?;
    if bytes.len() as u64 != asset.size {
        return Err(UpdateError::Integrity(format!(
            "artifact {} is {} bytes, manifest declares {}",
            asset.url,
            bytes.len(),
            asset.size
        )));
    }
    let actual = crate::sha256_hex(&bytes);
    if actual != asset.sha256 {
        return Err(UpdateError::Integrity(format!(
            "artifact {} hash mismatch (manifest {}, got {actual})",
            asset.url, asset.sha256
        )));
    }
    Ok(bytes)
}

/// The staging layout for one product version under an updates root:
/// `<root>/<version>/staged/<component>/<entry file>`.
pub fn version_staging_dir(updates_root: &std::path::Path, version: &str) -> PathBuf {
    if version.contains('/') || version.contains('\\') || version.contains("..") {
        return updates_root.join("invalid-version");
    }
    updates_root.join(version)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::manifest::ArchiveFormat;
    use ed25519_dalek::{Signer, SigningKey};

    fn signed_fixture() -> (TrustedKey, Vec<u8>, String) {
        let manifest = serde_json::json!({
            "schema": 1,
            "product": "openbutler",
            "version": "2026.12.15",
            "channel": "stable",
            "released_at": "2026-12-15T10:30:00Z",
            "key_id": "release-test",
            "min_updater": "0.1.0",
            "protocol": { "min": "0.1.3", "max": "0.2.0" },
            "components": { "daemon": "0.2.6", "cli": "0.0.28", "executor": "0.1.3" },
            "targets": {
                "windows-amd64": {
                    "install": {
                        "url": "https://example.invalid/bundle.zip",
                        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "size": 100,
                        "format": "zip",
                        "entry": "openbutler-2026.12.15-windows-amd64/"
                    },
                    "update": {
                        "daemon": {
                            "url": "https://example.invalid/d.tar.gz",
                            "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutlerd.exe"
                        },
                        "cli": {
                            "url": "https://example.invalid/c.tar.gz",
                            "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutler.exe"
                        },
                        "executor": {
                            "url": "https://example.invalid/e.tar.gz",
                            "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutler-executor.exe"
                        }
                    }
                }
            }
        });
        let bytes = serde_json::to_vec(&manifest).expect("fixture encodes");
        let signing = SigningKey::from_bytes(&[9u8; 32]);
        let key = TrustedKey {
            key_id: "release-test".to_owned(),
            public_key: signing.verifying_key().to_bytes(),
        };
        let signature: String = signing
            .sign(&bytes)
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        (key, bytes, signature)
    }

    #[tokio::test]
    async fn fetch_manifest_verifies_before_returning() {
        let (key, bytes, signature) = signed_fixture();
        let mut files = BTreeMap::new();
        files.insert("https://example.invalid/manifest.json".to_owned(), bytes);
        files.insert(
            "https://example.invalid/manifest.sig".to_owned(),
            signature.into_bytes(),
        );
        let source = MemorySource::new(files);
        let manifest = fetch_manifest(
            &source,
            "https://example.invalid/manifest.json",
            "https://example.invalid/manifest.sig",
            std::slice::from_ref(&key),
        )
        .await
        .expect("the signed manifest fetches");
        assert_eq!(manifest.version, "2026.12.15");

        let missing = fetch_manifest(
            &source,
            "https://example.invalid/other.json",
            "https://example.invalid/manifest.sig",
            std::slice::from_ref(&key),
        )
        .await
        .expect_err("an unlisted url must 404");
        assert!(matches!(
            missing,
            UpdateError::Fetch(FetchError::HttpStatus(404))
        ));
    }

    #[tokio::test]
    async fn fetch_verified_artifact_enforces_size_and_hash() {
        let payload = b"payload-bytes".to_vec();
        let asset = Asset {
            url: "https://example.invalid/a.bin".to_owned(),
            sha256: crate::sha256_hex(&payload),
            size: payload.len() as u64,
            format: ArchiveFormat::TarGz,
            entry: "a".to_owned(),
        };
        let mut files = BTreeMap::new();
        files.insert(asset.url.clone(), payload.clone());
        let source = MemorySource::new(files);
        let got = fetch_verified_artifact(&source, &asset)
            .await
            .expect("the honest artifact verifies");
        assert_eq!(got, payload);

        let lying = Asset {
            sha256: "0".repeat(64),
            ..asset.clone()
        };
        let error = fetch_verified_artifact(&source, &lying)
            .await
            .expect_err("a hash mismatch must refuse");
        assert!(matches!(error, UpdateError::Integrity(_)), "{error}");

        let short = Asset {
            size: asset.size - 1,
            ..asset.clone()
        };
        let error = fetch_verified_artifact(&source, &short)
            .await
            .expect_err("an over-ceiling body must refuse at transport");
        assert!(
            matches!(error, UpdateError::Fetch(FetchError::BodyTooLarge { .. })),
            "{error}"
        );

        let undersized = Asset {
            size: asset.size + 5,
            ..asset.clone()
        };
        let error = fetch_verified_artifact(&source, &undersized)
            .await
            .expect_err("a body shorter than declared must refuse");
        assert!(matches!(error, UpdateError::Integrity(_)), "{error}");
    }
}
