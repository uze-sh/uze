//! Machine health: `uze doctor`'s report, each harness's detail, and
//! `uze status` for one project.

use uze_core::{Result, integration::AttachmentState, state};

use super::services::Health;
use super::*;

impl Health<'_> {
    /// Full machine diagnostics: Store/state errors, harness detection,
    /// plugin summaries, and per-receipt attachment inspection. The
    /// inspection half is backed by:
    ///
    /// - the in-process + on-disk inspection cache for `Matched` verdicts
    ///   (ADR 018): steady-state runs are milliseconds;
    /// - always-live re-inspection for anomalies, so a warning is never
    ///   stale;
    /// - cache invalidation on every mutation, so a verdict never outlives
    ///   the change that produced the state it describes.
    ///
    /// The only slow path is a cold cache (one vendor-CLI probe per
    /// receipt), which is exactly the honest cost of the first evidence —
    /// paid once per TTL window, not on every screen.
    #[tracing::instrument(name = "health.report", skip_all)]
    pub fn report(&self) -> DoctorReport {
        let maintenance = self.maintain();
        let mut report = self.doctor_shell();
        let reconciliations: Vec<ReconciliationReport> = report
            .plugins
            .iter()
            .map(|plugin| self.0.reconcile_cached_report(&plugin.id))
            .collect();
        let (attachments, deliveries) = report
            .plugins
            .iter()
            .zip(&reconciliations)
            .map(
                |(plugin, reconciliation): (&PluginSummary, &ReconciliationReport)| {
                    let deliveries = PackageDeliveryHealth {
                        plugin: plugin.id.clone(),
                        harnesses: self.delivery_health(plugin, reconciliation),
                    };
                    let attachments = PackageManagedState {
                        plugin: plugin.id.clone(),
                        state: managed_state(reconciliation),
                        hooks: self.hook_health(reconciliation),
                    };
                    (attachments, deliveries)
                },
            )
            .unzip();
        report.attachments = attachments;
        report.deliveries = deliveries;
        report.maintenance = maintenance;
        report.health = self.observe(super::Inspection::Cached, &reconciliations);
        report
    }

    /// Per-package hook rows for `doctor`: every canonical hook group ×
    /// every harness, with the semantic verdict (native/adapted/degraded/
    /// unsupported), the exact guarantee that is weakened when it is, and
    /// the receipt-owned artifact and its attachment state when the hook is
    /// actually attached (ADR-033 / doctor spec: a degraded hook must be
    /// actionable, never hidden behind a healthy-native row).
    fn hook_health(&self, reconciliation: &ReconciliationReport) -> Vec<HookHealth> {
        use uze_core::{hook::PortableHook, store::PackageId};
        let Ok(id) = PackageId::from_qualified(
            &reconciliation.package_id,
            std::path::Path::new("plugin.json"),
        ) else {
            return Vec::new();
        };
        let Ok(resources) = self
            .0
            .store
            .package(&id)
            .and_then(|package| uze_core::engine::package_resources(&package))
        else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for resource in resources
            .iter()
            .filter(|resource| resource.capability.kind == CapabilityKind::Hook)
        {
            let Ok(hook) = serde_json::from_slice::<PortableHook>(&resource.capability.payload)
            else {
                continue;
            };
            let identity = resource.identity();
            for integration in &self.0.integrations {
                let plan = integration.exposure_plan(resource);
                let attached = reconciliation.receipts.iter().find(|entry| {
                    entry.receipt.integration == integration.id()
                        && entry.receipt.resource_identity.as_deref() == Some(identity.as_str())
                });
                rows.push(HookHealth {
                    hook: hook.id.clone(),
                    event: hook.event.abi_name().to_owned(),
                    harness: integration.id().to_owned(),
                    route: plan.route,
                    // A degraded or unsupported route must state the exact
                    // semantic loss, never hide it behind a healthy verdict.
                    weakened: match plan.route {
                        CompatibilityRoute::Degraded | CompatibilityRoute::Unsupported => {
                            match &plan.mechanism {
                                ExposureMechanism::Unsupported { rationale } => {
                                    Some(rationale.clone())
                                }
                                ExposureMechanism::Managed(_) => None,
                            }
                        }
                        _ => None,
                    },
                    delivery: hook_delivery_note(&plan.mechanism),
                    artifact: attached.map(|entry| entry.receipt.artifact.location()),
                    state: attached.map(|entry| entry.inspection.state),
                });
            }
        }
        rows.sort_by(|left, right| (&left.hook, &left.harness).cmp(&(&right.hook, &right.harness)));
        rows
    }

    /// Every detected harness a package was delivered to, its planned
    /// capabilities compared with the receipts that record them, their
    /// inspection, and what the integration knows the harness would not
    /// read. A harness the package is recorded as undelivered to is left
    /// to that record, which already says so.
    fn delivery_health(
        &self,
        plugin: &PluginSummary,
        reconciliation: &ReconciliationReport,
    ) -> Vec<HarnessDeliveryHealth> {
        let Ok(package) = self.0.package_by_name(&plugin.id) else {
            return Vec::new();
        };
        let Ok(resources) = uze_core::engine::package_resources(&package) else {
            return Vec::new();
        };
        let resources: Vec<_> = resources.iter().collect();
        self.0
            .integrations
            .iter()
            .map(|integration| integration.as_ref())
            .filter(|integration| {
                super::lifecycle::attach::delivers_to(&package, &resources, *integration)
            })
            .filter(|integration| self.0.detect_cached(*integration).present)
            .filter(|integration| {
                !plugin
                    .undelivered
                    .iter()
                    .any(|undelivered| undelivered.integration == integration.id())
            })
            .map(|integration| {
                let planned = self.0.plan_delivery_to(&package, &resources, integration);
                let held: Vec<_> = reconciliation
                    .receipts
                    .iter()
                    .filter(|entry| entry.receipt.integration == integration.id())
                    .collect();
                check_delivery(&package, &resources, integration, &planned, &held)
            })
            .collect()
    }

    /// Everything [`report`](Self::report) says except per-receipt
    /// attachment inspection, which it adds on top.
    fn doctor_shell(&self) -> DoctorReport {
        let package_ids = self.0.store.package_ids();
        let (store, plugins) = match package_ids {
            Ok(ids) => {
                let packages = ids
                    .into_iter()
                    .filter_map(|id| self.0.store.package(&id).ok())
                    .collect::<Vec<_>>();
                let inconsistencies = packages
                    .iter()
                    .filter_map(package_store_inconsistency)
                    .collect::<Vec<_>>();
                let health = if !inconsistencies.is_empty() {
                    StoreHealth::Blocked(inconsistencies.join("; "))
                } else {
                    match self.0.store.quarantined_registrations() {
                        Ok(quarantined) if !quarantined.is_empty() => {
                            StoreHealth::Quarantined(quarantined_sentences(&quarantined))
                        }
                        Ok(_) => StoreHealth::Ready,
                        Err(error) => StoreHealth::Blocked(error.to_string()),
                    }
                };
                (
                    health,
                    packages
                        .iter()
                        .filter_map(|package| self.0.plugin_summary(package).ok())
                        .collect(),
                )
            }
            Err(error) => (StoreHealth::Blocked(error.to_string()), Vec::new()),
        };
        let harnesses = self.harnesses();
        let ledger_error = state::receipts(&self.0.home, None)
            .err()
            .map(|error| error.to_string());
        // What UZE last observed about each harness is remembered, not
        // recorded: one it cannot read is discarded and observed again on
        // the next command. There is nothing for the operator to do about
        // it, so there is nothing to report.
        let provisioning_state_error = self
            .0
            .integrations
            .iter()
            .find_map(|integration| state::provisioning(&self.0.home, integration.id()).err())
            .map(|error| error.to_string());
        let found = uze_core::leftovers::set_aside(&self.0.home);
        let leftovers = UpgradeLeftovers {
            dangling: self
                .dangling_references()
                .into_iter()
                .map(|one| DanglingReferenceRecord {
                    path: one.path,
                    target: one.target,
                    remedy: uze_core::leftovers::DanglingReference::REMEDY,
                })
                .collect(),
            unregistered_packages: self.0.store.unregistered_directories().unwrap_or_default(),
            total: found.len(),
            set_aside: found
                .into_iter()
                .take(uze_core::leftovers::REPORTED)
                .map(|leftover| SetAsideRecord {
                    path: leftover.path,
                    set_aside_at_unix: leftover.set_aside_at_unix,
                    remedy: uze_core::leftovers::Leftover::REMEDY,
                })
                .collect(),
        };
        DoctorReport {
            uze_home: self.0.home.root().to_path_buf(),
            store,
            plugins,
            harnesses,
            attachments: Vec::new(),
            deliveries: Vec::new(),
            ledger_error,
            provisioning_state_error,
            leftovers,
            maintenance: MaintenanceReport::default(),
            git_found: uze_core::subprocess::program_on_path("git"),
            shell_refusal: uze_core::shell::remembered_refusal(&self.0.home),
            ssh_missing: uze_core::state::marketplace_list(&self.0.home)
                .unwrap_or_default()
                .iter()
                .any(|(_, record)| {
                    matches!(&record.source, uze_core::PackageSource::Git { url, .. }
                        if uze_core::acquisition::forge::reached_over_ssh(url))
                })
                && !uze_core::acquisition::git::ssh_available(),
            program_confinement: super::read_models::ProgramConfinement::of_this_machine(),
            extension_costs: self.0.extensions().measured_costs(),
            health: Vec::new(),
            collection: super::CollectionRecord::read(&self.0.home),
            machine_concerns: uze_platform::machine::concerns()
                .into_iter()
                .map(|concern| MachineConcern {
                    subject: concern.subject.to_owned(),
                    detail: concern.detail,
                })
                .chain(self.0.rules_engine_concerns())
                .collect(),
        }
    }

    /// Every registered harness's detection, setup, provisioning and
    /// delivery detail.
    #[tracing::instrument(name = "health.harnesses", skip_all)]
    pub fn harnesses(&self) -> Vec<HarnessHealth> {
        let installed = self.0.installed_packages();
        self.0
            .integrations
            .iter()
            .map(|integration| self.harness_row(integration.as_ref(), &installed))
            .collect()
    }

    /// One harness's row of [`harnesses`](Self::harnesses), found by any name
    /// [`UzeApplication::integration_named`] accepts.
    #[tracing::instrument(name = "health.harness", skip_all, fields(name = %name), err)]
    pub fn harness(&self, name: &str) -> Result<HarnessHealth> {
        let integration = self.0.integration_named(name).ok_or_else(|| {
            uze_core::UzeError::UnknownPackage(format!("harness `{name}` not found"))
        })?;
        Ok(self.harness_row(integration, &self.0.installed_packages()))
    }

    fn harness_row(
        &self,
        integration: &dyn IntegrationPort,
        installed: &[StoredPackage],
    ) -> HarnessHealth {
        let runtime_shim_active = self.0.runtime_shim_is_active(integration);
        let detection = self.0.detect_cached(integration);
        HarnessHealth {
            integration: integration.id().to_owned(),
            display_name: integration.display_name().to_owned(),
            description: integration.description().to_owned(),
            below_minimum: super::harness_floor::unmet(integration, &detection).map(str::to_owned),
            detection,
            setup: integration_status(integration.status(&self.0.home)),
            strategy: state::get(&self.0.home, integration.id())
                .ok()
                .flatten()
                .map(|record| record.strategy),
            provisioning: state::provisioning(&self.0.home, integration.id())
                .ok()
                .flatten(),
            // Observed, not remembered. A package can be installed and
            // reconciled while a harness still cannot see it, and that is
            // exactly the state this field exists to surface.
            publication: integration.publication(installed),
            capabilities: integration.capabilities(),
            runtime_shim_active,
            context_support: HarnessContextSupport::declared(
                integration,
                runtime_shim_active,
                self.0.rules_engine_delivered(integration),
            ),
            agent_context: agent_context_shortfall(integration),
        }
    }

    /// The human label for an integration id (`claude-code` → `Claude
    /// Code`), for text renders whose read models carry only the stable id.
    /// An id that belongs to no registered integration renders as itself —
    /// a label lookup must never fail a display.
    #[tracing::instrument(name = "health.integration_label", skip_all, fields(integration = %integration))]
    pub fn integration_label(&self, integration: &str) -> String {
        self.0.integration_named(integration).map_or_else(
            || integration.to_owned(),
            |candidate| candidate.display_name().to_owned(),
        )
    }

    /// `uze status` outside a project: this machine's packages, from where
    /// and their freshness — the machine read model the spec asks for. The
    /// absence of a project is an answer, never a fault, so this is a
    /// report like any other rather than `status`'s project view with the
    /// project half blank.
    #[tracing::instrument(name = "health.machine_status", skip_all, err)]
    pub fn machine_status(&self) -> Result<MachineStatusReport> {
        let packages = self.0.plugins().list()?;
        Ok(MachineStatusReport {
            packages,
            held_back: held_back_notes(self.0, None),
            extensions: self.0.extensions().reports(None),
        })
    }

    /// What `uze status` answers inside a project: the package manager's
    /// report, and what the workspace adds about the commands its policy
    /// runs. One computation for every surface that shows it.
    #[tracing::instrument(name = "health.project_status", skip_all, fields(project_root = %project_root.display()), err)]
    pub fn project_status(&self, project_root: &std::path::Path) -> Result<ProjectStatus> {
        let report = self.status(project_root)?;
        let workspace = self.0.workspace();
        Ok(ProjectStatus {
            dots: self.0.dots().of_project(project_root),
            steps_not_spelled_here: workspace.steps_not_spelled_here(project_root),
            steps_only_in_sh: workspace.steps_only_in_sh(project_root),
            commands_awaiting_approval: workspace.commands_awaiting_approval(&report.root),
            extensions: {
                let extensions = self.0.extensions();
                let here = extensions.place_here(project_root).unwrap_or_else(|| {
                    super::ExtensionPlace::without_checkout(
                        crate::project_root_of(&report.root),
                        super::NotACheckout::Gone(project_root.to_path_buf()),
                    )
                });
                extensions.reports(Some(&here))
            },
            report,
        })
    }

    #[tracing::instrument(name = "health.status", skip_all, fields(project_root = %project_root.display()), err)]
    pub fn status(&self, project_root: &std::path::Path) -> Result<StatusReport> {
        let context = self.0.context().inspect(project_root)?;
        let installed = self.0.store.package_ids()?.len();
        let agents_md = context
            .canonical
            .join(uze_core::project_context::AGENTS_MD_FILE_NAME);
        let harnesses = self
            .0
            .integrations
            .iter()
            .map(|integration| {
                let integration = integration.as_ref();
                let detection = self.0.detect_cached(integration);
                let context_delivery = context
                    .harnesses
                    .iter()
                    .find(|harness| harness.integration == integration.id())
                    .map(|harness| harness.delivery.clone());
                // Only a harness on this machine is asked: one that is not
                // here reads nothing, and has no agents to give context to.
                let detected = |finding: &dyn Fn() -> Option<String>| {
                    detection.present.then(finding).flatten()
                };
                StatusHarness {
                    integration: integration.id().to_owned(),
                    display_name: integration.display_name().to_owned(),
                    context: context_delivery,
                    context_unread: detected(&|| {
                        integration.context_unread(&context.canonical, &agents_md)
                    }),
                    agent_context: detected(&|| agent_context_shortfall(integration)),
                    outdated: super::harness_floor::sentence(integration, &detection),
                    rules: detection.present.then(|| {
                        let route = integration.rules_route();
                        StatusRulesRoute {
                            route: match route.route {
                                uze_core::router::CompatibilityRoute::Native => "native",
                                uze_core::router::CompatibilityRoute::Unsupported => "unsupported",
                                _ => "engine",
                            },
                            in_part_with_the_launch: integration.takes_rules_with_the_launch(),
                            reason: route.reason,
                        }
                    }),
                }
            })
            .collect();
        let mut issues: Vec<String> = Vec::new();
        // Read out of the sources the inspection already observed rather
        // than asked of the filesystem again: `status` and `agent context
        // inspect` must never disagree about whether the file is there.
        let instructions = context
            .sources
            .iter()
            .find(|source| source.file_name == uze_core::project_context::AGENTS_MD_FILE_NAME)
            .map_or_else(
                || InstructionsFile {
                    path: context
                        .canonical
                        .join(uze_core::project_context::AGENTS_MD_FILE_NAME),
                    exists: false,
                },
                |source| InstructionsFile {
                    path: source.path.clone(),
                    exists: source.exists,
                },
            );
        let declared_plugins = self.0.project().declared_plugins(project_root);
        // The plan is where the declaration is compared with the machine;
        // status shows what it found rather than asking the same questions a
        // second way. A project with no manifest answers `clear`.
        let drift = self
            .0
            .project()
            .plan(project_root)
            .map(|plan| EnvironmentDrift::from(&plan))
            .unwrap_or_default();
        let rules = self
            .0
            .project()
            .rules(&context.canonical)
            .map_err(|error| issues.push(format!("rules: {error}")))
            .ok();
        let plugin_rules = self.0.project().plugin_rules(project_root);
        Ok(StatusReport {
            rules,
            plugin_rules,
            root: context.canonical.clone(),
            instructions,
            drift,
            portability: context.portability,
            harnesses,
            packages_installed: installed,
            declared_plugins,
            issues,
            held_back: held_back_notes(self.0, None),
            memory: self.0.memory().report_at(&context.canonical),
        })
    }
}

fn integration_status(status: IntegrationStatus) -> String {
    match status {
        IntegrationStatus::NotConfigured => "not configured",
        IntegrationStatus::InstalledUnverified => "installed / unverified",
        IntegrationStatus::InstalledVerified => "installed / verified",
    }
    .to_owned()
}

/// A package whose bytes are there but unreadable as a package. One whose
/// bytes are gone altogether is missing its bytes, which the health
/// catalogue reports apart and which blocks nothing.
fn package_store_inconsistency(package: &StoredPackage) -> Option<String> {
    if !package.root.is_dir() {
        return None;
    }
    if !package.manifest.is_file() {
        return Some(format!(
            "package `{}` plugin.json is missing",
            package.id.as_str()
        ));
    }
    None
}

/// Why an agent the workspace launches on `integration` is not given its
/// context invisibly, if it is not: no channel at all, or one that cannot
/// run on this machine right now.
pub(crate) fn agent_context_shortfall(integration: &dyn IntegrationPort) -> Option<String> {
    const FIRST_TURN: &str = "each new conversation is pointed at its instructions (and a \
         switched agent's briefing) by a visible first turn, and no memory is given";
    if let Some(reason) = integration.context_channel_unavailable() {
        return Some(format!(
            "agent context does not reach it invisibly ({reason}): {FIRST_TURN}"
        ));
    }
    integration
        .context_channel()
        .is_degraded()
        .then(|| format!("agent context does not reach it invisibly: {FIRST_TURN}"))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use uze_core::{
        PackageSource, UzeHome,
        exposure::ExposurePlan,
        integration::{
            AttachmentInspection, AttachmentReceipt, AttachmentState, HarnessDetection,
            ManagedArtifact,
        },
        router::HarnessCapabilities,
        state,
        store::PackageId,
        trust::AlwaysTrust,
    };

    use super::*;

    /// An integration that counts every `inspect_receipt` call and reports
    /// a configurable verdict. The matcher-vs-anomaly distinction is what
    /// the inspection cache depends on (ADR 018): Matched is cached,
    /// anomalies are always re-inspected.
    struct CountingInspection {
        inspected: Arc<AtomicUsize>,
        verdict: AttachmentState,
    }

    impl CountingInspection {
        fn counting(verdict: AttachmentState) -> (Self, Arc<AtomicUsize>) {
            let inspected = Arc::new(AtomicUsize::new(0));
            (
                Self {
                    inspected: inspected.clone(),
                    verdict,
                },
                inspected,
            )
        }
    }
    impl IntegrationPort for CountingInspection {
        fn id(&self) -> &'static str {
            "counting"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            ExposurePlan {
                route: uze_core::router::CompatibilityRoute::Unsupported,
                mechanism: uze_core::exposure::ExposureMechanism::Unsupported {
                    rationale: "test does not attach".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }
        fn detect(&self) -> HarnessDetection {
            HarnessDetection::default()
        }
        fn inspect_receipt(&self, _receipt: &AttachmentReceipt) -> AttachmentInspection {
            self.inspected.fetch_add(1, Ordering::SeqCst);
            AttachmentInspection {
                state: self.verdict,
                reason: "test".to_owned(),
            }
        }
    }

    /// A harness detected at `version` whose integration needs `1.3.4`.
    struct Floored {
        version: Option<&'static str>,
    }
    impl IntegrationPort for Floored {
        fn id(&self) -> &'static str {
            "floored"
        }
        fn display_name(&self) -> &'static str {
            "Floored"
        }
        fn minimum_version(&self) -> Option<&'static str> {
            Some("1.3.4")
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            ExposurePlan {
                route: uze_core::router::CompatibilityRoute::Unsupported,
                mechanism: uze_core::exposure::ExposureMechanism::Unsupported {
                    rationale: "test does not attach".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }
        fn detect(&self) -> HarnessDetection {
            HarnessDetection {
                present: true,
                version: self.version.map(str::to_owned),
            }
        }
    }

    fn floored(version: Option<&'static str>) -> (UzeApplication, std::path::PathBuf) {
        let base = uze_testkit::temp::scratch("doctor-floor");
        let app = UzeApplication::new(
            UzeHome::at(base.join("home")),
            vec![Box::new(Floored { version })],
        );
        (app, base)
    }

    #[test]
    fn a_harness_below_its_floor_is_named_with_the_version_it_needs() {
        let (app, base) = floored(Some("1.3.3"));
        let project = base.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("agents.yaml"), "{}\n").unwrap();

        let harness = app.health().harness("floored").unwrap();
        assert_eq!(harness.below_minimum.as_deref(), Some("1.3.4"));

        let outdated = app.health().status(&project).unwrap().harnesses[0]
            .outdated
            .clone()
            .unwrap_or_default();
        assert!(
            outdated.starts_with("Floored 1.3.3 is older than 1.3.4"),
            "{outdated:?}"
        );
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn a_harness_at_its_floor_or_unreadable_is_not_reported() {
        for version in [Some("1.3.4"), Some("2.0.0"), Some("nightly"), None] {
            let (app, base) = floored(version);
            let project = base.join("project");
            fs::create_dir_all(&project).unwrap();
            fs::write(project.join("agents.yaml"), "{}\n").unwrap();
            assert_eq!(app.health().harness("floored").unwrap().below_minimum, None);
            let status = app.health().status(&project).unwrap();
            assert!(
                !status
                    .issues
                    .iter()
                    .any(|issue| issue.contains("oldest version")),
                "{version:?}: {:?}",
                status.issues
            );
            assert_eq!(status.harnesses[0].outdated, None, "{version:?}");
            fs::remove_dir_all(&base).ok();
        }
    }

    fn write_plugin(root: &Path, name: &str) {
        let dir = root.join(name);
        fs::create_dir_all(dir.join("skills/uze-test")).unwrap();
        fs::write(dir.join("plugin.json"), format!(r#"{{"name": "{name}"}}"#)).unwrap();
        fs::write(dir.join("skills/uze-test/SKILL.md"), "# Test skill\n").unwrap();
    }

    /// An app whose only integration is a fresh counting one sharing the
    /// same `Arc` — so "another invocation" (a new `UzeApplication`) still
    /// observes every live `inspect_receipt` call.
    fn app_with_counter(
        home: &UzeHome,
        inspected: &Arc<AtomicUsize>,
        verdict: AttachmentState,
    ) -> UzeApplication {
        UzeApplication::new(
            home.clone(),
            vec![Box::new(CountingInspection {
                inspected: inspected.clone(),
                verdict,
            })],
        )
    }

    /// The published alpha wrote `provenance` as `"source"`, and one such
    /// entry used to fail the whole registry parse — `doctor` then said
    /// `Blocked("failed to parse JSON in …")`, a serde error with no remedy,
    /// while `plugin list`, `plugin remove` and `install` all died too. The
    /// readable packages now survive, and the entry that does not is named
    /// with what to do about it.
    #[test]
    fn doctor_names_an_unreadable_registration_and_its_remedy() {
        let base = uze_testkit::temp::scratch("doctor-quarantine");
        let home = UzeHome::at(base.join("home"));
        let inspected = Arc::new(AtomicUsize::new(0));
        let app = app_with_counter(&home, &inspected, AttachmentState::Matched);
        write_plugin(&base, "flow");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: base.join("flow"),
                },
                &AlwaysTrust,
            )
            .unwrap();

        let mut registry: serde_json::Value =
            serde_json::from_slice(&fs::read(home.registry_path()).unwrap()).unwrap();
        registry["packages"]["old@local"] = serde_json::json!({
            "source": {
                "requested": { "LOCAL": { "path": "/tmp/old" } },
                "resolved": { "LOCAL": { "path": "/tmp/old" } }
            },
            "active_name": null
        });
        fs::write(home.registry_path(), registry.to_string()).unwrap();

        let report = app.health().report();

        let StoreHealth::Quarantined(entries) = &report.store else {
            panic!(
                "an unreadable entry must be a named state, got {:?}",
                report.store
            );
        };
        assert_eq!(entries.len(), 1);
        assert!(entries[0].starts_with("old@local: "), "{}", entries[0]);
        assert!(
            entries[0].contains(uze_core::store::QuarantinedRegistration::REMEDY),
            "the report must carry the way out: {}",
            entries[0]
        );
        assert!(
            report
                .plugins
                .iter()
                .any(|plugin| plugin.id == "flow@local"),
            "the readable package must survive its unreadable sibling"
        );
        assert!(
            !format!("{}", report.store).contains("Quarantined("),
            "the rendered state must be a sentence, not a Debug dump"
        );
        fs::remove_dir_all(&base).ok();
    }

    /// A harness here, whose project rules take `route` and whose agent
    /// context arrives through `channel`, unless `unavailable` says why not.
    struct Channelled {
        route: uze_core::router::CompatibilityRoute,
        channel: uze_core::integration::ContextChannel,
        unavailable: Option<&'static str>,
    }

    impl Channelled {
        fn native() -> Self {
            Self {
                route: uze_core::router::CompatibilityRoute::Native,
                channel: uze_core::integration::ContextChannel::Directory,
                unavailable: None,
            }
        }
    }

    impl IntegrationPort for Channelled {
        fn id(&self) -> &'static str {
            "channelled"
        }
        fn display_name(&self) -> &'static str {
            "Channelled"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            panic!("nothing is delivered")
        }
        fn detect(&self) -> HarnessDetection {
            HarnessDetection {
                present: true,
                version: None,
            }
        }
        fn rules_route(&self) -> uze_core::integration::RulesRoute {
            uze_core::integration::RulesRoute {
                route: self.route,
                reason: "measured".to_owned(),
            }
        }
        fn context_delivery(&self) -> uze_core::integration::ContextDelivery {
            uze_core::integration::ContextDelivery::Native { files: &[] }
        }
        fn context_channel(&self) -> uze_core::integration::ContextChannel {
            self.channel
        }
        fn context_channel_unavailable(&self) -> Option<String> {
            self.unavailable.map(str::to_owned)
        }
    }

    #[test]
    fn agent_context_falls_short_only_without_an_invisible_channel_that_runs_here() {
        assert_eq!(agent_context_shortfall(&Channelled::native()), None);
        let visible = Channelled {
            channel: uze_core::integration::ContextChannel::FirstTurn,
            ..Channelled::native()
        };
        assert!(
            agent_context_shortfall(&visible).is_some_and(|why| why.contains("first turn")),
            "a harness with only the visible first turn says so"
        );
        let switched_off = Channelled {
            unavailable: Some("its hooks are switched off"),
            ..Channelled::native()
        };
        assert!(
            agent_context_shortfall(&switched_off)
                .is_some_and(|why| why.contains("its hooks are switched off")),
            "a channel that cannot run here names why"
        );
    }

    #[test]
    fn the_setup_state_reads_as_words_distinct_for_each_state() {
        let words = [
            integration_status(IntegrationStatus::NotConfigured),
            integration_status(IntegrationStatus::InstalledUnverified),
            integration_status(IntegrationStatus::InstalledVerified),
        ];
        assert_eq!(words[0], "not configured");
        assert!(words[1].contains("unverified"), "{words:?}");
        assert!(words[2].contains("verified") && !words[2].contains("unverified"));
    }

    #[test]
    fn a_harness_is_labelled_by_its_display_name_and_an_unknown_id_as_itself() {
        let base = uze_testkit::temp::scratch("doctor-label");
        let app = UzeApplication::new(
            UzeHome::at(base.join("home")),
            vec![Box::new(Channelled::native())],
        );
        assert_eq!(app.health().integration_label("channelled"), "Channelled");
        assert_eq!(app.health().integration_label("elsewhere"), "elsewhere");
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn a_package_without_its_manifest_blocks_the_store_and_one_without_bytes_does_not() {
        let base = uze_testkit::temp::scratch("doctor-store");
        let app = UzeApplication::new(UzeHome::at(base.join("home")), Vec::new());
        write_plugin(&base, "flow");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: base.join("flow"),
                },
                &AlwaysTrust,
            )
            .unwrap();
        let package = app.installed_packages().remove(0);
        assert_eq!(package_store_inconsistency(&package), None);
        assert!(
            matches!(app.health().report().store, StoreHealth::Ready),
            "a healthy store with no unreadable registration is ready"
        );

        fs::remove_file(&package.manifest).unwrap();
        assert!(
            package_store_inconsistency(&package).is_some_and(|why| why.contains("plugin.json")),
            "bytes that are not a package name what is missing"
        );

        fs::remove_dir_all(&package.root).unwrap();
        assert_eq!(
            package_store_inconsistency(&package),
            None,
            "bytes gone altogether are the health catalogue's to report"
        );
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn status_reads_the_instructions_context_and_rules_route_of_each_detected_harness() {
        for (route, said) in [
            (uze_core::router::CompatibilityRoute::Native, "native"),
            (
                uze_core::router::CompatibilityRoute::Unsupported,
                "unsupported",
            ),
            (uze_core::router::CompatibilityRoute::Adaptable, "engine"),
        ] {
            let base = uze_testkit::temp::scratch("doctor-status-route");
            let app = UzeApplication::new(
                UzeHome::at(base.join("home")),
                vec![Box::new(Channelled {
                    route,
                    ..Channelled::native()
                })],
            );
            let project = base.join("project");
            fs::create_dir_all(&project).unwrap();
            fs::write(project.join("agents.yaml"), "{}\n").unwrap();
            fs::write(project.join("AGENTS.md"), "# Instructions\n").unwrap();

            let status = app.health().status(&project).unwrap();
            assert!(status.instructions.exists, "AGENTS.md is there");
            let harness = &status.harnesses[0];
            assert_eq!(harness.rules.as_ref().map(|rules| rules.route), Some(said));
            assert!(
                harness.context.is_some(),
                "the context delivery found for this harness is its own"
            );
            fs::remove_dir_all(&base).ok();
        }
    }

    /// A harness here that holds back, until the person acts in it, the
    /// first resource each receipt serves.
    struct Holding;

    impl IntegrationPort for Holding {
        fn id(&self) -> &'static str {
            "holding"
        }
        fn display_name(&self) -> &'static str {
            "Holding"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            ExposurePlan {
                route: uze_core::router::CompatibilityRoute::Unsupported,
                mechanism: uze_core::exposure::ExposureMechanism::Unsupported {
                    rationale: "test does not attach".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }
        fn detect(&self) -> HarnessDetection {
            HarnessDetection {
                present: true,
                version: None,
            }
        }
        fn held_back(
            &self,
            _package: &StoredPackage,
            _receipt: &AttachmentReceipt,
            served: &[&uze_core::capability::Resource],
        ) -> Vec<uze_core::integration::HeldBack> {
            served
                .first()
                .map(|resource| uze_core::integration::HeldBack {
                    capability: resource.identity(),
                    action: "approve it in the harness".to_owned(),
                })
                .into_iter()
                .collect()
        }
    }

    #[test]
    fn what_a_detected_harness_holds_back_is_noted_for_its_own_receipts_by_name() {
        let base = uze_testkit::temp::scratch("doctor-held-back");
        let home = UzeHome::at(base.join("home"));
        let app = UzeApplication::new(home.clone(), vec![Box::new(Holding)]);
        for name in ["flow", "std"] {
            write_plugin(&base, name);
            app.plugins()
                .add(
                    PackageSource::Local {
                        path: base.join(name),
                    },
                    &AlwaysTrust,
                )
                .unwrap();
        }
        for package in app.installed_packages() {
            let resources = uze_core::engine::package_resources(&package).unwrap();
            // Another harness's receipt, for one package only, is not this
            // harness's to judge.
            let integrations: &[&str] = if package.id.as_str() == "flow@local" {
                &["holding", "elsewhere"]
            } else {
                &["holding"]
            };
            for integration in integrations {
                state::record_receipt(
                    &home,
                    AttachmentReceipt {
                        package_id: package.id.as_str().to_owned(),
                        resource_identity: Some(resources[0].identity()),
                        integration: (*integration).to_owned(),
                        artifact: ManagedArtifact::IntegrationOwned {
                            kind: "test".to_owned(),
                            selector: (*integration).to_owned(),
                            detail: BTreeMap::default(),
                        },
                    },
                )
                .unwrap();
            }
        }

        let every = held_back_notes(&app, None);
        assert_eq!(
            every
                .iter()
                .map(|note| note.plugin.as_str())
                .collect::<Vec<_>>(),
            ["flow@local", "std@local"],
            "one note per receipt of the detected harness: {every:?}"
        );
        assert!(every.iter().all(|note| note.harness == "Holding"));
        assert!(
            every
                .iter()
                .all(|note| note.name == "SKILL.md" && note.capability != note.name),
            "named by its resource's own name, not its identity: {every:?}"
        );
        let flow = held_back_notes(&app, Some("flow@local"));
        assert_eq!(flow.len(), 1, "{flow:?}");
        assert_eq!(flow[0].plugin, "flow@local");
        fs::remove_dir_all(&base).ok();
    }

    /// A harness whose skills are discovered in `root`.
    struct Discovering {
        root: std::path::PathBuf,
    }

    impl IntegrationPort for Discovering {
        fn id(&self) -> &'static str {
            "discovering"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            panic!("nothing is delivered")
        }
        fn skill_discovery_root(&self) -> Option<std::path::PathBuf> {
            Some(self.root.clone())
        }
    }

    // A symbolic link, which Windows lets an ordinary account make only in
    // developer mode.
    #[cfg(unix)]
    #[test]
    fn a_reference_into_the_home_at_something_gone_is_dangling_unless_a_receipt_claims_it() {
        let base = uze_testkit::temp::scratch("doctor-dangling");
        let home = UzeHome::at(base.join("home"));
        let skills = base.join("skills");
        fs::create_dir_all(&skills).unwrap();
        fs::create_dir_all(home.root()).unwrap();
        let app = UzeApplication::new(
            home.clone(),
            vec![Box::new(Discovering {
                root: skills.clone(),
            })],
        );
        let stale = skills.join("stale");
        std::os::unix::fs::symlink(home.root().join("gone"), &stale).unwrap();

        let found = app.health().dangling_references();
        assert_eq!(
            found
                .iter()
                .map(|reference| reference.path.clone())
                .collect::<Vec<_>>(),
            vec![stale.clone()]
        );

        state::record_receipt(
            &home,
            AttachmentReceipt {
                package_id: "flow@local".to_owned(),
                resource_identity: None,
                integration: "discovering".to_owned(),
                artifact: ManagedArtifact::SymlinkReference {
                    path: stale.clone(),
                    target: home.root().join("gone"),
                },
            },
        )
        .unwrap();
        assert!(
            app.health().dangling_references().is_empty(),
            "a reference a receipt claims is the receipt's to judge"
        );
        fs::remove_dir_all(&base).ok();
    }

    /// A harness here whose plan for every capability is unsupported, with
    /// why.
    struct Hookless;

    impl IntegrationPort for Hookless {
        fn id(&self) -> &'static str {
            "hookless"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &uze_core::capability::Resource) -> ExposurePlan {
            ExposurePlan {
                route: uze_core::router::CompatibilityRoute::Unsupported,
                mechanism: uze_core::exposure::ExposureMechanism::Unsupported {
                    rationale: "this harness runs no hooks".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }
    }

    /// A hook a harness cannot run is a row that says what is lost, and a
    /// hook attached there shows the artifact its own receipt owns.
    #[test]
    fn each_hook_is_a_row_per_harness_naming_what_is_weakened_and_its_own_receipt() {
        let base = uze_testkit::temp::scratch("doctor-hooks");
        let home = UzeHome::at(base.join("home"));
        let app = UzeApplication::new(home.clone(), vec![Box::new(Hookless)]);
        let source = base.join("guarded");
        fs::create_dir_all(source.join("scripts")).unwrap();
        fs::write(
            source.join("plugin.json"),
            serde_json::json!({ "name": "guarded" }).to_string(),
        )
        .unwrap();
        fs::write(source.join("scripts/guard"), "exit 0\n").unwrap();
        let hook = serde_json::json!({ "type": "command", "command": "scripts/guard", "args": [], "timeout": 10 });
        let group = serde_json::json!({ "id": "guard", "matcher": "shell", "hooks": [hook] });
        fs::write(
            source.join("hooks.json"),
            serde_json::json!({ "hooks": { "PreToolUse": [group] } }).to_string(),
        )
        .unwrap();
        app.plugins()
            .add(PackageSource::Local { path: source }, &AlwaysTrust)
            .unwrap();
        let package = app.installed_packages().remove(0);
        let hook_identity = uze_core::engine::package_resources(&package)
            .unwrap()
            .into_iter()
            .find(|resource| resource.capability.kind == CapabilityKind::Hook)
            .expect("the package carries a hook")
            .identity();
        // Another receipt of the same harness, recorded first, that is not
        // the hook's.
        for (identity, path) in [(None, "package-link"), (Some(hook_identity), "hook-link")] {
            state::record_receipt(
                &home,
                AttachmentReceipt {
                    package_id: package.id.as_str().to_owned(),
                    resource_identity: identity,
                    integration: "hookless".to_owned(),
                    artifact: ManagedArtifact::SymlinkReference {
                        path: base.join(path),
                        target: base.join("target"),
                    },
                },
            )
            .unwrap();
        }

        let report = app.health().report();
        let hooks = &report.attachments[0].hooks;
        let [row] = hooks.as_slice() else {
            panic!("one hook on one harness: {hooks:?}");
        };
        assert_eq!(row.harness, "hookless");
        assert_eq!(row.weakened.as_deref(), Some("this harness runs no hooks"));
        assert_eq!(
            row.artifact.as_deref(),
            Some(base.join("hook-link").as_path())
        );
        assert!(row.state.is_some());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn matched_inspection_is_cached_across_instances() {
        let base = uze_testkit::temp::scratch("fast-vs-deep");
        let home = UzeHome::at(base.join("home"));
        let inspected = Arc::new(AtomicUsize::new(0));
        let app = UzeApplication::new(
            home.clone(),
            vec![Box::new(CountingInspection {
                inspected: inspected.clone(),
                verdict: AttachmentState::Matched,
            })],
        );
        let package_root = base.join("flow");
        write_plugin(&base, "flow");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: package_root.clone(),
                },
                &AlwaysTrust,
            )
            .unwrap();
        let package_id =
            PackageId::from_plugin_name("flow", &package_root.join("plugin.json")).unwrap();
        state::record_receipt(
            &home,
            AttachmentReceipt {
                package_id: package_id.as_str().to_owned(),
                resource_identity: None,
                integration: "counting".to_owned(),
                artifact: ManagedArtifact::IntegrationOwned {
                    kind: "test".to_owned(),
                    selector: "flow".to_owned(),
                    detail: BTreeMap::default(),
                },
            },
        )
        .unwrap();

        let first = app.health().report();
        assert_eq!(first.attachments.len(), 1);
        assert_eq!(inspected.load(Ordering::SeqCst), 1, "one cold inspection");

        // Same instance: the in-process tier serves the verdict.
        let _ = app.health().report();
        assert_eq!(inspected.load(Ordering::SeqCst), 1);

        // A fresh instance (e.g. the next TUI refresh): the on-disk tier
        // serves it — no vendor CLI re-spawned.
        let fresh = app_with_counter(&home, &inspected, AttachmentState::Matched);
        let _ = fresh.health().report();
        assert_eq!(
            inspected.load(Ordering::SeqCst),
            1,
            "second invocation must not re-inspect a fresh Matched verdict"
        );
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn anomalies_are_never_cached_and_reinspected_every_time() {
        let base = uze_testkit::temp::scratch("anomaly");
        let home = UzeHome::at(base.join("home"));
        let (integration, inspected) = CountingInspection::counting(AttachmentState::Drifted);
        let app = UzeApplication::new(home.clone(), vec![Box::new(integration)]);
        let package_root = base.join("flow");
        write_plugin(&base, "flow");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: package_root.clone(),
                },
                &AlwaysTrust,
            )
            .unwrap();
        let package_id =
            PackageId::from_plugin_name("flow", &package_root.join("plugin.json")).unwrap();
        state::record_receipt(
            &home,
            AttachmentReceipt {
                package_id: package_id.as_str().to_owned(),
                resource_identity: None,
                integration: "counting".to_owned(),
                artifact: ManagedArtifact::IntegrationOwned {
                    kind: "test".to_owned(),
                    selector: "flow".to_owned(),
                    detail: BTreeMap::default(),
                },
            },
        )
        .unwrap();

        let report = app.health().report();
        assert_eq!(report.attachments[0].state.drifted, 1);
        assert_eq!(inspected.load(Ordering::SeqCst), 1);
        let _ = app.health().report();
        assert_eq!(
            inspected.load(Ordering::SeqCst),
            2,
            "a drifted verdict must be re-checked live on every read"
        );
        // And it never persisted: a fresh instance re-inspects too.
        let fresh = app_with_counter(&home, &inspected, AttachmentState::Drifted);
        let _ = fresh.health().report();
        assert_eq!(inspected.load(Ordering::SeqCst), 3);
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn installation_invalidates_the_inspection_cache() {
        let base = uze_testkit::temp::scratch("invalidate-on-install");
        let home = UzeHome::at(base.join("home"));
        let (integration, inspected) = CountingInspection::counting(AttachmentState::Matched);
        let app = UzeApplication::new(home.clone(), vec![Box::new(integration)]);
        let package_root = base.join("flow");
        write_plugin(&base, "flow");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: package_root.clone(),
                },
                &AlwaysTrust,
            )
            .unwrap();
        let package_id =
            PackageId::from_plugin_name("flow", &package_root.join("plugin.json")).unwrap();
        state::record_receipt(
            &home,
            AttachmentReceipt {
                package_id: package_id.as_str().to_owned(),
                resource_identity: None,
                integration: "counting".to_owned(),
                artifact: ManagedArtifact::IntegrationOwned {
                    kind: "test".to_owned(),
                    selector: "flow".to_owned(),
                    detail: BTreeMap::default(),
                },
            },
        )
        .unwrap();

        let _ = app.health().report();
        assert_eq!(inspected.load(Ordering::SeqCst), 1);

        // Installing another package is a mutation: cached verdicts must
        // not outlive it.
        write_plugin(&base, "std");
        app.plugins()
            .add(
                PackageSource::Local {
                    path: base.join("std"),
                },
                &AlwaysTrust,
            )
            .unwrap();
        let _ = app.health().report();
        assert_eq!(
            inspected.load(Ordering::SeqCst),
            2,
            "a mutation must invalidate cached inspection verdicts"
        );
        fs::remove_dir_all(&base).ok();
    }
}

impl UzeApplication {
    /// Whether the shim the workspace launches this harness through exists.
    /// A file check, never a walk of the operator's `PATH`: the shim belongs
    /// to the workspace, which puts the shims first in its own panes, and a
    /// harness started from any other shell is its own binary by design.
    pub(super) fn runtime_shim_is_active(&self, integration: &dyn IntegrationPort) -> bool {
        if !integration.supports_runtime_integration() {
            return true;
        }
        self.home.shim_path(integration.shim_name()).is_file()
    }
}

/// One sentence per unreadable registration, each carrying the remedy.
///
/// A registration this UZE cannot read is why a package the operator
/// installed is suddenly absent from `plugin list` — the one thing `doctor`
/// must not leave them to guess at, and the reason this is reported as a
/// named state rather than as the serde error that produced it.
fn quarantined_sentences(entries: &[uze_core::store::QuarantinedRegistration]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| {
            format!(
                "{}: {} — {}",
                entry.id,
                entry.reason,
                uze_core::store::QuarantinedRegistration::REMEDY
            )
        })
        .collect()
}

/// What a person needs to know about how a hook actually reaches its
/// harness: the generated wrapper keeps working without UZE, but it needs
/// its own system dependency present.
fn hook_delivery_note(mechanism: &ExposureMechanism) -> Option<String> {
    let ExposureMechanism::Managed(uze_core::integration::ManagedArtifact::HookConfigEntry {
        wrapper,
        ..
    }) = mechanism
    else {
        return None;
    };
    let dependency = uze_core::hook::WRAPPER_DEPENDENCY;
    (!uze_core::subprocess::program_on_path(dependency)).then(|| {
        format!(
            "the delivered wrapper at {} needs `{dependency}`, which is not installed",
            wrapper.display()
        )
    })
}

#[cfg(test)]
mod delivery_note_tests {
    use super::*;

    fn managed(wrapper: &str) -> ExposureMechanism {
        ExposureMechanism::Managed(uze_core::integration::ManagedArtifact::HookConfigEntry {
            config_file: std::path::PathBuf::from("/config/settings.json"),
            entry_name: "demo:protect".to_owned(),
            event: uze_core::hook::HookEvent::PreToolUse,
            expected: "{}".to_owned(),
            wrapper: std::path::PathBuf::from(wrapper),
        })
    }

    #[test]
    fn doctor_names_the_route_and_the_dependency_a_delivered_hook_depends_on() {
        let note = hook_delivery_note(&managed("/state/hooks/exec"));
        if uze_core::subprocess::program_on_path(uze_core::hook::WRAPPER_DEPENDENCY) {
            assert_eq!(note, None, "a native delivery with its dependency is quiet");
        } else {
            assert!(
                note.is_some_and(|note| note.contains(uze_core::hook::WRAPPER_DEPENDENCY)),
                "a wrapper whose dependency is missing must say so"
            );
        }

        assert_eq!(
            hook_delivery_note(&ExposureMechanism::Unsupported {
                rationale: "no route".to_owned()
            }),
            None,
            "an unsupported hook has no delivery to describe"
        );
    }
}

impl Health<'_> {
    /// Every reference in a skill discovery root that points into
    /// `$UZE_HOME` at something gone and that no receipt claims: what an
    /// earlier build's linked delivery leaves behind once its target moved,
    /// holding a name the current delivery needs. `IntegrationPort`
    /// deliberately exposes no directory listing beyond this one.
    pub(crate) fn dangling_references(&self) -> Vec<uze_core::leftovers::DanglingReference> {
        let roots: Vec<std::path::PathBuf> = self
            .0
            .integrations
            .iter()
            .filter_map(|integration| integration.skill_discovery_root())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if roots.is_empty() {
            return Vec::new();
        }
        let claimed = state::receipts(&self.0.home, None)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|receipt| match receipt.artifact {
                uze_core::integration::ManagedArtifact::SymlinkReference { path, .. } => Some(path),
                _ => None,
            })
            .collect();
        uze_core::leftovers::dangling_references(&self.0.home, &roots, &claimed)
    }
}

/// One harness's expected capabilities against what it holds.
fn check_delivery(
    package: &StoredPackage,
    resources: &[&uze_core::capability::Resource],
    integration: &dyn IntegrationPort,
    planned: &super::lifecycle::effective::PlannedDelivery,
    held: &[&uze_core::reconciliation::ReconciledReceipt],
) -> HarnessDeliveryHealth {
    let expected: Vec<&CapabilityDelivery> = planned.expected().collect();
    let name_of = |capability: &CapabilityDelivery| {
        capability
            .exposed_name
            .clone()
            .unwrap_or_else(|| capability.identity.clone())
    };
    let resource_of = |identity: &str| {
        resources
            .iter()
            .copied()
            .find(|resource| resource.identity() == identity)
    };
    let mut findings = Vec::new();
    let mut failing = std::collections::BTreeSet::new();
    // What the harness makes of a delivery whose receipt matched: what it
    // would not load, and what it holds back until the operator acts.
    let harness_reading =
        |entry: &uze_core::reconciliation::ReconciledReceipt,
         served: &[&CapabilityDelivery],
         findings: &mut Vec<DeliveryFinding>,
         failing: &mut std::collections::BTreeSet<String>| {
            let served_resources: Vec<_> = served
                .iter()
                .filter_map(|capability| resource_of(&capability.identity))
                .collect();
            for one in integration.unreadable(package, &entry.receipt, &served_resources) {
                let capability = served
                    .iter()
                    .find(|capability| capability.identity == one.capability)
                    .map_or_else(|| one.capability.clone(), |capability| name_of(capability));
                failing.insert(one.capability);
                findings.push(DeliveryFinding {
                    capability,
                    kind: DeliveryFindingKind::Unreadable,
                    detail: one.reason,
                });
            }
            for one in integration.held_back(package, &entry.receipt, &served_resources) {
                // Named as its author named it (a hook's id), the name the
                // harness's own review shows beside its command.
                let capability = resource_of(&one.capability).map_or_else(
                    || one.capability.clone(),
                    uze_core::capability::Resource::name,
                );
                failing.insert(one.capability);
                findings.push(DeliveryFinding {
                    capability,
                    kind: DeliveryFindingKind::HeldBack,
                    detail: one.action,
                });
            }
        };
    let inspected = |entry: &uze_core::reconciliation::ReconciledReceipt| {
        let kind = match entry.inspection.state {
            AttachmentState::Matched => return None,
            AttachmentState::Missing => DeliveryFindingKind::Missing,
            _ => DeliveryFindingKind::Unhealthy,
        };
        Some((
            kind,
            format!(
                "{:?} at {}: {}",
                entry.inspection.state,
                entry.receipt.artifact.location().display(),
                entry.inspection.reason
            ),
        ))
    };

    let packaged: Vec<&CapabilityDelivery> = expected
        .iter()
        .copied()
        .filter(|capability| capability.provided_by_package)
        .collect();
    if !packaged.is_empty() {
        let entry = held
            .iter()
            .copied()
            .find(|entry| entry.receipt.resource_identity.is_none());
        let problem = match entry {
            None => Some((
                DeliveryFindingKind::Missing,
                "no delivery of the package is recorded for this harness".to_owned(),
            )),
            Some(entry) => inspected(entry),
        };
        match (problem, entry) {
            (Some((kind, detail)), _) => {
                for capability in &packaged {
                    failing.insert(capability.identity.clone());
                    findings.push(DeliveryFinding {
                        capability: name_of(capability),
                        kind,
                        detail: detail.clone(),
                    });
                }
            }
            (None, Some(entry)) => harness_reading(entry, &packaged, &mut findings, &mut failing),
            (None, None) => {}
        }
    }
    for capability in expected
        .iter()
        .copied()
        .filter(|capability| !capability.provided_by_package)
    {
        let Some(entry) = held.iter().copied().find(|entry| {
            entry.receipt.resource_identity.as_deref() == Some(capability.identity.as_str())
        }) else {
            failing.insert(capability.identity.clone());
            findings.push(DeliveryFinding {
                capability: name_of(capability),
                kind: DeliveryFindingKind::Missing,
                detail: "no delivery of it is recorded for this harness".to_owned(),
            });
            continue;
        };
        if let (Some(wanted), Some(found)) = (
            capability.exposed_name.as_deref(),
            entry.receipt.artifact.exposure_name(),
        ) && !entry.receipt.artifact.is_named(wanted)
        {
            failing.insert(capability.identity.clone());
            findings.push(DeliveryFinding {
                capability: wanted.to_owned(),
                kind: DeliveryFindingKind::Renamed,
                detail: format!("delivered as `{found}`"),
            });
        }
        match inspected(entry) {
            Some((kind, detail)) => {
                failing.insert(capability.identity.clone());
                findings.push(DeliveryFinding {
                    capability: name_of(capability),
                    kind,
                    detail,
                });
            }
            None => harness_reading(entry, &[capability], &mut findings, &mut failing),
        }
    }
    HarnessDeliveryHealth {
        integration: integration.id().to_owned(),
        display_name: integration.display_name().to_owned(),
        expected: expected.len(),
        present: expected
            .iter()
            .filter(|capability| !failing.contains(&capability.identity))
            .count(),
        findings,
    }
}

/// Every delivered capability a detected harness holds back until the
/// person acts in it, of every package or of `plugin` alone. Asked of each receipt's own integration, which
/// reads the harness's record of the person's decision — files, never a
/// process — so `status` keeps its budget.
pub(crate) fn held_back_notes(app: &UzeApplication, plugin: Option<&str>) -> Vec<HeldBackNote> {
    let Ok(receipts) = state::receipts(&app.home, None) else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    for integration in app
        .integrations
        .iter()
        .map(|integration| integration.as_ref())
        .filter(|integration| app.detect_cached(*integration).present)
    {
        for receipt in receipts.iter().filter(|receipt| {
            receipt.integration == integration.id()
                && plugin.is_none_or(|plugin| receipt.package_id == plugin)
        }) {
            let Ok(package) = app.package_by_name(&receipt.package_id) else {
                continue;
            };
            let Ok(resources) = uze_core::engine::package_resources(&package) else {
                continue;
            };
            let served: Vec<_> = resources
                .iter()
                .filter(|resource| {
                    receipt
                        .resource_identity
                        .as_deref()
                        .is_none_or(|identity| resource.identity() == identity)
                })
                .collect();
            for one in integration.held_back(&package, receipt, &served) {
                let name = served
                    .iter()
                    .find(|resource| resource.identity() == one.capability)
                    .map_or_else(|| one.capability.clone(), |resource| resource.name());
                notes.push(HeldBackNote {
                    harness: integration.display_name().to_owned(),
                    plugin: receipt.package_id.clone(),
                    name,
                    capability: one.capability,
                    action: one.action,
                });
            }
        }
    }
    notes
}
