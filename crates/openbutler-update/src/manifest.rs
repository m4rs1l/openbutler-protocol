//! The signed release manifest: the only contract between the umbrella
//! release pipeline and every installer/updater. Asset names, formats and
//! locations are data here; clients never reconstruct them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::UpdateError;

/// The manifest schema this engine understands.
pub const SCHEMA_VERSION: u32 = 1;
/// The product identifier every manifest must name.
pub const PRODUCT: &str = "openbutler";

/// A three-part numeric version (`0.2.6`, or a product date `2026.12.15`).
pub type VersionTriple = (u64, u64, u64);

/// Parses `vX.Y.Z` or `X.Y.Z` into its numeric triple.
pub fn parse_version_triple(tag: &str) -> Option<VersionTriple> {
    let mut parts = tag.trim().trim_start_matches('v').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Compares two version strings as numeric triples. `None` when either side
/// is not a three-part numeric version.
pub fn compare_versions(left: &str, right: &str) -> Option<std::cmp::Ordering> {
    Some(parse_version_triple(left)?.cmp(&parse_version_triple(right)?))
}

/// Archive formats a manifest may declare. Update payloads are `tar.gz` on
/// every platform; install bundles may be platform-native.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveFormat {
    #[serde(rename = "tar.gz")]
    TarGz,
    #[serde(rename = "zip")]
    Zip,
}

impl ArchiveFormat {
    /// The manifest spelling of this format.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TarGz => "tar.gz",
            Self::Zip => "zip",
        }
    }
}

/// One downloadable artifact, exactly as the manifest declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub format: ArchiveFormat,
    /// The exact file to extract, or a directory prefix ending in `/`.
    pub entry: String,
}

/// The minimal per-component update payloads for one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAssets {
    pub daemon: Asset,
    pub cli: Asset,
    pub executor: Asset,
}

impl UpdateAssets {
    /// Every component asset, in transaction order.
    pub fn all(&self) -> [(&'static str, &Asset); 3] {
        [
            ("daemon", &self.daemon),
            ("cli", &self.cli),
            ("executor", &self.executor),
        ]
    }
}

/// One supported platform target. A target exists in a valid manifest only
/// when both the install bundle and every update payload are present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub install: Asset,
    pub update: UpdateAssets,
}

/// The exact component versions one product release installs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Components {
    pub daemon: String,
    pub cli: String,
    pub executor: String,
}

impl Components {
    /// The version of one named component, if the name is known.
    pub fn version_of(&self, component: &str) -> Option<&str> {
        match component {
            "daemon" => Some(&self.daemon),
            "cli" => Some(&self.cli),
            "executor" => Some(&self.executor),
            _ => None,
        }
    }
}

/// The protocol wire range a release was tested against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolRange {
    pub min: String,
    pub max: String,
}

/// The signed umbrella release manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub product: String,
    /// Product version (date form `YYYY.M.D`).
    pub version: String,
    pub channel: String,
    /// RFC 3339 release timestamp, `…Z` form.
    pub released_at: String,
    /// Identifier of the trusted key that signed this manifest.
    pub key_id: String,
    /// Minimum updater engine version that may consume this manifest.
    pub min_updater: String,
    pub protocol: ProtocolRange,
    pub components: Components,
    pub targets: BTreeMap<String, Target>,
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn is_loopback_http(url: &str) -> bool {
    url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost")
        || url.starts_with("http://[::1]")
}

fn validate_url(url: &str) -> Result<(), UpdateError> {
    if url.starts_with("https://") || is_loopback_http(url) {
        Ok(())
    } else {
        Err(UpdateError::Manifest(format!(
            "asset url must be https (loopback http allowed for tests): {url}"
        )))
    }
}

/// An entry path safe to extract: relative, no traversal, no drive prefix.
pub fn validate_entry(entry: &str) -> Result<(), UpdateError> {
    if entry.is_empty() {
        return Err(UpdateError::Manifest("asset entry is empty".to_owned()));
    }
    let bytes = entry.as_bytes();
    if bytes[0] == b'/' || bytes[0] == b'\\' {
        return Err(UpdateError::Manifest(format!(
            "asset entry is absolute: {entry}"
        )));
    }
    if bytes.len() >= 2 && bytes[1] == b':' {
        return Err(UpdateError::Manifest(format!(
            "asset entry carries a drive prefix: {entry}"
        )));
    }
    entry.split('/').try_for_each(|part| {
        if part == ".." || part == "." && entry.len() > 1 {
            Err(UpdateError::Manifest(format!(
                "asset entry escapes its archive: {entry}"
            )))
        } else {
            Ok(())
        }
    })
}

fn validate_asset(asset: &Asset, what: &str) -> Result<(), UpdateError> {
    validate_url(&asset.url).map_err(|error| match error {
        UpdateError::Manifest(message) => UpdateError::Manifest(format!("{what}: {message}")),
        other => other,
    })?;
    if !is_sha256_hex(&asset.sha256) {
        return Err(UpdateError::Manifest(format!(
            "{what}: sha256 is not 64 lowercase hex characters"
        )));
    }
    if asset.size == 0 {
        return Err(UpdateError::Manifest(format!("{what}: size is zero")));
    }
    validate_entry(&asset.entry).map_err(|error| match error {
        UpdateError::Manifest(message) => UpdateError::Manifest(format!("{what}: {message}")),
        other => other,
    })
}

fn valid_timestamp(value: &str) -> bool {
    // RFC 3339 UTC form: YYYY-MM-DDTHH:MM:SSZ (fractional seconds tolerated).
    let digits = |slice: &str| !slice.is_empty() && slice.bytes().all(|b| b.is_ascii_digit());
    if value.len() < 20 || !value.ends_with('Z') {
        return false;
    }
    let date_ok = value.len() >= 10
        && digits(&value[0..4])
        && value.as_bytes().get(4) == Some(&b'-')
        && digits(&value[5..7])
        && value.as_bytes().get(7) == Some(&b'-')
        && digits(&value[8..10]);
    let time_ok = value.len() >= 19
        && value.as_bytes().get(10) == Some(&b'T')
        && digits(&value[11..13])
        && value.as_bytes().get(13) == Some(&b':')
        && digits(&value[14..16])
        && value.as_bytes().get(16) == Some(&b':')
        && digits(&value[17..19]);
    date_ok && time_ok
}

impl Manifest {
    /// Validates the full contract. Called after signature verification;
    /// any failure refuses the manifest whole.
    pub fn validate(&self) -> Result<(), UpdateError> {
        if self.schema != SCHEMA_VERSION {
            return Err(UpdateError::Manifest(format!(
                "schema {} is not supported (this engine reads schema {SCHEMA_VERSION})",
                self.schema
            )));
        }
        if self.product != PRODUCT {
            return Err(UpdateError::Manifest(format!(
                "product {:?} is not {PRODUCT:?}",
                self.product
            )));
        }
        if parse_version_triple(&self.version).is_none() {
            return Err(UpdateError::Manifest(format!(
                "version {:?} is not a three-part version",
                self.version
            )));
        }
        if self.channel != "stable" {
            return Err(UpdateError::Manifest(format!(
                "channel {:?} is not supported",
                self.channel
            )));
        }
        if !valid_timestamp(&self.released_at) {
            return Err(UpdateError::Manifest(format!(
                "released_at {:?} is not an RFC 3339 UTC timestamp",
                self.released_at
            )));
        }
        if self.key_id.is_empty() {
            return Err(UpdateError::Manifest("key_id is empty".to_owned()));
        }
        if parse_version_triple(&self.min_updater).is_none() {
            return Err(UpdateError::Manifest(format!(
                "min_updater {:?} is not a three-part version",
                self.min_updater
            )));
        }
        let (Some(min), Some(max)) = (
            parse_version_triple(&self.protocol.min),
            parse_version_triple(&self.protocol.max),
        ) else {
            return Err(UpdateError::Manifest(
                "protocol range is not a three-part version pair".to_owned(),
            ));
        };
        if min > max {
            return Err(UpdateError::Manifest(
                "protocol range is inverted".to_owned(),
            ));
        }
        for (name, version) in [
            ("daemon", &self.components.daemon),
            ("cli", &self.components.cli),
            ("executor", &self.components.executor),
        ] {
            if parse_version_triple(version).is_none() {
                return Err(UpdateError::Manifest(format!(
                    "component {name} version {version:?} is not a three-part version"
                )));
            }
        }
        if self.targets.is_empty() {
            return Err(UpdateError::Manifest(
                "manifest declares no targets".to_owned(),
            ));
        }
        for (target_id, target) in &self.targets {
            if target_id.is_empty() {
                return Err(UpdateError::Manifest("target id is empty".to_owned()));
            }
            validate_asset(&target.install, &format!("target {target_id} install"))?;
            for (component, asset) in target.update.all() {
                validate_asset(asset, &format!("target {target_id} update {component}"))?;
            }
        }
        Ok(())
    }

    /// The target manifest entry for one platform id, when present.
    pub fn target(&self, target_id: &str) -> Option<&Target> {
        self.targets.get(target_id)
    }

    /// Whether the running protocol version sits inside the tested range.
    pub fn protocol_accepts(&self, running: &str) -> bool {
        let (Some(running), Some(min), Some(max)) = (
            parse_version_triple(running),
            parse_version_triple(&self.protocol.min),
            parse_version_triple(&self.protocol.max),
        ) else {
            return false;
        };
        min <= running && running <= max
    }
}

/// The platform target id of the running binary (`windows-amd64`,
/// `linux-arm64`, `darwin-arm64`, …). Used only to select a manifest entry,
/// never to construct an asset name.
pub fn host_target() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{os}-{arch}")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// A literal fixture manifest: the contract spelled out as data, never
    /// generated by the helpers under test.
    fn fixture() -> Manifest {
        serde_json::from_value(serde_json::json!({
            "schema": 1,
            "product": "openbutler",
            "version": "2026.12.15",
            "channel": "stable",
            "released_at": "2026-12-15T10:30:00Z",
            "key_id": "release-2026-a",
            "min_updater": "0.1.0",
            "protocol": { "min": "0.1.3", "max": "0.2.0" },
            "components": { "daemon": "0.2.6", "cli": "0.0.28", "executor": "0.1.3" },
            "targets": {
                "windows-amd64": {
                    "install": {
                        "url": "https://example.invalid/openbutler-2026.12.15-windows-amd64.zip",
                        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "size": 100,
                        "format": "zip",
                        "entry": "openbutler-2026.12.15-windows-amd64/"
                    },
                    "update": {
                        "daemon": {
                            "url": "https://example.invalid/openbutlerd-0.2.6-windows-amd64-update.tar.gz",
                            "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutlerd.exe"
                        },
                        "cli": {
                            "url": "https://example.invalid/openbutler-0.0.28-windows-amd64-update.tar.gz",
                            "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutler.exe"
                        },
                        "executor": {
                            "url": "https://example.invalid/openbutler-executor-0.1.3-windows-amd64-update.tar.gz",
                            "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
                            "size": 10,
                            "format": "tar.gz",
                            "entry": "openbutler-executor.exe"
                        }
                    }
                }
            }
        }))
        .expect("fixture parses")
    }

    #[test]
    fn a_literal_manifest_validates() {
        fixture()
            .validate()
            .expect("the fixture is a valid manifest");
        let manifest = fixture();
        assert!(manifest.protocol_accepts("0.1.5"));
        assert!(!manifest.protocol_accepts("0.2.1"));
        assert!(!manifest.protocol_accepts("garbage"));
        assert_eq!(manifest.components.version_of("cli"), Some("0.0.28"));
        assert_eq!(manifest.components.version_of("tui"), None);
    }

    #[test]
    fn schema_and_product_are_pinned() {
        let mut manifest = fixture();
        manifest.schema = 2;
        assert!(matches!(manifest.validate(), Err(UpdateError::Manifest(_))));

        let mut manifest = fixture();
        manifest.product = "something-else".to_owned();
        assert!(matches!(manifest.validate(), Err(UpdateError::Manifest(_))));
    }

    #[test]
    fn every_integrity_field_is_enforced() {
        let mut manifest = fixture();
        manifest
            .targets
            .get_mut("windows-amd64")
            .unwrap()
            .update
            .daemon
            .sha256 = "XYZ".to_owned();
        assert!(manifest.validate().is_err(), "a short hash refuses");

        let mut manifest = fixture();
        manifest
            .targets
            .get_mut("windows-amd64")
            .unwrap()
            .update
            .cli
            .size = 0;
        assert!(manifest.validate().is_err(), "a zero size refuses");

        let mut manifest = fixture();
        manifest
            .targets
            .get_mut("windows-amd64")
            .unwrap()
            .install
            .url = "http://example.invalid/bundle.zip".to_owned();
        assert!(
            manifest.validate().is_err(),
            "plain http off-loopback refuses"
        );

        let mut manifest = fixture();
        manifest
            .targets
            .get_mut("windows-amd64")
            .unwrap()
            .update
            .executor
            .entry = "../escape".to_owned();
        assert!(manifest.validate().is_err(), "a traversal entry refuses");
    }

    #[test]
    fn versions_compare_as_triples() {
        assert_eq!(
            compare_versions("2026.12.15", "2026.12.9"),
            Some(std::cmp::Ordering::Greater)
        );
        assert_eq!(
            compare_versions("v0.2.6", "0.2.6"),
            Some(std::cmp::Ordering::Equal)
        );
        assert_eq!(
            compare_versions("0.2.6", "0.2.7"),
            Some(std::cmp::Ordering::Less)
        );
        assert_eq!(compare_versions("0.2", "0.2.0"), None);
        assert_eq!(parse_version_triple("2026.12.15"), Some((2026, 12, 15)));
    }

    #[test]
    fn host_target_is_a_known_spelling() {
        let target = host_target();
        assert!(
            target.contains('-'),
            "a target id names os and arch: {target}"
        );
    }
}
