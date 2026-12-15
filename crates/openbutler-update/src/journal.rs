//! The update journal: one JSON file recording an apply transaction so an
//! interrupted process can finish or roll back on next start. Writes are
//! atomic (temp file, then rename).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::UpdateError;

/// Journal schema this engine writes and reads.
pub const JOURNAL_SCHEMA: u32 = 1;

/// Transaction phases, in order. `Applying` and `HealthCheck` are the
/// recoverable mid-flight states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Planned,
    Downloaded,
    Verified,
    Applying,
    HealthCheck,
    Committed,
    RolledBack,
}

impl Phase {
    /// Whether an interruption in this phase leaves a half-applied set.
    pub fn is_incomplete(self) -> bool {
        matches!(self, Self::Applying | Self::HealthCheck)
    }

    /// The stable spelling written on disk.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Downloaded => "downloaded",
            Self::Verified => "verified",
            Self::Applying => "applying",
            Self::HealthCheck => "health_check",
            Self::Committed => "committed",
            Self::RolledBack => "rolled_back",
        }
    }
}

/// One component's place in the transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentJournal {
    pub version: String,
    /// Where the new binary lands.
    pub destination: PathBuf,
    /// The staged new binary.
    pub staged: PathBuf,
    /// The previous binary kept aside by the swap, once swapped.
    pub backup: Option<PathBuf>,
}

/// The on-disk transaction record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub schema: u32,
    pub transaction_id: String,
    pub from_version: String,
    pub to_version: String,
    pub target: String,
    pub phase: Phase,
    pub components: BTreeMap<String, ComponentJournal>,
}

impl Journal {
    /// A fresh planned journal for one transaction.
    pub fn new(
        transaction_id: impl Into<String>,
        from_version: impl Into<String>,
        to_version: impl Into<String>,
        target: impl Into<String>,
    ) -> Self {
        Self {
            schema: JOURNAL_SCHEMA,
            transaction_id: transaction_id.into(),
            from_version: from_version.into(),
            to_version: to_version.into(),
            target: target.into(),
            phase: Phase::Planned,
            components: BTreeMap::new(),
        }
    }

    /// Moves the journal to a new phase.
    pub fn advance(&mut self, phase: Phase) {
        self.phase = phase;
    }

    /// Whether recovery must act on this journal at next start.
    pub fn needs_recovery(&self) -> bool {
        self.phase.is_incomplete()
    }

    /// Persists the journal atomically beside its final path.
    pub fn save(&self, path: &Path) -> Result<(), UpdateError> {
        if self.schema != JOURNAL_SCHEMA {
            return Err(UpdateError::Journal(format!(
                "journal schema {} is not writable by this engine",
                self.schema
            )));
        }
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| UpdateError::Journal(format!("cannot encode journal: {error}")))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                UpdateError::Journal(format!("cannot create {}: {error}", parent.display()))
            })?;
        }
        let partial = path.with_extension("part");
        std::fs::write(&partial, bytes).map_err(|error| {
            UpdateError::Journal(format!("cannot write {}: {error}", partial.display()))
        })?;
        std::fs::rename(&partial, path).map_err(|error| {
            UpdateError::Journal(format!("cannot install {}: {error}", path.display()))
        })
    }

    /// Reads a journal back. A missing file is `Ok(None)`; a corrupt one is
    /// a refusal, never a silent fresh start.
    pub fn load(path: &Path) -> Result<Option<Self>, UpdateError> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(UpdateError::Journal(format!(
                    "cannot read {}: {error}",
                    path.display()
                )));
            }
        };
        let journal: Self = serde_json::from_slice(&bytes).map_err(|error| {
            UpdateError::Journal(format!(
                "journal {} does not parse: {error}",
                path.display()
            ))
        })?;
        if journal.schema != JOURNAL_SCHEMA {
            return Err(UpdateError::Journal(format!(
                "journal schema {} is not readable by this engine",
                journal.schema
            )));
        }
        Ok(Some(journal))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn temp_file(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ob-journal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("journal.json")
    }

    fn sample_journal() -> Journal {
        let mut journal = Journal::new("txn-1", "2026.12.14", "2026.12.15", "windows-amd64");
        journal.components.insert(
            "daemon".to_owned(),
            ComponentJournal {
                version: "0.2.6".to_owned(),
                destination: PathBuf::from("bin/openbutlerd.exe"),
                staged: PathBuf::from("updates/2026.12.15/staged/daemon/openbutlerd.exe"),
                backup: None,
            },
        );
        journal
    }

    #[test]
    fn a_journal_round_trips_through_disk() {
        let path = temp_file("roundtrip");
        let mut journal = sample_journal();
        journal.advance(Phase::Applying);
        journal.save(&path).expect("the journal saves");

        let loaded = Journal::load(&path)
            .expect("the journal loads")
            .expect("one journal");
        assert_eq!(loaded, journal);
        assert!(loaded.needs_recovery(), "an applying journal must recover");
        assert_eq!(loaded.phase.as_str(), "applying");

        let missing = Journal::load(&path.with_extension("absent.json"))
            .expect("a missing journal loads as none");
        assert!(missing.is_none());
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_corrupt_journal_refuses_instead_of_starting_fresh() {
        let path = temp_file("corrupt");
        std::fs::write(&path, b"{not json").expect("corrupt fixture");
        let error = Journal::load(&path).expect_err("a corrupt journal must refuse");
        assert!(matches!(error, UpdateError::Journal(_)), "{error}");
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn terminal_phases_need_no_recovery() {
        let mut journal = sample_journal();
        for phase in [
            Phase::Planned,
            Phase::Downloaded,
            Phase::Verified,
            Phase::Committed,
            Phase::RolledBack,
        ] {
            journal.advance(phase);
            assert!(!journal.needs_recovery(), "{phase:?} must not recover");
        }
        journal.advance(Phase::HealthCheck);
        assert!(journal.needs_recovery());
    }
}
