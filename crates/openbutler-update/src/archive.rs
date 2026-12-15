//! Declared-entry archive extraction. Only the entry (or directory prefix)
//! the manifest names is extracted; traversal, absolute paths and links are
//! refused; every file is size-capped and written temp-then-rename.

use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use crate::UpdateError;
use crate::manifest::ArchiveFormat;

/// Extracts `entry` from `bytes` into `dest_dir`.
///
/// - File entry (`openbutlerd.exe`): that single file, flattened to
///   `dest_dir/<file name>`, executable bit set on unix.
/// - Directory entry (`bundle/`): every enclosed member under the prefix,
///   preserving relative paths below `dest_dir`.
///
/// Returns the extracted file (file entry) or directory (directory entry).
pub fn extract_declared(
    bytes: &[u8],
    format: ArchiveFormat,
    entry: &str,
    dest_dir: &Path,
    max_bytes: u64,
) -> Result<PathBuf, UpdateError> {
    crate::manifest::validate_entry(entry)?;
    std::fs::create_dir_all(dest_dir).map_err(|error| {
        UpdateError::Archive(format!("cannot create {}: {error}", dest_dir.display()))
    })?;
    match format {
        ArchiveFormat::TarGz => extract_tar_gz(bytes, entry, dest_dir, max_bytes),
        ArchiveFormat::Zip => extract_zip(bytes, entry, dest_dir, max_bytes),
    }
}

fn enclosed_relative(path: &str) -> Result<PathBuf, UpdateError> {
    let mut out = PathBuf::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains('\\') {
            return Err(UpdateError::Archive(format!(
                "archive member escapes its root: {path}"
            )));
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        return Err(UpdateError::Archive(format!(
            "archive member is empty: {path}"
        )));
    }
    Ok(out)
}

fn write_capped(
    dest_dir: &Path,
    relative: &Path,
    data: &[u8],
    max_bytes: u64,
) -> Result<PathBuf, UpdateError> {
    if data.len() as u64 > max_bytes {
        return Err(UpdateError::Archive(format!(
            "extracted file {} exceeds the {max_bytes}-byte ceiling",
            relative.display()
        )));
    }
    let target = dest_dir.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            UpdateError::Archive(format!("cannot create {}: {error}", parent.display()))
        })?;
    }
    let partial = target.with_extension("part");
    std::fs::write(&partial, data).map_err(|error| {
        UpdateError::Archive(format!("cannot write {}: {error}", partial.display()))
    })?;
    std::fs::rename(&partial, &target).map_err(|error| {
        UpdateError::Archive(format!("cannot install {}: {error}", target.display()))
    })?;
    crate::make_executable(&target).map_err(UpdateError::Archive)?;
    Ok(target)
}

fn extract_tar_gz(
    bytes: &[u8],
    entry: &str,
    dest_dir: &Path,
    max_bytes: u64,
) -> Result<PathBuf, UpdateError> {
    let decoder = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    let is_dir_entry = entry.ends_with('/');
    let mut extracted: Option<PathBuf> = None;
    for member in archive
        .entries()
        .map_err(|error| UpdateError::Archive(format!("cannot read archive: {error}")))?
    {
        let mut member = member.map_err(|error| {
            UpdateError::Archive(format!("cannot read archive member: {error}"))
        })?;
        let member_path = member
            .path()
            .map_err(|error| UpdateError::Archive(format!("member path: {error}")))?
            .to_string_lossy()
            .replace('\\', "/");
        let matches = if is_dir_entry {
            member_path.starts_with(entry) && member_path.len() > entry.len()
        } else {
            member_path == entry
                || member_path
                    .strip_prefix("./")
                    .is_some_and(|rest| rest == entry)
        };
        if !matches {
            continue;
        }
        let entry_type = member.header().entry_type();
        if entry_type == tar::EntryType::Symlink || entry_type == tar::EntryType::Link {
            return Err(UpdateError::Archive(format!(
                "link member refused: {member_path}"
            )));
        }
        if entry_type.is_dir() {
            continue;
        }
        let relative = if is_dir_entry {
            enclosed_relative(&member_path[entry.len()..])?
        } else {
            enclosed_relative(&member_path)?
        };
        let flat = flat_name(&relative);
        let limit = max_bytes.saturating_add(1);
        let mut data = Vec::new();
        member
            .by_ref()
            .take(limit)
            .read_to_end(&mut data)
            .map_err(|error| UpdateError::Archive(format!("member read: {error}")))?;
        if data.len() as u64 > max_bytes {
            return Err(UpdateError::Archive(format!(
                "extracted file {} exceeds the {max_bytes}-byte ceiling",
                member_path
            )));
        }
        if is_dir_entry {
            let written = write_capped(dest_dir, &relative, &data, max_bytes)?;
            extracted.get_or_insert_with(|| {
                written
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| dest_dir.to_path_buf())
            });
            if extracted.is_none() {
                extracted = Some(dest_dir.to_path_buf());
            }
        } else {
            return write_capped(dest_dir, &flat, &data, max_bytes);
        }
    }
    match extracted {
        Some(path) => Ok(path),
        None => Err(UpdateError::Archive(format!(
            "archive does not contain the declared entry {entry}"
        ))),
    }
}

fn flat_name(relative: &Path) -> PathBuf {
    relative
        .file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| relative.to_path_buf())
}

fn extract_zip(
    bytes: &[u8],
    entry: &str,
    dest_dir: &Path,
    max_bytes: u64,
) -> Result<PathBuf, UpdateError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| UpdateError::Archive(format!("cannot read archive: {error}")))?;
    let is_dir_entry = entry.ends_with('/');
    let mut extracted: Option<PathBuf> = None;
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).map_err(|error| {
            UpdateError::Archive(format!("cannot read archive member: {error}"))
        })?;
        let member_path = member
            .name()
            .map_err(|error| {
                UpdateError::Archive(format!("cannot read archive member name: {error}"))
            })?
            .replace('\\', "/");
        let matches = if is_dir_entry {
            member_path.starts_with(entry) && member_path.len() > entry.len()
        } else {
            member_path == entry
        };
        if !matches {
            continue;
        }
        if member.is_dir() {
            continue;
        }
        // Symlinks carry a unix file type in the external attributes.
        #[cfg(unix)]
        if let Some(mode) = member.unix_mode()
            && mode & 0o170000 == 0o120000
        {
            return Err(UpdateError::Archive(format!(
                "link member refused: {member_path}"
            )));
        }
        let relative = if is_dir_entry {
            enclosed_relative(&member_path[entry.len()..])?
        } else {
            enclosed_relative(&member_path)?
        };
        let flat = flat_name(&relative);
        let mut data = Vec::new();
        member
            .by_ref()
            .take(max_bytes.saturating_add(1))
            .read_to_end(&mut data)
            .map_err(|error| UpdateError::Archive(format!("member read: {error}")))?;
        if data.len() as u64 > max_bytes {
            return Err(UpdateError::Archive(format!(
                "extracted file {} exceeds the {max_bytes}-byte ceiling",
                member_path
            )));
        }
        if is_dir_entry {
            let written = write_capped(dest_dir, &relative, &data, max_bytes)?;
            if extracted.is_none() {
                extracted = Some(
                    written
                        .parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| dest_dir.to_path_buf()),
                );
            }
        } else {
            return write_capped(dest_dir, &flat, &data, max_bytes);
        }
    }
    match extracted {
        Some(path) => Ok(path),
        None => Err(UpdateError::Archive(format!(
            "archive does not contain the declared entry {entry}"
        ))),
    }
}

/// Whether `path` stays inside `root` after lexical normalization.
pub fn is_enclosed(root: &Path, path: &Path) -> bool {
    let mut depth = 0usize;
    for component in path.components() {
        match component {
            Component::RootDir | Component::Prefix(_) => return false,
            Component::ParentDir => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
        }
    }
    let _ = root;
    true
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use std::io::Write;

    fn tar_gz(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, *name, *data)
                .expect("tar entry");
        }
        builder.finish().expect("tar finish");
        builder
            .into_inner()
            .expect("tar bytes")
            .finish()
            .expect("gz finish")
    }

    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            writer.start_file(*name, options).expect("zip entry");
            writer.write_all(data).expect("zip data");
        }
        writer.finish().expect("zip finish").into_inner()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ob-archive-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn a_declared_tar_entry_extracts_flattened() {
        let dir = temp_dir("tar-file");
        let bytes = tar_gz(&[
            ("bundle/openbutlerd.exe", b"daemon-bytes"),
            ("notes.txt", b"ignore me"),
        ]);
        let got = extract_declared(
            &bytes,
            ArchiveFormat::TarGz,
            "bundle/openbutlerd.exe",
            &dir,
            1024,
        )
        .expect("the declared entry extracts");
        assert_eq!(std::fs::read(&got).expect("reads"), b"daemon-bytes");
        assert!(
            !dir.join("notes.txt").exists(),
            "undeclared members stay out"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_declared_zip_entry_extracts_flattened() {
        let dir = temp_dir("zip-file");
        let bytes = zip(&[("openbutler", b"cli-bytes")]);
        let got = extract_declared(&bytes, ArchiveFormat::Zip, "openbutler", &dir, 1024)
            .expect("the declared entry extracts");
        assert_eq!(std::fs::read(&got).expect("reads"), b"cli-bytes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_entry_extracts_its_prefix_only() {
        let dir = temp_dir("zip-dir");
        let bytes = zip(&[
            ("bundle/openbutlerd.exe", b"d"),
            ("bundle/sidecar/dist/entry.js", b"j"),
            ("other/evil.txt", b"x"),
        ]);
        extract_declared(&bytes, ArchiveFormat::Zip, "bundle/", &dir, 1024)
            .expect("the prefix extracts");
        assert!(dir.join("openbutlerd.exe").is_file());
        assert!(dir.join("sidecar/dist/entry.js").is_file());
        assert!(!dir.join("other").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undeclared_and_escaping_entries_refuse_or_stay_out() {
        let dir = temp_dir("refuse");
        let bytes = tar_gz(&[("fine.txt", b"y"), ("other.txt", b"x")]);
        let error = extract_declared(&bytes, ArchiveFormat::TarGz, "fine.txt", &dir, 1024);
        // Only the declared entry is extracted; undeclared members stay out.
        assert!(error.is_ok(), "the declared entry extracts: {error:?}");
        assert!(!dir.join("other.txt").exists());

        let missing = extract_declared(&bytes, ArchiveFormat::TarGz, "absent.txt", &dir, 1024)
            .expect_err("a missing declared entry refuses");
        assert!(matches!(missing, UpdateError::Archive(_)), "{missing}");

        let escaping = extract_declared(&bytes, ArchiveFormat::TarGz, "../evil", &dir, 1024)
            .expect_err("an escaping declared entry refuses at validation");
        assert!(matches!(escaping, UpdateError::Manifest(_)), "{escaping}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_oversize_member_refuses() {
        let dir = temp_dir("oversize");
        let bytes = tar_gz(&[("big.bin", b"0123456789")]);
        let error = extract_declared(&bytes, ArchiveFormat::TarGz, "big.bin", &dir, 4)
            .expect_err("an over-ceiling member refuses");
        assert!(matches!(error, UpdateError::Archive(_)), "{error}");
        assert!(
            !dir.join("big.bin").exists(),
            "nothing partial is installed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enclosure_is_lexical() {
        assert!(is_enclosed(Path::new("/tmp/x"), Path::new("a/b.txt")));
        assert!(!is_enclosed(Path::new("/tmp/x"), Path::new("../escape")));
        assert!(!is_enclosed(Path::new("/tmp/x"), Path::new("/abs")));
    }
}
