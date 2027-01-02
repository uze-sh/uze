//! Bringing this machine's harnesses up: seeding the default plugins,
//! provisioning and preparing each detected harness, and `uze setup`.

use super::*;

/// How [`UzeApplication::setup_through`] reaches a harness's executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvisionRoute {
    /// The vendor's official route, which installs what is missing and
    /// updates what is not: `uze setup`, and the workspace's first-run
    /// chooser on a machine with no harness.
    Official,
    /// The executable already on this machine, verified by the version it
    /// answers and never updated: what the workspace does for a harness it
    /// finds installed but not set up, since opening it must not change
    /// anybody's tools behind their back.
    Existing,
}

/// The paths an earlier release wrote that no supported build reads and
/// nothing carries across: the retired list of the map
/// (`UzeHome::owned_paths`, retired and disposable), removed on the
/// bootstrap trigger, every command and `uze setup`. Takes no lock of its
/// own, as the bootstrap never did: nothing reads a retired path, so no
/// writer can race its removal, and a warm bootstrap writes nothing —
/// not even a lock's holder. `uze setup` removes it under the mutation
/// lock it already holds.
pub(crate) struct Retired;

/// The map's retired, disposable paths this collector removes by name:
/// one spelled with a placeholder is a family only its owner can list, and
/// its owner's collector removes it.
fn removed_by_name() -> impl Iterator<Item = &'static uze_core::home::OwnedPath> {
    UzeHome::disposable_paths().filter(|owned| {
        owned.standing == uze_core::home::Standing::Retired
            && !owned
                .pattern(&UzeHome::at("/"))
                .iter()
                .any(|segment| segment.contains('{'))
    })
}

impl Retired {
    /// What of the retired list — the map's retired, disposable paths — is
    /// still on this machine.
    fn present(home: &UzeHome) -> Vec<PathBuf> {
        removed_by_name()
            .map(|owned| owned.path(home))
            .filter(|path| std::fs::symlink_metadata(path).is_ok())
            .collect()
    }

    /// Removes what of the retired list is present.
    pub(crate) fn remove_present(home: &UzeHome) -> Vec<PathBuf> {
        Self::present(home)
            .into_iter()
            .filter(|retired| {
                let removed = super::collection::remove(retired);
                if removed {
                    tracing::info!(path = %retired.display(), "retired a record nothing reads");
                } else {
                    tracing::warn!(path = %retired.display(), "a retired record could not be removed");
                }
                removed
            })
            .collect()
    }
}

impl Collectable for Retired {
    fn name(&self) -> &'static str {
        "retired paths"
    }

    fn roots(&self) -> &'static [&'static str] {
        static ROOTS: std::sync::LazyLock<Vec<&'static str>> =
            std::sync::LazyLock::new(|| removed_by_name().map(|owned| owned.name).collect());
        &ROOTS
    }

    fn collect(&self, home: &UzeHome) -> Collected {
        Collected::removed(self.name(), Self::remove_present(home))
    }
}

impl UzeApplication {
    /// Ensures every plugin `bootstrap::DEFAULT_PLUGIN_IDS` names is present
    /// in the Store. Each default plugin's *first install* goes through the
    /// exact same lifecycle any other install does
    /// (`Plugins::install_materialized`), so Store, Engine, Router and every
    /// `IntegrationPort` stay unaware any of this is a "default" rather than
    /// an ordinary installed plugin.
    ///
    /// This is BOOTSTRAP, not UPDATE: an already-installed default plugin is
    /// never touched here, no matter how its content compares to the
    /// embedded marketplace snapshot — this runs on every CLI invocation
    /// (including read-only ones like `doctor`/`list`), and an observational
    /// command must not mutate installed plugin content. A newer snapshot is
    /// surfaced as `PluginSummary::update_available` (a pure read) for an
    /// explicit `Plugins::update` to act on later, not applied silently. The
    /// one exception is a plugin recorded under the marketplace's retired
    /// name, which is moved under `uze` once. See
    /// `docs/architecture/invariants.md`'s "Official marketplace" section.
    ///
    /// Idempotent. Returns `true` if it installed at least one Store entry.
    ///
    /// This is deliberately not called from `from_env`/`new` so contract
    /// tests can construct isolated worlds with no default plugins. The CLI
    /// (`src/main.rs`) and `setup` call this explicitly.
    ///
    /// A mutation lock another UZE holds skips the whole pass rather than
    /// failing the command it runs ahead of: the next command seeds instead.
    /// Nothing to seed or republish takes no lock at all, because taking one
    /// writes its holder's pid and a warm bootstrap writes nothing.
    pub fn ensure_default_plugins(&self) -> Result<bool> {
        self.retire_records_of_earlier_releases();
        if self.bootstrap_is_settled() {
            let _span = tracing::info_span!("bootstrap.ensure_default_plugins").entered();
            self.prepare_detected_integrations_reporting();
            return Ok(false);
        }
        let _mutation = match uze_core::persistence::MutationLock::acquire(&self.home) {
            Ok(mutation) => mutation,
            Err(UzeError::MutationInProgress { .. }) => return Ok(false),
            Err(error) => return Err(error),
        };
        self.ensure_default_plugins_locked()
    }

    /// Removes the records an earlier release kept that nothing reads any
    /// more: the owned map's retired, disposable paths. Runs ahead of every
    /// command with the seeding, so a machine sheds one the first time a
    /// build without its reader runs; costs one look at the disk once it is
    /// gone.
    pub(crate) fn retire_records_of_earlier_releases(&self) {
        Collectable::collect(&Retired, &self.home);
    }

    /// Every default plugin is in the Store and every derived view matches
    /// the installed set — read, never written.
    fn bootstrap_is_settled(&self) -> bool {
        let Ok(packages) = self.installed_packages_checked() else {
            return false;
        };
        let seeded = bootstrap::DEFAULT_PLUGIN_IDS.iter().all(|id| {
            let qualified = format!("{id}@{BUILT_IN_MARKETPLACE}");
            packages
                .iter()
                .any(|package| package.id.as_str() == qualified)
        });
        seeded
            && self.integrations.iter().all(|integration| {
                !matches!(
                    integration.publication(&packages),
                    PublicationStatus::Unpublished(_)
                )
            })
    }

    /// `ensure_default_plugins` for a caller already holding the mutation
    /// lock, which is not reentrant.
    fn ensure_default_plugins_locked(&self) -> Result<bool> {
        let _span = tracing::info_span!("bootstrap.ensure_default_plugins").entered();
        let mut installed_any = false;
        for &id in bootstrap::DEFAULT_PLUGIN_IDS {
            installed_any |= self.ensure_default_plugin_installed(id)?;
        }
        // Prepares detected harnesses (creating `~/.claude/skills` etc.) so a
        // harness detected since the last run does not wait for an explicit
        // `uze setup`.
        self.prepare_detected_integrations_reporting();
        // A Generated Native Package's own catalogue is written by
        // republishing, and a vendor CLI reading a missing one fails
        // outright. Only a view that no longer matches the installed set is
        // rewritten: this runs before every command, and rewriting every
        // catalogue (each a synced atomic write) to say what it already said
        // was most of what a read-only command cost.
        if let Ok(packages) = self.installed_packages_checked() {
            let _ = self.republish_unpublished(&packages);
        }
        Ok(installed_any)
    }

    /// Installs default plugin `id` if it is not already in the Store.
    /// Never touches an already-installed copy — see `ensure_default_plugins`.
    pub(crate) fn ensure_default_plugin_installed(&self, id: &str) -> Result<bool> {
        let already_installed = self
            .store
            .package_ids()?
            .iter()
            .any(|package_id| package_id.as_str() == format!("{id}@{BUILT_IN_MARKETPLACE}"));
        if already_installed {
            return Ok(false);
        }
        let materialized = bootstrap::materialize(Kind::Plugin, id)?;
        match self.plugins().install_materialized(
            materialized,
            BUILT_IN_MARKETPLACE,
            None,
            &trust::NoTrustAuthority,
            &uze_core::naming::NoNameCollisionAuthority,
            trust::SourceOrigin::Operator,
        ) {
            Ok(_) => Ok(true),
            Err(error) => {
                // Production resilience: a foreign-state failure on one
                // harness must not abort bootstrap for the others nor fail
                // the whole `setup` on a user's real machine. But "installed"
                // is a fact about the Store, not a consolation: trust can be
                // refused, a harness can refuse to be prepared, and the ingest
                // itself can fail, all of them before a byte is written. Ask
                // the Store instead of assuming.
                let installed = self.store.package_ids().is_ok_and(|ids| {
                    ids.iter().any(|package_id| {
                        package_id.as_str() == format!("{id}@{BUILT_IN_MARKETPLACE}")
                    })
                });
                tracing::warn!(
                    plugin = id,
                    installed,
                    error = %error,
                    "a default plugin could not be installed completely"
                );
                Ok(installed)
            }
        }
    }

    /// Runs only selected, detected setup routines. No integration knowledge
    /// leaks to the caller beyond stable ids and reported facts.
    ///
    /// Resilience contract (production environments): a single harness's
    /// attach or shim failure never aborts the whole `setup` run. Failures
    /// are collected per-harness into `SetupResult::attach_error` /
    /// `shim_error` and surfaced as warnings — the caller still gets a
    /// `Vec<SetupResult>` with one entry per harness, and `doctor` shows the
    /// same facts via reconciliation.
    pub fn setup(&self, requested: Option<&str>) -> Result<Vec<SetupResult>> {
        self.setup_through(requested, ProvisionRoute::Official)
    }

    /// [`setup`](Self::setup), reaching each harness's executable by
    /// `route`. Everything past provisioning — the record, the prepared
    /// harness, its plugins and its shim — is the same whichever route
    /// verified the executable, which is what makes a harness the
    /// workspace set up indistinguishable from one `uze setup` did.
    pub fn setup_through(
        &self,
        requested: Option<&str>,
        route: ProvisionRoute,
    ) -> Result<Vec<SetupResult>> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.home)?;
        Retired::remove_present(&self.home);
        // Seed the default marketplace plugins before any provisioning, so a
        // fresh `UZE_HOME` gets the Skill without a manual `uze add` and so
        // an updated binary heals its attachment on next `setup`.
        if let Err(error) = self.ensure_default_plugins_locked() {
            tracing::warn!(%error, "the default plugins could not be seeded");
        }
        let wanted = requested
            .map(|name| self.resolve_integration_id(name))
            .transpose()?;
        let mut results = self.provision_and_prepare_through(wanted, route);
        // `setup` is the documented way to repair a derived view that
        // failed to publish, so it always rebuilds them.
        self.republish_all_reporting();
        Collectable::collect(&rules_engine::RuleSessions, &self.home);
        for result in results.iter_mut().filter(|result| result.configured) {
            if let Some(integration) = self
                .integrations
                .iter()
                .find(|integration| integration.id() == result.integration)
            {
                match self.attach_stored_packages_to(integration.as_ref()) {
                    Ok(()) => {}
                    Err(error) => {
                        result.attach_error = Some(error.to_string());
                    }
                }
                result.rules = Some(self.deliver_rules_engine(integration.as_ref()));
                match self.ensure_runtime_shim(
                    integration.as_ref(),
                    result.provisioning.located_outside_path.as_deref(),
                ) {
                    Ok(shim) => result.runtime_shim = shim,
                    Err(error) => {
                        result.shim_error = Some(error.to_string());
                    }
                }
            }
        }
        Ok(results)
    }

    /// Explicit setup is the only path allowed to provision or update an
    /// executable. `add` deliberately calls only `prepare_detected_*`.
    ///
    /// One entry per harness whatever happens to it: a harness that fails
    /// to provision or to be prepared is reported as failed, never as the
    /// end of everybody else's setup.
    pub(crate) fn provision_and_prepare_through(
        &self,
        requested: Option<&str>,
        route: ProvisionRoute,
    ) -> Vec<SetupResult> {
        self.integrations
            .iter()
            .filter(|integration| requested.is_none_or(|id| integration.id() == id))
            .map(|integration| self.provision_and_prepare_one(integration.as_ref(), route))
            .collect()
    }

    fn provision_and_prepare_one(
        &self,
        integration: &dyn IntegrationPort,
        route: ProvisionRoute,
    ) -> SetupResult {
        let provisioning = {
            let _span = tracing::info_span!(
                "integration.provision",
                integration = integration.id(),
                ?route
            )
            .entered();
            match route {
                ProvisionRoute::Official => integration
                    .provision(self.runner.as_ref())
                    .unwrap_or_else(|error| {
                        ProvisioningResult::failed(
                            ProvisionAction::None,
                            "provision",
                            error.to_string(),
                        )
                    }),
                ProvisionRoute::Existing => {
                    let detection = self.detect_cached(integration);
                    if detection.present {
                        ProvisioningResult::verified(
                            ProvisionAction::None,
                            "existing-executable",
                            detection,
                        )
                    } else {
                        ProvisioningResult::blocked("not installed on this machine")
                    }
                }
            }
        };
        let prepared = state::record_provisioning(&self.home, integration.id(), &provisioning)
            .and_then(|()| {
                if provisioning.status != ProvisionStatus::Verified {
                    return Ok(());
                }
                integration.install(&self.home, &provisioning.detection)?;
                // Write-through (ADR 018 decision 3): `provision()`
                // already verified this result, so record it in the
                // cache directly instead of leaving the pre-action
                // entry to be caught later by a read-time fingerprint
                // check — a UZE-driven install/update has no stale
                // window, and no separate probe is spent to get that.
                self.detection_cache.put(
                    integration.id(),
                    &integration.detection_program_candidates(),
                    provisioning.detection.clone(),
                );
                Ok(())
            });
        let provisioning = match prepared {
            Ok(()) => provisioning,
            Err(error) => ProvisioningResult {
                status: ProvisionStatus::Failed,
                reason: Some(error.to_string()),
                ..provisioning
            },
        };
        SetupResult {
            integration: integration.id().to_owned(),
            detection: provisioning.detection.clone(),
            configured: provisioning.status == ProvisionStatus::Verified,
            provisioning,
            // Only explicit `setup()` wires up `ensure_runtime_shim` —
            // this helper also backs `add`'s implicit preparation,
            // which must never silently create a PATH shim.
            runtime_shim: None,
            attach_error: None,
            shim_error: None,
            rules: None,
        }
    }

    /// Prepares integrations only when their real executable is present.
    /// This is the shared bridge between explicit `setup` and implicit
    /// preparation during an install; neither presentation layer needs to
    /// know which directories/configuration an integration owns.
    ///
    /// Every detected harness is tried, so one refusing does not leave the
    /// harnesses after it unprepared; the first refusal is the answer.
    pub(crate) fn prepare_detected_integrations(&self) -> Result<()> {
        let mut first_refusal = None;
        for integration in &self.integrations {
            let detection = self.detect_cached(integration.as_ref());
            if detection.present {
                let _span =
                    tracing::debug_span!("integration.install", integration = integration.id())
                        .entered();
                match integration.install(&self.home, &detection) {
                    // What preparing wrote on no package's account (OpenCode's
                    // `uze` plugin) is owned from the moment it exists, so a
                    // purge finds it however the harness came to be prepared.
                    Ok(()) => {
                        if let Err(error) = self.record_setup_artifacts(integration.as_ref()) {
                            tracing::warn!(integration = integration.id(), %error, "setup's own delivery went unrecorded");
                        }
                    }
                    Err(error) => {
                        first_refusal.get_or_insert(error);
                    }
                }
            }
        }
        first_refusal.map_or(Ok(()), Err)
    }

    /// `prepare_detected_integrations` for a caller with no report to carry
    /// a refusal in: a harness that could not be prepared is still said, in
    /// the log, and `setup`/`doctor` surface it.
    fn prepare_detected_integrations_reporting(&self) {
        if let Err(error) = self.prepare_detected_integrations() {
            tracing::warn!(%error, "a detected harness could not be prepared");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plants every retired path removed by name, as an earlier release
    /// left it, and returns where each is.
    fn plant_retired(home: &UzeHome) -> Vec<PathBuf> {
        removed_by_name()
            .map(|owned| {
                let path = owned.path(home);
                if owned.form == uze_core::home::Form::Directory {
                    std::fs::create_dir_all(&path).unwrap();
                } else {
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    std::fs::write(&path, "left by an earlier release").unwrap();
                }
                path
            })
            .collect()
    }

    /// Every retired path is removed, and reported; a current record
    /// beside them stays.
    #[test]
    fn the_retired_collector_removes_every_retired_path_present() {
        let root = uze_testkit::temp::scratch("setup-retired");
        let home = UzeHome::at(&root);
        let mut planted = plant_retired(&home);
        assert!(!planted.is_empty(), "the map retires paths by name");
        std::fs::create_dir_all(home.config_path().parent().unwrap()).unwrap();
        std::fs::write(home.config_path(), "").unwrap();

        let collected = Retired.collect(&home);
        assert_eq!(collected.collector, Retired.name());
        let mut removed = collected.removed;
        removed.sort();
        planted.sort();
        planted.dedup();
        assert_eq!(removed, planted);
        assert!(
            planted
                .iter()
                .all(|path| std::fs::symlink_metadata(path).is_err())
        );
        assert!(home.config_path().exists(), "a current record stays");
        assert!(Retired.collect(&home).removed.is_empty(), "nothing left");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn every_command_retires_what_an_earlier_release_left() {
        let root = uze_testkit::temp::scratch("setup-retire-on-command");
        let home = UzeHome::at(&root);
        let planted = plant_retired(&home);
        UzeApplication::new(home, Vec::new()).retire_records_of_earlier_releases();
        assert!(
            planted
                .iter()
                .all(|path| std::fs::symlink_metadata(path).is_err())
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
