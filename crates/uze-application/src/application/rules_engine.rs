//! The rules engine machine setup delivers (project-rules, design D4): one
//! per harness whose rules route is adapted, recorded under
//! `state::SETUP_OWNER`, removed only after inspection, and checked by
//! `doctor`. Which harness gets what is the integration's answer; nothing
//! here names one.

use std::time::{Duration, SystemTime};

use super::{dots::clones_record, *};
use uze_core::exposure::ManagedArtifact;
use uze_core::integration::{AttachmentInspection, AttachmentReceipt, RulesRoute};
use uze_core::requirement::Requirement;
use uze_core::requirement_check::RequirementChecker;
use uze_core::router::CompatibilityRoute;
use uze_dots::Dots;

/// What one `setup` did about a harness's rules.
#[derive(Clone, Debug, Serialize)]
pub struct RulesSetup {
    pub route: RulesRoute,
    /// Whether the engine is now delivered to the harness.
    pub delivered: bool,
    /// Why delivering it failed, when it did. The harness's setup still
    /// completes: rules are one more thing it reaches, not a condition of it.
    pub error: Option<String>,
}

/// How long the record of what a conversation was handed is kept. A
/// session idle that long that resumes is handed its rules again, which is
/// all deleting the record ever costs.
pub(crate) const SESSION_RECORD_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

impl UzeApplication {
    /// Says again in the clones record where the rules of the installed
    /// plugins are. A record that does not read stays as it is: what is
    /// installed never depends on it, and the schema report names it.
    pub(crate) fn bring_rule_folders_in_step(&self) {
        if let Err(error) = clones_record(&self.home).bring_rules_in_step() {
            tracing::warn!(%error, "where the plugins' rules are could not be recorded");
        }
    }

    /// Delivers the rules engine to `integration` when its route needs one,
    /// and records a receipt per artifact. A route that needs none (native,
    /// unsupported) is reported as it is, with nothing delivered.
    pub(crate) fn deliver_rules_engine(&self, integration: &dyn IntegrationPort) -> RulesSetup {
        let route = integration.rules_route();
        if !route.needs_engine() {
            return RulesSetup {
                route,
                delivered: false,
                error: None,
            };
        }
        let recorded = integration.attach_rules_engine().and_then(|artifacts| {
            for artifact in artifacts {
                state::record_receipt(&self.home, rules_receipt(integration.id(), artifact))?;
            }
            Ok(())
        });
        if let Err(error) = self.record_setup_artifacts(integration) {
            tracing::warn!(integration = integration.id(), %error, "setup's own delivery went unrecorded");
        }
        RulesSetup {
            route,
            delivered: recorded.is_ok(),
            error: recorded.err().map(|error| error.to_string()),
        }
    }

    /// Takes the rules engine back off the harness `integration_id` names:
    /// each of its receipts is inspected and detached, and forgotten only
    /// once what it describes is gone. A drifted or blocked one is left in
    /// place, in the harness and in the ledger, and returned as it was
    /// found.
    pub fn remove_rules_engine(
        &self,
        integration_id: &str,
    ) -> Result<Vec<(String, AttachmentInspection)>> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.home)?;
        let integration_id = self.resolve_integration_id(integration_id)?;
        let integration = self
            .integrations
            .iter()
            .find(|integration| integration.id() == integration_id)
            .expect("a resolved integration is registered");
        let mut outcomes = Vec::new();
        for receipt in self.rules_receipts()? {
            if receipt.integration != integration_id {
                continue;
            }
            let inspection = integration.detach_receipt(&receipt)?;
            if inspection.state == AttachmentState::Missing {
                state::forget_receipt(&self.home, &receipt)?;
            }
            outcomes.push((
                receipt.resource_identity.clone().unwrap_or_default(),
                inspection,
            ));
        }
        Ok(outcomes)
    }

    /// Every receipt machine setup holds for the rules engine.
    fn rules_receipts(&self) -> Result<Vec<AttachmentReceipt>> {
        Ok(state::receipts(&self.home, Some(state::SETUP_OWNER))?
            .into_iter()
            .filter(|receipt| {
                receipt
                    .resource_identity
                    .as_deref()
                    .is_none_or(|identity| identity.starts_with("rules:"))
            })
            .collect())
    }

    /// Whether setup delivered the rules engine to `integration`: a receipt
    /// of its own stands for it.
    pub(crate) fn rules_engine_delivered(&self, integration: &dyn IntegrationPort) -> bool {
        self.rules_receipts().is_ok_and(|receipts| {
            receipts
                .iter()
                .any(|receipt| receipt.integration == integration.id())
        })
    }

    /// What `doctor` says about the delivered engine: its dependency missing
    /// and every entry or file of it that is no longer what UZE wrote, each
    /// naming the harnesses affected.
    pub(crate) fn rules_engine_concerns(&self) -> Vec<MachineConcern> {
        let Ok(receipts) = self.rules_receipts() else {
            return Vec::new();
        };
        let mut concerns = Vec::new();
        let mut delivered_to: Vec<&str> = Vec::new();
        for integration in &self.integrations {
            let theirs: Vec<&AttachmentReceipt> = receipts
                .iter()
                .filter(|receipt| receipt.integration == integration.id())
                .collect();
            if theirs.is_empty() {
                continue;
            }
            delivered_to.push(integration.display_name());
            for receipt in theirs {
                let inspection = integration.inspect_receipt(receipt);
                if inspection.state != AttachmentState::Matched {
                    concerns.push(MachineConcern {
                        subject: "rules".to_owned(),
                        detail: format!(
                            "{}: {}; `uze setup` delivers it again, unless it was edited",
                            integration.display_name(),
                            inspection.reason
                        ),
                    });
                }
            }
        }
        if !delivered_to.is_empty() {
            let status = RequirementChecker::new(&self.home).status(&engine_dependency());
            concerns.splice(0..0, unmet_dependency(&status, &delivered_to));
        }
        concerns.extend(self.rules_from_outside_unreached());
        concerns
    }

    /// The harnesses here that no rule from outside a checkout reaches,
    /// while this machine has some to hand over.
    fn rules_from_outside_unreached(&self) -> Vec<MachineConcern> {
        let unreached: Vec<MachineConcern> = self
            .integrations
            .iter()
            .filter_map(|integration| {
                let route = integration.rules_route();
                let why = match route.route {
                    CompatibilityRoute::Unsupported => format!(": {}", route.reason),
                    _ if integration.takes_rules_with_the_launch() => {
                        format!(" while {}", integration.context_channel_unavailable()?)
                    }
                    _ => return None,
                };
                self.detect_cached(integration.as_ref())
                    .present
                    .then(|| MachineConcern {
                        subject: "rules".to_owned(),
                        detail: format!(
                            "{}: no rule of a plugin or a dots reaches it{why}",
                            integration.display_name()
                        ),
                    })
            })
            .collect();
        if unreached.is_empty() || !self.has_rules_from_outside() {
            return Vec::new();
        }
        unreached
    }

    fn has_rules_from_outside(&self) -> bool {
        self.installed_packages()
            .iter()
            .any(StoredPackage::ships_rules)
            || Dots::all(&self.home.dots_dir())
                .unwrap_or_default()
                .iter()
                .any(|dots| uze_core::rules::has_rules(dots.root()))
    }
}

/// What the engine needs to answer at all: it reads the clones file with an
/// option `jq` has since 1.6.
fn engine_dependency() -> Requirement {
    Requirement {
        version: Some(">=1.6".to_owned()),
        ..Requirement::named(uze_core::hook::WRAPPER_DEPENDENCY)
    }
}

/// The concern a delivered engine without its dependency is, naming every
/// harness it was delivered to: the engine fails open, so without this a
/// person sees rules silently stop arriving.
fn unmet_dependency(status: &RequirementStatus, delivered_to: &[&str]) -> Option<MachineConcern> {
    let dependency = uze_core::hook::WRAPPER_DEPENDENCY;
    let lacking = match status {
        RequirementStatus::Met { .. } => return None,
        RequirementStatus::Missing => format!("{dependency} is not installed"),
        RequirementStatus::TooOld { found, minimum } => {
            format!("{dependency} is {found} and {minimum} is the oldest that will do")
        }
    };
    Some(MachineConcern {
        subject: "rules".to_owned(),
        detail: format!(
            "{lacking}, so the rules engine hands no rules to {}",
            delivered_to.join(", ")
        ),
    })
}

impl UzeApplication {
    /// Records what setup delivered to `integration` on no package's
    /// account beyond the rules engine (OpenCode's `uze` plugin), each under
    /// its own receipt.
    pub(crate) fn record_setup_artifacts(&self, integration: &dyn IntegrationPort) -> Result<()> {
        for artifact in integration.setup_artifacts() {
            let selector = match &artifact {
                ManagedArtifact::IntegrationOwned { selector, .. } => selector.clone(),
                _ => String::new(),
            };
            state::record_receipt(
                &self.home,
                AttachmentReceipt {
                    package_id: state::SETUP_OWNER.to_owned(),
                    resource_identity: Some(format!("setup:{selector}")),
                    integration: integration.id().to_owned(),
                    artifact,
                },
            )?;
        }
        Ok(())
    }
}

fn rules_receipt(integration: &str, artifact: ManagedArtifact) -> AttachmentReceipt {
    let selector = match &artifact {
        ManagedArtifact::IntegrationOwned { selector, .. } => selector.clone(),
        _ => String::new(),
    };
    AttachmentReceipt {
        package_id: state::SETUP_OWNER.to_owned(),
        resource_identity: Some(format!("rules:{selector}")),
        integration: integration.to_owned(),
        artifact,
    }
}

/// Deletes every per-session record under `dir` last written more than
/// `age` before `now`. Generated tier: a record that goes costs at most a
/// rule handed twice, so anything that cannot be read is simply left.
pub(crate) fn sweep_rule_sessions(
    dir: &std::path::Path,
    now: SystemTime,
    age: Duration,
) -> Vec<std::path::PathBuf> {
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return removed;
    };
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| {
                now.duration_since(modified)
                    .is_ok_and(|elapsed| elapsed > age)
            });
        if stale
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && std::fs::remove_file(entry.path()).is_ok()
        {
            removed.push(entry.path());
        }
    }
    removed
}

/// The per-session records of which rules each session was handed, by
/// age ([`SESSION_RECORD_AGE`]). Takes no lock: a record that goes costs at
/// most a rule handed twice.
pub(crate) struct RuleSessions;

impl super::Collectable for RuleSessions {
    fn name(&self) -> &'static str {
        "rule sessions"
    }

    fn roots(&self) -> &'static [&'static str] {
        &["rules_sessions_dir"]
    }

    fn collect(&self, home: &uze_core::UzeHome) -> super::Collected {
        super::Collected::removed(
            self.name(),
            sweep_rule_sessions(
                &home.rules_sessions_dir(),
                SystemTime::now(),
                SESSION_RECORD_AGE,
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use uze_core::capability::Resource;
    use uze_core::exposure::{ExposureMechanism, ExposurePlan};
    use uze_core::router::HarnessCapabilities;

    /// A harness whose rules route needs the engine, and which hands back
    /// one artifact for the engine and one of setup's own.
    struct EngineHarness(&'static str);

    fn owned(selector: &str) -> ManagedArtifact {
        ManagedArtifact::IntegrationOwned {
            kind: "test-entry".to_owned(),
            selector: selector.to_owned(),
            detail: BTreeMap::new(),
        }
    }

    impl IntegrationPort for EngineHarness {
        fn id(&self) -> &'static str {
            self.0
        }

        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }

        fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
            ExposurePlan {
                route: CompatibilityRoute::Adaptable,
                mechanism: ExposureMechanism::Unsupported {
                    rationale: "rules only".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }

        fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
            Ok(None)
        }

        fn rules_route(&self) -> RulesRoute {
            RulesRoute::adapted("the test engine hands rules over")
        }

        fn attach_rules_engine(&self) -> Result<Vec<ManagedArtifact>> {
            Ok(vec![owned("engine-entry")])
        }

        fn setup_artifacts(&self) -> Vec<ManagedArtifact> {
            vec![owned("setup-entry")]
        }
    }

    #[test]
    fn a_delivered_engine_is_recorded_per_artifact_under_its_harness_and_selector() {
        let root = uze_testkit::temp::scratch("rules-engine-receipts");
        let home = UzeHome::at(root.join("uze"));
        let app = UzeApplication::new(home.clone(), Vec::new());
        let harness = EngineHarness("engine-harness");
        let bystander = EngineHarness("bystander");
        assert!(!app.rules_engine_delivered(&harness));

        let setup = app.deliver_rules_engine(&harness);

        assert!(setup.delivered, "{:?}", setup.error);
        let identities: Vec<(String, Option<String>)> =
            state::receipts(&home, Some(state::SETUP_OWNER))
                .unwrap()
                .into_iter()
                .map(|receipt| (receipt.integration, receipt.resource_identity))
                .collect();
        assert!(
            identities.contains(&(
                "engine-harness".to_owned(),
                Some("rules:engine-entry".to_owned())
            )),
            "{identities:?}"
        );
        assert!(
            identities.contains(&(
                "engine-harness".to_owned(),
                Some("setup:setup-entry".to_owned())
            )),
            "{identities:?}"
        );
        assert!(app.rules_engine_delivered(&harness));
        assert!(
            !app.rules_engine_delivered(&bystander),
            "another harness's receipt does not stand for this one"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// One that takes the rules with its launch, which cannot run here.
    struct Stopped;

    impl IntegrationPort for Stopped {
        fn id(&self) -> &'static str {
            "stopped"
        }

        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }

        fn exposure_plan(&self, resource: &Resource) -> ExposurePlan {
            EngineHarness("stopped").exposure_plan(resource)
        }

        fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
            Ok(None)
        }

        fn detect(&self) -> HarnessDetection {
            HarnessDetection {
                present: true,
                version: None,
            }
        }

        fn rules_route(&self) -> RulesRoute {
            RulesRoute::native("it reads the checkout's own")
        }

        fn takes_rules_with_the_launch(&self) -> bool {
            true
        }

        fn context_channel_unavailable(&self) -> Option<String> {
            Some("it is signed out; sign in".to_owned())
        }
    }

    #[test]
    fn a_harness_nothing_from_outside_reaches_is_named_once_there_is_a_rule_to_miss() {
        let scratch = uze_testkit::temp::TempDir::new("rules-engine-unreached");
        let home = UzeHome::at(scratch.join("uze"));
        let app = UzeApplication::new(home.clone(), vec![Box::new(Stopped)]);
        assert!(app.rules_engine_concerns().is_empty());

        let dots = home.dots_dir().join("acme");
        std::fs::create_dir_all(dots.join(".agents/rules")).unwrap();
        std::fs::write(dots.join("dots.yaml"), "projects: {}\n").unwrap();
        std::fs::write(
            dots.join(".agents/rules/ui.md"),
            "---\ntrigger: always_on\n---\nSay it.\n",
        )
        .unwrap();
        let said: Vec<String> = app
            .rules_engine_concerns()
            .into_iter()
            .map(|concern| concern.detail)
            .collect();
        assert_eq!(
            said,
            [
                "stopped: no rule of a plugin or a dots reaches it while it is signed out; \
                 sign in"
            ]
        );
    }

    #[test]
    fn a_session_record_exactly_as_old_as_the_limit_is_kept() {
        let dir = uze_testkit::temp::scratch("rules-sessions-boundary");
        let record = dir.join("session");
        std::fs::write(&record, "handed").unwrap();
        let written = std::fs::metadata(&record).unwrap().modified().unwrap();
        let age = Duration::from_secs(60);

        assert!(sweep_rule_sessions(&dir, written + age, age).is_empty());
        assert!(record.exists());
        assert_eq!(
            sweep_rule_sessions(&dir, written + age + Duration::from_secs(1), age),
            vec![record.clone()]
        );
        assert!(!record.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_rule_sessions_collector_answers_for_the_disposable_sessions_directory() {
        let roots = RuleSessions.roots();
        assert!(!roots.is_empty());
        for root in roots {
            assert!(
                UzeHome::owned_path(root).is_some_and(|owned| owned.disposable),
                "{root} is a disposable path the home names"
            );
        }
        assert!(!RuleSessions.name().is_empty());
    }

    #[test]
    fn a_missing_dependency_names_every_harness_the_engine_was_delivered_to() {
        let concern = unmet_dependency(&RequirementStatus::Missing, &["Claude Code", "Codex"])
            .expect("a delivered engine without its dependency is a concern");
        assert_eq!(concern.subject, "rules");
        assert!(
            concern.detail.contains("jq is not installed"),
            "{}",
            concern.detail
        );
        assert!(
            concern.detail.contains("Claude Code, Codex"),
            "{}",
            concern.detail
        );
    }
}
