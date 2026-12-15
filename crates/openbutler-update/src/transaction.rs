//! Staging a plan and applying it as one journaled transaction across all
//! three components. Lifecycle (service stop/start, health probes, CLI lock
//! release) stays with the caller; the engine owns ordering, swaps, the
//! journal and rollback.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::UpdateError;
use crate::archive::extract_declared;
use crate::journal::{ComponentJournal, Journal, Phase};
use crate::plan::UpdatePlan;
use crate::source::{ManifestSource, fetch_verified_artifact, version_staging_dir};

/// The downloaded, verified, extracted payload set for one plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedSet {
    pub version: String,
    pub target: String,
    /// Component name (`daemon`/`cli`/`executor`) → staged binary path.
    pub files: BTreeMap<String, PathBuf>,
}

/// Where each component binary lives on this install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentDestinations {
    pub daemon: PathBuf,
    pub cli: PathBuf,
    pub executor: PathBuf,
}

impl ComponentDestinations {
    /// The destination of one named component.
    pub fn of(&self, component: &str) -> Option<&Path> {
        match component {
            "daemon" => Some(&self.daemon),
            "cli" => Some(&self.cli),
            "executor" => Some(&self.executor),
            _ => None,
        }
    }
}

/// Host operations the caller performs around the swap. Every step returns
/// an actionable refusal sentence; the engine treats any failure after the
/// first swap as rollback-worthy.
pub trait Lifecycle {
    /// Stop the executor (only when idle), stop the daemon service and wait
    /// for the invoking CLI process to release its binary.
    fn prepare(&mut self) -> Result<(), String>;
    /// Start the new daemon build.
    fn start_new_daemon(&mut self, version: &str) -> Result<(), String>;
    /// Prove the new daemon serves and reports `version`.
    fn health_daemon(&mut self, version: &str) -> Result<(), String>;
    /// Start the new executor build.
    fn start_new_executor(&mut self) -> Result<(), String>;
    /// Prove the new executor runs and reports `version`.
    fn health_executor(&mut self, version: &str) -> Result<(), String>;
    /// After a rollback: start the restored daemon and executor again.
    fn resume_previous(&mut self, from_version: &str) -> Result<(), String>;
}

/// What an apply attempt concluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// The whole set swapped and health-checked.
    Committed { version: String },
    /// The set was restored to the previous build.
    RolledBack {
        from_version: String,
        reason: String,
    },
    /// Recovery found nothing mid-flight to settle.
    NotNeeded,
}

/// Fetches, verifies and extracts every component payload of `plan` into
/// `<updates_root>/<version>/staged/<component>/`.
pub async fn fetch_and_stage<S: ManifestSource>(
    source: &S,
    plan: &UpdatePlan,
    updates_root: &Path,
    max_extracted_bytes: u64,
) -> Result<StagedSet, UpdateError> {
    let version_dir = version_staging_dir(updates_root, &plan.version);
    let staged_root = version_dir.join("staged");
    let mut files = BTreeMap::new();
    for (component, asset) in plan.stage_order() {
        let bytes = fetch_verified_artifact(source, asset).await?;
        let dest = staged_root.join(component);
        let extracted = extract_declared(
            &bytes,
            asset.format,
            &asset.entry,
            &dest,
            max_extracted_bytes,
        )?;
        files.insert(component.to_owned(), extracted);
    }
    Ok(StagedSet {
        version: plan.version.clone(),
        target: plan.target.clone(),
        files,
    })
}

/// Builds the verified journal for a staged plan.
pub fn journal_for(
    plan: &UpdatePlan,
    from_version: &str,
    transaction_id: impl Into<String>,
    staged: &StagedSet,
    destinations: &ComponentDestinations,
) -> Journal {
    let mut journal = Journal::new(
        transaction_id,
        from_version.to_owned(),
        plan.version.clone(),
        plan.target.clone(),
    );
    for (component, version) in plan.component_versions() {
        let staged_path = staged.files.get(component).cloned().unwrap_or_default();
        let destination = destinations
            .of(component)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        journal.components.insert(
            component.to_owned(),
            ComponentJournal {
                version: version.to_owned(),
                destination,
                staged: staged_path,
                backup: None,
            },
        );
    }
    journal.advance(Phase::Verified);
    journal
}

fn rollback<L: Lifecycle>(
    journal_path: &Path,
    journal: &mut Journal,
    lifecycle: &mut L,
    reason: String,
) -> Result<ApplyOutcome, UpdateError> {
    for entry in journal.components.values_mut() {
        if let Some(backup) = &entry.backup
            && backup.exists()
        {
            crate::restore_binary(&entry.destination, backup).map_err(|error| {
                UpdateError::Apply(format!(
                    "rollback of {} failed: {error}",
                    entry.destination.display()
                ))
            })?;
            entry.backup = None;
        }
    }
    let _ = lifecycle.resume_previous(&journal.from_version.clone());
    journal.advance(Phase::RolledBack);
    journal.save(journal_path)?;
    Ok(ApplyOutcome::RolledBack {
        from_version: journal.from_version.clone(),
        reason,
    })
}

/// Executes a staged plan as one transaction: prepare, swap executor → cli
/// → daemon with journaled backups, start and health-check the new set, or
/// restore the whole previous set.
pub fn execute<L: Lifecycle>(
    journal_path: &Path,
    journal: &mut Journal,
    destinations: &ComponentDestinations,
    lifecycle: &mut L,
) -> Result<ApplyOutcome, UpdateError> {
    let daemon_version = journal
        .components
        .get("daemon")
        .map(|entry| entry.version.clone())
        .unwrap_or_default();
    let executor_version = journal
        .components
        .get("executor")
        .map(|entry| entry.version.clone())
        .unwrap_or_default();

    journal.advance(Phase::Applying);
    journal.save(journal_path)?;

    if let Err(reason) = lifecycle.prepare() {
        return rollback(journal_path, journal, lifecycle, reason);
    }

    for component in ["executor", "cli", "daemon"] {
        let Some(entry) = journal.components.get_mut(component) else {
            return rollback(
                journal_path,
                journal,
                lifecycle,
                format!("journal has no {component} entry"),
            );
        };
        let destination = destinations
            .of(component)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| entry.destination.clone());
        match crate::swap_binary(&destination, &entry.staged) {
            Ok(backup) => {
                entry.backup = Some(backup);
                entry.destination = destination;
            }
            Err(error) => {
                return rollback(journal_path, journal, lifecycle, error);
            }
        }
        journal.save(journal_path)?;
    }

    journal.advance(Phase::HealthCheck);
    journal.save(journal_path)?;

    let healthy = lifecycle
        .start_new_daemon(&daemon_version)
        .and_then(|()| lifecycle.health_daemon(&daemon_version))
        .and_then(|()| lifecycle.start_new_executor())
        .and_then(|()| lifecycle.health_executor(&executor_version));
    if let Err(reason) = healthy {
        return rollback(journal_path, journal, lifecycle, reason);
    }

    journal.advance(Phase::Committed);
    journal.save(journal_path)?;
    for entry in journal.components.values() {
        if let Some(backup) = &entry.backup {
            let _ = std::fs::remove_file(backup);
        }
    }
    Ok(ApplyOutcome::Committed {
        version: journal.to_version.clone(),
    })
}

/// Settles an interrupted transaction found at startup: a mid-flight journal
/// whose backups exist is rolled back whole before anything serves.
pub fn recover<L: Lifecycle>(
    journal_path: &Path,
    journal: &mut Journal,
    lifecycle: &mut L,
) -> Result<ApplyOutcome, UpdateError> {
    if !journal.needs_recovery() {
        return Ok(ApplyOutcome::NotNeeded);
    }
    rollback(
        journal_path,
        journal,
        lifecycle,
        "recovered an interrupted apply".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::manifest::{ArchiveFormat, Asset, Components, Target, UpdateAssets};
    use crate::source::MemorySource;

    #[derive(Default)]
    struct FakeLifecycle {
        fail_prepare: bool,
        fail_daemon_health: bool,
        prepared: bool,
        daemon_started: Option<String>,
        executor_health_checked: Option<String>,
        resumed: Option<String>,
    }

    impl Lifecycle for FakeLifecycle {
        fn prepare(&mut self) -> Result<(), String> {
            if self.fail_prepare {
                return Err("executor busy".to_owned());
            }
            self.prepared = true;
            Ok(())
        }

        fn start_new_daemon(&mut self, version: &str) -> Result<(), String> {
            self.daemon_started = Some(version.to_owned());
            Ok(())
        }

        fn health_daemon(&mut self, version: &str) -> Result<(), String> {
            if self.fail_daemon_health {
                return Err(format!("daemon {version} never answered"));
            }
            Ok(())
        }

        fn start_new_executor(&mut self) -> Result<(), String> {
            Ok(())
        }

        fn health_executor(&mut self, version: &str) -> Result<(), String> {
            self.executor_health_checked = Some(version.to_owned());
            Ok(())
        }

        fn resume_previous(&mut self, from_version: &str) -> Result<(), String> {
            self.resumed = Some(from_version.to_owned());
            Ok(())
        }
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ob-txn-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn payload_tar(entry: &str, data: &[u8]) -> Vec<u8> {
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

    fn test_plan_and_source(root: &Path) -> (UpdatePlan, MemorySource, ComponentDestinations) {
        let entries = [
            ("daemon", "openbutlerd.exe", b"new-daemon".as_slice()),
            ("cli", "openbutler.exe", b"new-cli".as_slice()),
            (
                "executor",
                "openbutler-executor.exe",
                b"new-executor".as_slice(),
            ),
        ];
        let mut files = BTreeMap::new();
        let assets: Vec<(&str, Asset)> = entries
            .iter()
            .map(|(component, entry, data)| {
                let payload = payload_tar(entry, data);
                let url = format!("https://example.invalid/{component}.tar.gz");
                files.insert(url.clone(), payload.clone());
                (
                    *component,
                    Asset {
                        url,
                        sha256: crate::sha256_hex(&payload),
                        size: payload.len() as u64,
                        format: ArchiveFormat::TarGz,
                        entry: (*entry).to_owned(),
                    },
                )
            })
            .collect();
        let by_name = |name: &str| {
            assets
                .iter()
                .find(|(component, _)| *component == name)
                .map(|(_, asset)| asset.clone())
                .expect("asset present")
        };
        let plan = UpdatePlan {
            version: "2026.12.15".to_owned(),
            components: Components {
                daemon: "0.2.6".to_owned(),
                cli: "0.0.28".to_owned(),
                executor: "0.1.3".to_owned(),
            },
            target: "windows-amd64".to_owned(),
            target_entry: Target {
                install: by_name("daemon"),
                update: UpdateAssets {
                    daemon: by_name("daemon"),
                    cli: by_name("cli"),
                    executor: by_name("executor"),
                },
            },
        };
        let destinations = ComponentDestinations {
            daemon: root.join("bin/openbutlerd.exe"),
            cli: root.join("bin/openbutler.exe"),
            executor: root.join("bin/openbutler-executor.exe"),
        };
        (plan, MemorySource::new(files), destinations)
    }

    fn install_old_set(destinations: &ComponentDestinations) {
        for (path, bytes) in [
            (&destinations.daemon, b"old-daemon".as_slice()),
            (&destinations.cli, b"old-cli".as_slice()),
            (&destinations.executor, b"old-executor".as_slice()),
        ] {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("bin dir");
            }
            std::fs::write(path, bytes).expect("old binary");
        }
    }

    #[tokio::test]
    async fn staging_downloads_verifies_and_extracts_every_component() {
        let root = temp_root("stage");
        let (plan, source, _destinations) = test_plan_and_source(&root);
        let staged = fetch_and_stage(&source, &plan, &root.join("updates"), 1024 * 1024)
            .await
            .expect("staging succeeds");
        assert_eq!(staged.files.len(), 3);
        assert_eq!(
            std::fs::read(staged.files.get("daemon").expect("daemon staged")).expect("reads"),
            b"new-daemon"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_healthy_apply_commits_the_whole_set() {
        let root = temp_root("commit");
        let (plan, source, destinations) = test_plan_and_source(&root);
        install_old_set(&destinations);
        let staged = fetch_and_stage(&source, &plan, &root.join("updates"), 1024 * 1024)
            .await
            .expect("staging succeeds");
        let journal_path = root.join("updates/journal.json");
        let mut journal = journal_for(&plan, "2026.12.14", "txn-commit", &staged, &destinations);
        let mut lifecycle = FakeLifecycle::default();
        let outcome = execute(&journal_path, &mut journal, &destinations, &mut lifecycle)
            .expect("apply runs");
        assert_eq!(
            outcome,
            ApplyOutcome::Committed {
                version: "2026.12.15".to_owned()
            }
        );
        assert!(lifecycle.prepared);
        assert_eq!(lifecycle.daemon_started.as_deref(), Some("0.2.6"));
        assert_eq!(lifecycle.executor_health_checked.as_deref(), Some("0.1.3"));
        assert_eq!(
            std::fs::read(&destinations.daemon).expect("reads"),
            b"new-daemon"
        );
        assert_eq!(std::fs::read(&destinations.cli).expect("reads"), b"new-cli");
        assert_eq!(
            std::fs::read(&destinations.executor).expect("reads"),
            b"new-executor"
        );
        assert_eq!(journal.phase, Phase::Committed);
        assert!(
            !destinations.daemon.with_extension("old").exists(),
            "backups are removed on commit"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_failed_health_check_rolls_back_the_whole_set() {
        let root = temp_root("rollback");
        let (plan, source, destinations) = test_plan_and_source(&root);
        install_old_set(&destinations);
        let staged = fetch_and_stage(&source, &plan, &root.join("updates"), 1024 * 1024)
            .await
            .expect("staging succeeds");
        let journal_path = root.join("updates/journal.json");
        let mut journal = journal_for(&plan, "2026.12.14", "txn-rollback", &staged, &destinations);
        let mut lifecycle = FakeLifecycle {
            fail_daemon_health: true,
            ..FakeLifecycle::default()
        };
        let outcome = execute(&journal_path, &mut journal, &destinations, &mut lifecycle)
            .expect("apply runs and reports rollback");
        assert!(
            matches!(outcome, ApplyOutcome::RolledBack { .. }),
            "{outcome:?}"
        );
        assert_eq!(
            std::fs::read(&destinations.daemon).expect("reads"),
            b"old-daemon"
        );
        assert_eq!(std::fs::read(&destinations.cli).expect("reads"), b"old-cli");
        assert_eq!(
            std::fs::read(&destinations.executor).expect("reads"),
            b"old-executor"
        );
        assert_eq!(lifecycle.resumed.as_deref(), Some("2026.12.14"));
        assert_eq!(journal.phase, Phase::RolledBack);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn recovery_settles_an_interrupted_apply() {
        let root = temp_root("recover");
        let (plan, source, destinations) = test_plan_and_source(&root);
        install_old_set(&destinations);
        let staged = fetch_and_stage(&source, &plan, &root.join("updates"), 1024 * 1024)
            .await
            .expect("staging succeeds");
        let mut journal = journal_for(&plan, "2026.12.14", "txn-crash", &staged, &destinations);
        // Simulate a crash mid-apply: the new daemon already swapped in, its
        // backup kept by the journal.
        let backup = crate::swap_binary(
            &destinations.daemon,
            staged.files.get("daemon").expect("staged daemon"),
        )
        .expect("the interrupted swap happened");
        journal
            .components
            .get_mut("daemon")
            .expect("journal entry")
            .backup = Some(backup);
        journal.advance(Phase::HealthCheck);

        let journal_path = root.join("updates/journal.json");
        let mut lifecycle = FakeLifecycle::default();
        let outcome = recover(&journal_path, &mut journal, &mut lifecycle).expect("recovery runs");
        assert!(
            matches!(outcome, ApplyOutcome::RolledBack { .. }),
            "{outcome:?}"
        );
        assert_eq!(
            std::fs::read(&destinations.daemon).expect("reads"),
            b"old-daemon"
        );
        assert_eq!(journal.phase, Phase::RolledBack);
        let _ = std::fs::remove_dir_all(&root);
    }
}
