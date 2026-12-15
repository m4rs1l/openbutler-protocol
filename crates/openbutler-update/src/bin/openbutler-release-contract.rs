//! Release pipeline tooling for the signed manifest contract.
//!
//! Subcommands:
//! - `pubkey --seed-hex <hex>` — print the public key for a seed. Seeds are
//!   generated outside the tool (`openssl rand -hex 32`) and held as a CI
//!   secret; the seed never leaves the release environment.
//! - `sign --seed-hex <hex> --input <manifest> --output <sig>` — write the
//!   detached Ed25519 signature (128 hex chars) over the exact manifest
//!   bytes. The seed never leaves the release environment.
//! - `check --manifest <file> --signature <file> --pubkey <key_id>:<hex>
//!   [--pubkey …] --dir <assets>` — verify the signature, validate the
//!   manifest, then assert every target's install and update assets exist
//!   in `--dir` with matching size and SHA-256 and containing the declared
//!   entry. Any failure exits non-zero; a draft release must not publish.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ed25519_dalek::{Signer, SigningKey};
use openbutler_update::manifest::{ArchiveFormat, Manifest};
use openbutler_update::signature::{TrustedKey, verify_manifest};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(message) => {
            if !message.is_empty() {
                println!("{message}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("release-contract: {message}");
            ExitCode::FAILURE
        }
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Result<&'a str, String> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
        .ok_or_else(|| format!("missing {name} <value>"))
}

fn flags<'a>(args: &'a [String], name: &str) -> Vec<&'a str> {
    args.windows(2)
        .filter(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
        .collect()
}

fn signing_key(seed_hex: &str) -> Result<SigningKey, String> {
    let bytes = (0..seed_hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(seed_hex.get(index..index + 2).unwrap_or(""), 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| "seed is not hex".to_owned())?;
    let seed: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "seed must be 32 bytes (64 hex characters)".to_owned())?;
    Ok(SigningKey::from_bytes(&seed))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn run(args: &[String]) -> Result<String, String> {
    let Some(command) = args.first().map(String::as_str) else {
        return Err("usage: pubkey --seed-hex H | sign --seed-hex H --input F --output F | check --manifest F --signature F --pubkey ID:HEX --dir D".to_owned());
    };
    match command {
        "pubkey" => {
            let seed = flag(args, "--seed-hex")?;
            let key = signing_key(seed)?;
            Ok(hex(&key.verifying_key().to_bytes()))
        }
        "sign" => {
            let seed = flag(args, "--seed-hex")?;
            let input = flag(args, "--input")?;
            let output = flag(args, "--output")?;
            let key = signing_key(seed)?;
            let bytes =
                std::fs::read(input).map_err(|error| format!("cannot read {input}: {error}"))?;
            let signature = hex(&key.sign(&bytes).to_bytes());
            std::fs::write(output, format!("{signature}\n"))
                .map_err(|error| format!("cannot write {output}: {error}"))?;
            Ok(format!("signed {input} -> {output}"))
        }
        "check" => check(args),
        other => Err(format!("unknown subcommand {other:?}")),
    }
}

fn trusted_keys(args: &[String]) -> Result<Vec<TrustedKey>, String> {
    let specs = flags(args, "--pubkey");
    if specs.is_empty() {
        return Err("check requires at least one --pubkey <key_id>:<hex>".to_owned());
    }
    specs
        .iter()
        .map(|spec| {
            let (key_id, public_hex) = spec
                .split_once(':')
                .ok_or_else(|| format!("pubkey {spec:?} is not <key_id>:<hex>"))?;
            TrustedKey::from_hex(key_id, public_hex).map_err(|error| error.to_string())
        })
        .collect()
}

fn check(args: &[String]) -> Result<String, String> {
    let manifest_path = flag(args, "--manifest")?;
    let signature_path = flag(args, "--signature")?;
    let dir = PathBuf::from(flag(args, "--dir")?);
    let keys = trusted_keys(args)?;
    let manifest_bytes = std::fs::read(manifest_path)
        .map_err(|error| format!("cannot read {manifest_path}: {error}"))?;
    let signature_text = std::fs::read_to_string(signature_path)
        .map_err(|error| format!("cannot read {signature_path}: {error}"))?;
    let manifest: Manifest = verify_manifest(&manifest_bytes, &signature_text, &keys)
        .map_err(|error| error.to_string())?;
    let mut checked = 0usize;
    for (target_id, target) in &manifest.targets {
        check_asset(&dir, &target.install, &format!("{target_id} install"))?;
        checked += 1;
        for (component, asset) in target.update.all() {
            check_asset(&dir, asset, &format!("{target_id} update {component}"))?;
            checked += 1;
        }
    }
    Ok(format!(
        "contract ok: {} targets, {checked} assets verified for {}",
        manifest.targets.len(),
        manifest.version
    ))
}

fn check_asset(dir: &Path, asset: &openbutler_update::Asset, what: &str) -> Result<(), String> {
    let name = asset
        .url
        .rsplit('/')
        .next()
        .ok_or_else(|| format!("{what}: url has no file name"))?;
    let path = dir.join(name);
    if !path.is_file() {
        return Err(format!("{what}: missing asset {name} in {}", dir.display()));
    }
    let bytes =
        std::fs::read(&path).map_err(|error| format!("{what}: cannot read $name: {error}"))?;
    if bytes.len() as u64 != asset.size {
        return Err(format!(
            "{what}: {name} is {} bytes, manifest declares {}",
            bytes.len(),
            asset.size
        ));
    }
    let actual = openbutler_update::sha256_hex(&bytes);
    if actual != asset.sha256 {
        return Err(format!(
            "{what}: {name} hash mismatch (manifest {}, got {actual})",
            asset.sha256
        ));
    }
    if !contains_entry(&bytes, asset.format, &asset.entry) {
        return Err(format!(
            "{what}: {name} does not contain the declared entry {:?}",
            asset.entry
        ));
    }
    Ok(())
}

fn contains_entry(bytes: &[u8], format: ArchiveFormat, entry: &str) -> bool {
    match format {
        ArchiveFormat::TarGz => {
            let decoder = flate2::read::GzDecoder::new(bytes);
            let mut archive = tar::Archive::new(decoder);
            let Ok(entries) = archive.entries() else {
                return false;
            };
            let is_dir = entry.ends_with('/');
            entries.filter_map(Result::ok).any(|member| {
                let path = member
                    .path()
                    .map(|p| p.to_string_lossy().replace('\\', "/"));
                let Ok(path) = path else { return false };
                if is_dir {
                    path.starts_with(entry) && path.len() > entry.len()
                } else {
                    path == entry || path.strip_prefix("./").is_some_and(|rest| rest == entry)
                }
            })
        }
        ArchiveFormat::Zip => {
            let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else {
                return false;
            };
            let is_dir = entry.ends_with('/');
            (0..archive.len()).any(|index| {
                let Ok(member) = archive.by_index(index) else {
                    return false;
                };
                let Ok(name) = member.name() else {
                    return false;
                };
                let path = name.replace('\\', "/");
                if is_dir {
                    path.starts_with(entry) && path.len() > entry.len()
                } else {
                    path == entry
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn tar_gz(entry: &str, data: &[u8]) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, entry, data)
            .expect("tar entry");
        builder.finish().expect("tar finish");
        builder
            .into_inner()
            .expect("tar bytes")
            .finish()
            .expect("gz finish")
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ob-contract-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn sign_then_check_roundtrips_and_tamper_refuses() {
        let dir = temp_dir("roundtrip");
        let payload = tar_gz("openbutlerd", b"daemon-bytes");
        let digest = openbutler_update::sha256_hex(&payload);
        let install_payload = tar_gz("bundle/openbutlerd", b"daemon-bytes");
        let install_digest = openbutler_update::sha256_hex(&install_payload);
        for (name, bytes) in [
            ("openbutlerd-0.2.6-linux-amd64-update.tar.gz", &payload),
            ("openbutler-0.0.28-linux-amd64-update.tar.gz", &payload),
            (
                "openbutler-executor-0.1.3-linux-amd64-update.tar.gz",
                &payload,
            ),
            ("openbutler-2026.12.15-linux-amd64.tar.gz", &install_payload),
        ] {
            std::fs::write(dir.join(name), bytes).expect("fixture asset");
        }
        let asset = |name: &str, size: usize, digest: &str, entry: &str| {
            serde_json::json!({
                "url": format!("https://example.invalid/{name}"),
                "sha256": digest,
                "size": size,
                "format": "tar.gz",
                "entry": entry,
            })
        };
        let manifest = serde_json::json!({
            "schema": 1,
            "product": "openbutler",
            "version": "2026.12.15",
            "channel": "stable",
            "released_at": "2026-12-15T10:30:00Z",
            "key_id": "release-test",
            "min_updater": "0.1.0",
            "protocol": { "min": "0.1.3", "max": "0.1.3" },
            "components": { "daemon": "0.2.6", "cli": "0.0.28", "executor": "0.1.3" },
            "targets": {
                "linux-amd64": {
                    "install": asset(
                        "openbutler-2026.12.15-linux-amd64.tar.gz",
                        install_payload.len(),
                        &install_digest,
                        "bundle/",
                    ),
                    "update": {
                        "daemon": asset("openbutlerd-0.2.6-linux-amd64-update.tar.gz", payload.len(), &digest, "openbutlerd"),
                        "cli": asset("openbutler-0.0.28-linux-amd64-update.tar.gz", payload.len(), &digest, "openbutlerd"),
                        "executor": asset("openbutler-executor-0.1.3-linux-amd64-update.tar.gz", payload.len(), &digest, "openbutlerd"),
                    }
                }
            }
        });
        let manifest_bytes = serde_json::to_vec(&manifest).expect("manifest encodes");
        let manifest_path = dir.join("release-manifest.json");
        std::fs::write(&manifest_path, &manifest_bytes).expect("manifest fixture");
        let signature = SigningKey::from_bytes(&[7u8; 32]).sign(&manifest_bytes);
        let sig_path = dir.join("release-manifest.sig");
        std::fs::write(&sig_path, format!("{}\n", hex(&signature.to_bytes())))
            .expect("sig fixture");
        let pubkey = hex(&SigningKey::from_bytes(&[7u8; 32])
            .verifying_key()
            .to_bytes());

        let ok = run(&[
            "check".to_owned(),
            "--manifest".to_owned(),
            manifest_path.to_string_lossy().into_owned(),
            "--signature".to_owned(),
            sig_path.to_string_lossy().into_owned(),
            "--pubkey".to_owned(),
            format!("release-test:{pubkey}"),
            "--dir".to_owned(),
            dir.to_string_lossy().into_owned(),
        ])
        .expect("the contract checks");
        assert!(ok.contains("contract ok"), "{ok}");

        // Tamper one asset byte: the contract must refuse.
        let asset_path = dir.join("openbutlerd-0.2.6-linux-amd64-update.tar.gz");
        let mut bytes = std::fs::read(&asset_path).expect("asset reads");
        bytes[0] ^= 0xff;
        std::fs::write(&asset_path, &bytes).expect("asset tampered");
        let refusal = run(&[
            "check".to_owned(),
            "--manifest".to_owned(),
            manifest_path.to_string_lossy().into_owned(),
            "--signature".to_owned(),
            sig_path.to_string_lossy().into_owned(),
            "--pubkey".to_owned(),
            format!("release-test:{pubkey}"),
            "--dir".to_owned(),
            dir.to_string_lossy().into_owned(),
        ])
        .expect_err("a tampered asset must refuse the contract");
        assert!(refusal.contains("hash mismatch"), "{refusal}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
