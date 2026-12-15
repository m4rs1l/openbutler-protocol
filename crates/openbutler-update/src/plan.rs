//! Update planning: pure policy over (installed state, signed manifest).
//! No I/O here; the caller executes the plan or reports the refusal.

use crate::UpdateError;
use crate::manifest::{Components, Manifest, Target, compare_versions};

/// What is installed now, as the caller knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallState {
    /// Installed product version (date form).
    pub product_version: String,
    /// Exact component versions currently installed.
    pub components: Components,
    /// The running protocol wire version.
    pub protocol_version: String,
    /// The updater engine version running this check.
    pub updater_version: String,
}

/// Why a plan refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanRefusal {
    /// The manifest names a channel this engine does not follow.
    Channel(String),
    /// The manifest requires a newer updater engine.
    UpdaterTooOld { required: String, running: String },
    /// The running protocol sits outside the tested range.
    ProtocolOutsideRange {
        running: String,
        min: String,
        max: String,
    },
    /// The manifest is older than the installed product.
    Downgrade { installed: String, manifest: String },
    /// The target has no install bundle or no complete update payload set.
    UnsupportedTarget(String),
}

impl PlanRefusal {
    /// The actionable sentence for the operator.
    pub fn sentence(&self) -> String {
        match self {
            Self::Channel(channel) => format!("Release channel {channel:?} is not followed."),
            Self::UpdaterTooOld { required, running } => format!(
                "This updater ({running}) is too old for that release (needs {required} or newer). \
                 Run the installer to update the updater first."
            ),
            Self::ProtocolOutsideRange { running, min, max } => format!(
                "Release was tested against protocol {min}..={max}; this build speaks {running}. \
                 Update through the installer."
            ),
            Self::Downgrade {
                installed,
                manifest,
            } => format!(
                "Refusing to downgrade: installed {installed} is newer than the release {manifest}."
            ),
            Self::UnsupportedTarget(target) => format!(
                "No complete install and update set is published for {target}; \
                 this platform cannot update in place."
            ),
        }
    }
}

/// The decision for one manifest against one installed state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanDecision {
    /// The installed product is already this release.
    UpToDate { version: String },
    /// Apply this exact set.
    Update(Box<UpdatePlan>),
    /// Refused, with the reason.
    Refused(PlanRefusal),
}

/// One executable update: the manifest version, the component versions and
/// the per-component artifacts the engine must stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlan {
    pub version: String,
    pub components: Components,
    pub target: String,
    pub target_entry: Target,
}

impl UpdatePlan {
    /// Component names in transaction order with their declared versions.
    pub fn component_versions(&self) -> [(&'static str, &str); 3] {
        [
            ("daemon", self.components.daemon.as_str()),
            ("cli", self.components.cli.as_str()),
            ("executor", self.components.executor.as_str()),
        ]
    }

    /// The download ordering the engine stages in.
    pub fn stage_order(&self) -> [(&'static str, &crate::manifest::Asset); 3] {
        self.target_entry.update.all()
    }
}

/// Decides what a verified manifest means for an installed state.
pub fn plan(
    state: &InstallState,
    manifest: &Manifest,
    target_id: &str,
) -> Result<PlanDecision, UpdateError> {
    manifest.validate()?;
    if manifest.channel != "stable" {
        return Ok(PlanDecision::Refused(PlanRefusal::Channel(
            manifest.channel.clone(),
        )));
    }
    match compare_versions(&manifest.min_updater, &state.updater_version) {
        Some(std::cmp::Ordering::Greater) => {
            return Ok(PlanDecision::Refused(PlanRefusal::UpdaterTooOld {
                required: manifest.min_updater.clone(),
                running: state.updater_version.clone(),
            }));
        }
        None => {
            return Ok(PlanDecision::Refused(PlanRefusal::UpdaterTooOld {
                required: manifest.min_updater.clone(),
                running: state.updater_version.clone(),
            }));
        }
        Some(_) => {}
    }
    if !manifest.protocol_accepts(&state.protocol_version) {
        return Ok(PlanDecision::Refused(PlanRefusal::ProtocolOutsideRange {
            running: state.protocol_version.clone(),
            min: manifest.protocol.min.clone(),
            max: manifest.protocol.max.clone(),
        }));
    }
    let Some(target) = manifest.target(target_id) else {
        return Ok(PlanDecision::Refused(PlanRefusal::UnsupportedTarget(
            target_id.to_owned(),
        )));
    };
    match compare_versions(&manifest.version, &state.product_version) {
        Some(std::cmp::Ordering::Equal) => Ok(PlanDecision::UpToDate {
            version: manifest.version.clone(),
        }),
        Some(std::cmp::Ordering::Less) => Ok(PlanDecision::Refused(PlanRefusal::Downgrade {
            installed: state.product_version.clone(),
            manifest: manifest.version.clone(),
        })),
        Some(std::cmp::Ordering::Greater) => Ok(PlanDecision::Update(Box::new(UpdatePlan {
            version: manifest.version.clone(),
            components: manifest.components.clone(),
            target: target_id.to_owned(),
            target_entry: target.clone(),
        }))),
        None => Err(UpdateError::Manifest(format!(
            "versions {:?} (installed) and {:?} (manifest) are not comparable",
            state.product_version, manifest.version
        ))),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::manifest::Manifest;

    fn fixture(version: &str) -> Manifest {
        serde_json::from_value(serde_json::json!({
            "schema": 1,
            "product": "openbutler",
            "version": version,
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
                        "entry": "openbutler-b/"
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
        .expect("fixture parses")
    }

    fn state() -> InstallState {
        InstallState {
            product_version: "2026.12.14".to_owned(),
            components: Components {
                daemon: "0.2.5".to_owned(),
                cli: "0.0.27".to_owned(),
                executor: "0.1.2".to_owned(),
            },
            protocol_version: "0.1.5".to_owned(),
            updater_version: "0.2.0".to_owned(),
        }
    }

    #[test]
    fn a_newer_manifest_plans_the_full_set() {
        let decision =
            plan(&state(), &fixture("2026.12.15"), "windows-amd64").expect("planning runs");
        let PlanDecision::Update(plan) = decision else {
            panic!("expected an update plan, got {decision:?}");
        };
        assert_eq!(plan.version, "2026.12.15");
        assert_eq!(plan.component_versions()[0], ("daemon", "0.2.6"));
        assert_eq!(plan.stage_order().len(), 3);
    }

    #[test]
    fn the_same_release_is_up_to_date_and_an_older_one_refuses() {
        let mut installed = state();
        installed.product_version = "2026.12.15".to_owned();
        let decision =
            plan(&installed, &fixture("2026.12.15"), "windows-amd64").expect("planning runs");
        assert!(
            matches!(decision, PlanDecision::UpToDate { .. }),
            "{decision:?}"
        );

        let decision =
            plan(&installed, &fixture("2026.12.14"), "windows-amd64").expect("planning runs");
        let PlanDecision::Refused(refusal) = decision else {
            panic!("a downgrade must refuse, got {decision:?}");
        };
        assert!(matches!(refusal, PlanRefusal::Downgrade { .. }));
        assert!(refusal.sentence().contains("downgrade"));
    }

    #[test]
    fn a_missing_target_is_an_explicit_refusal() {
        let decision =
            plan(&state(), &fixture("2026.12.15"), "plan9-amd64").expect("planning runs");
        let PlanDecision::Refused(refusal) = decision else {
            panic!("an unsupported target must refuse, got {decision:?}");
        };
        assert!(matches!(refusal, PlanRefusal::UnsupportedTarget(_)));
        assert!(refusal.sentence().contains("plan9-amd64"));
    }

    #[test]
    fn too_old_updater_and_out_of_range_protocol_refuse() {
        let mut old = state();
        old.updater_version = "0.0.9".to_owned();
        let decision = plan(&old, &fixture("2026.12.15"), "windows-amd64").expect("planning runs");
        assert!(matches!(
            decision,
            PlanDecision::Refused(PlanRefusal::UpdaterTooOld { .. })
        ));

        let mut alien = state();
        alien.protocol_version = "9.9.9".to_owned();
        let decision =
            plan(&alien, &fixture("2026.12.15"), "windows-amd64").expect("planning runs");
        assert!(matches!(
            decision,
            PlanDecision::Refused(PlanRefusal::ProtocolOutsideRange { .. })
        ));
    }
}
