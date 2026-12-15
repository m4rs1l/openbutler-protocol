//! Detached Ed25519 signature verification for the release manifest.
//!
//! The trust anchor is an embedded public key, never the transport. The
//! signature file is the 64-byte signature as 128 lowercase hex characters
//! (surrounding whitespace ignored). Verification runs over the exact
//! manifest bytes before the manifest is fully deserialized and validated.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};

use crate::UpdateError;
use crate::manifest::Manifest;

/// One trusted release signing key, embedded in the binary at build time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub key_id: String,
    pub public_key: [u8; 32],
}

impl TrustedKey {
    /// Builds a trusted key from its hex public key (`compile_error`
    /// territory in const context; this is the runtime constructor callers
    /// and tests use).
    pub fn from_hex(key_id: &str, public_key_hex: &str) -> Result<Self, UpdateError> {
        let bytes = decode_hex(public_key_hex.trim()).ok_or_else(|| {
            UpdateError::Signature(format!("trusted key {key_id} is not 32-byte hex"))
        })?;
        let public_key: [u8; 32] = bytes
            .try_into()
            .map_err(|_| UpdateError::Signature(format!("trusted key {key_id} is not 32 bytes")))?;
        Ok(Self {
            key_id: key_id.to_owned(),
            public_key,
        })
    }
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let hi = char::from(bytes[index]).to_digit(16)?;
        let lo = char::from(bytes[index + 1]).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
        index += 2;
    }
    Some(out)
}

/// Verifies `signature_hex` over `manifest_bytes` under a trusted key, then
/// parses and validates the manifest. The manifest's `key_id` must name the
/// key that produced a valid signature.
pub fn verify_manifest(
    manifest_bytes: &[u8],
    signature_hex: &str,
    trusted_keys: &[TrustedKey],
) -> Result<Manifest, UpdateError> {
    if trusted_keys.is_empty() {
        return Err(UpdateError::Signature(
            "no trusted release keys are configured".to_owned(),
        ));
    }
    let signature_bytes = decode_hex(signature_hex.trim())
        .ok_or_else(|| UpdateError::Signature("signature is not hex".to_owned()))?;
    let signature_array: [u8; 64] = signature_bytes
        .try_into()
        .map_err(|_| UpdateError::Signature("signature is not 64 bytes".to_owned()))?;
    let signature = Signature::from_bytes(&signature_array);

    // The key id is read from the untrusted envelope only to narrow the
    // candidate keys; trust comes from the signature check itself.
    let declared_key_id = serde_json::from_slice::<serde_json::Value>(manifest_bytes)
        .ok()
        .and_then(|value| {
            value
                .get("key_id")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });

    let candidates: Vec<&TrustedKey> = match &declared_key_id {
        Some(key_id) => trusted_keys
            .iter()
            .filter(|key| &key.key_id == key_id)
            .collect(),
        None => trusted_keys.iter().collect(),
    };
    if candidates.is_empty() {
        return Err(UpdateError::Signature(format!(
            "manifest key_id {:?} is not trusted",
            declared_key_id
        )));
    }

    let signing_key = candidates
        .iter()
        .find(|key| {
            VerifyingKey::from_bytes(&key.public_key)
                .map(|verifier| verifier.verify(manifest_bytes, &signature).is_ok())
                .unwrap_or(false)
        })
        .ok_or_else(|| {
            UpdateError::Signature("signature does not verify under any trusted key".to_owned())
        })?;

    let manifest: Manifest = serde_json::from_slice(manifest_bytes)
        .map_err(|error| UpdateError::Manifest(format!("manifest does not parse: {error}")))?;
    if manifest.key_id != signing_key.key_id {
        return Err(UpdateError::Signature(format!(
            "manifest key_id {:?} does not match signing key {:?}",
            manifest.key_id, signing_key.key_id
        )));
    }
    manifest.validate()?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn fixture_manifest_bytes() -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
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
        }))
        .expect("fixture encodes")
    }

    fn signing_setup() -> (TrustedKey, String) {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let verifying = signing.verifying_key();
        let key = TrustedKey {
            key_id: "release-test".to_owned(),
            public_key: verifying.to_bytes(),
        };
        let signature = signing.sign(&fixture_manifest_bytes());
        let hex: String = signature
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        (key, hex)
    }

    #[test]
    fn a_signed_manifest_verifies() {
        let (key, signature) = signing_setup();
        let manifest = verify_manifest(
            &fixture_manifest_bytes(),
            &signature,
            std::slice::from_ref(&key),
        )
        .expect("the signed manifest verifies");
        assert_eq!(manifest.version, "2026.12.15");
        assert_eq!(manifest.key_id, "release-test");
    }

    #[test]
    fn a_tampered_manifest_refuses() {
        let (key, signature) = signing_setup();
        let mut bytes = fixture_manifest_bytes();
        bytes[10] = if bytes[10] == b'0' { b'1' } else { b'0' };
        let error = verify_manifest(&bytes, &signature, std::slice::from_ref(&key))
            .expect_err("a tampered manifest must refuse");
        assert!(matches!(error, UpdateError::Signature(_)), "{error}");
    }

    #[test]
    fn an_untrusted_key_refuses() {
        let (_, signature) = signing_setup();
        let other = TrustedKey::from_hex(
            "release-test",
            "0000000000000000000000000000000000000000000000000000000000000000",
        )
        .expect("zero key parses");
        let error = verify_manifest(
            &fixture_manifest_bytes(),
            &signature,
            std::slice::from_ref(&other),
        )
        .expect_err("a wrong key must refuse");
        assert!(matches!(error, UpdateError::Signature(_)), "{error}");
    }

    #[test]
    fn an_unknown_key_id_refuses_before_any_crypto() {
        let (mut key, signature) = signing_setup();
        key.key_id = "release-other".to_owned();
        let error = verify_manifest(
            &fixture_manifest_bytes(),
            &signature,
            std::slice::from_ref(&key),
        )
        .expect_err("an untrusted key_id must refuse");
        assert!(matches!(error, UpdateError::Signature(_)), "{error}");
    }

    #[test]
    fn malformed_signatures_refuse() {
        let (key, _) = signing_setup();
        for bad in ["", "zz", "abcd"] {
            assert!(
                verify_manifest(&fixture_manifest_bytes(), bad, std::slice::from_ref(&key))
                    .is_err(),
                "signature {bad:?} must refuse"
            );
        }
    }
}
