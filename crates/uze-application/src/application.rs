//! Product-facing application boundary.
//!
//! CLI, TUI, and future presentation layers call this facade rather than
//! reaching into Store, integrations, vendor files, or lifecycle mechanics.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use uze_core::{
    DeclaredRef, PackageSource, Result, UzeError, UzeHome, UzeStore,
    acquisition::marketplace::Kind,
    capability::CapabilityKind,
    detection_cache::DetectionCache,
    exposure::{ExposureMechanism, ExposurePlan, PackageExposurePlan},
    integration::{
        AttachmentState, HarnessDetection, IntegrationPort, IntegrationStatus, PublicationStatus,
    },
    manifest::BUILT_IN_MARKETPLACE,
    provisioning::{
        ProcessRunner, ProvisionAction, ProvisionStatus, ProvisioningResult, SystemProcessRunner,
    },
    reconciliation::{
        PackageRemovalPlan, ReconciliationReport, reconcile_package, reconcile_package_with,
    },
    router::{CompatibilityRoute, HarnessCapabilities},
    state,
    store::StoredPackage,
    trust::{self, TrustOutcome, TrustRequest},
};
use uze_integrations::registry::IntegrationRegistry;

use crate::bootstrap;

mod agent_context;
mod authoring;
pub mod catalogue;
mod collection;
mod context;
mod doctor;
mod dots;
pub mod earlier;
mod extensions;
mod freshness;
mod harness_floor;
mod inspection_cache;
mod lifecycle;
mod machine_overview;
mod maintenance;
mod marketplace;
pub(crate) mod marketplace_catalogue;
pub mod memory;
mod notifications;
pub mod offers;
mod overview;
mod project_environment;
mod project_labels;
mod read_models;
mod repair;
mod requirements;
mod rules;
mod rules_engine;
mod runtime_shim;
mod schema;
pub mod services;
mod setup;
mod theme;
mod uninstall;

pub use agent_context::{AgentContextStatus, ResourceDelivery, UndeliveredReason};
pub use dots::{
    CarriedFile, CarriedFiles, ClonesAuthority, DotsInstalled, DotsMade, DotsProject, DotsService,
    DotsSummary, DotsToLose, MayLose, Moved, ProjectAdded, ProjectDots, ProjectOutcome,
    ProjectPlace, ProjectPlaced, UnsharedWork, follow,
};
pub use extensions::{
    Asker, CheckedExtension, Consented, DeclaredExtensionSummary, ExtensionCheckout,
    ExtensionCondition, ExtensionConsent, ExtensionCost, ExtensionLoad, ExtensionPlace,
    ExtensionReport, ExtensionRun, ExtensionRunner, ExtensionStanding, ExtensionState,
    FIXTURE_LIMIT, InstalledExtension, MEMORY_TARGET, MeasuredCost, MeasuredCosts,
    NEEDS_A_CHECKOUT, NotACheckout, Overlay as ExtensionOverlay, P95_TARGET, PreferenceRow,
    ProgramPin, RunOutcome, SourceData, Switched, WATCH_DEPTH, WATCH_ENTRIES, bytes_text,
    confinement, consent_key, enabled_per_project, extension_stamp, grant_meaning,
    needs_a_checkout, paths_digest, secrets_kept_in,
};
pub use read_models::*;
pub use requirements::{PackageRequirements, RequirementLine, RequirementStatus};
pub use rules::{ManifestSummary, NotARuleSummary, RuleSummary, RulesReport, TriggerCount};
pub use rules_engine::RulesSetup;
pub use setup::ProvisionRoute;
pub use theme::{GlyphSetSummary, ThemeSummary};
pub use uninstall::{
    BinaryOutcome, BinaryPlan, HarnessUninstall, HomeEntry, LeftBinary, ProjectWork, ReceiptFate,
    ReceiptUninstall, UninstallMode, UninstallPlan, UninstallReport, UnlandedCheckout,
};

pub use catalogue::{
    HealthCheck, HealthFinding, Inspection, Lane, REPAIR_COMMAND, Severity, Subject,
};
pub use collection::{Collectable, Collected, CollectionRecord, register_collector};
pub use maintenance::{MaintenanceOutcome, MaintenanceReport};
pub use overview::{
    ContextState, MarketplaceState, OverviewMarketplace, OverviewWorkspaceSummary,
    ProjectEnvironmentState, ProjectOverview,
};
use project_environment::ProjectEnvironmentPlan;
pub use project_environment::{
    DeclaredPluginHealth, DeclaredPlugins, Difference, HeldDifferently, InstallReport,
    InstalledProject, PluginRulesReport, PluginRulesStatus, RemoveProjectPluginReport, RuleCopies,
    RuleCopyFinding, UNREAD_FILE, UpdateOutcome, UpdateReport, UpdateScope,
};
pub use repair::{
    NoTerminalEndpoint, RepairEntry, RepairOutcome, RepairPlan, RepairReport, TerminalEndpoint,
};
pub use schema::{SchemaEntry, SchemaFinding};
pub use uze_core::anchor::AnchorKind;
pub use uze_core::rules::manifest::MANIFEST_FILE as RULES_MANIFEST_FILE;
pub use uze_core::rules::plugin::ManifestChange as RulesManifestChange;

pub struct UzeApplication {
    home: UzeHome,
    store: UzeStore,
    integrations: Vec<Box<dyn IntegrationPort>>,
    runner: Box<dyn ProcessRunner>,
    detection_cache: DetectionCache,
    inspection_cache: crate::application::inspection_cache::InspectionCache,
    marketplace_catalogues: marketplace_catalogue::MarketplaceCatalogues,
    /// Mirrors this command already brought up to date. One command asks a
    /// remote one question once: updating three plugins from one
    /// marketplace fetched it three times, a second apart.
    mirrors_fetched: std::sync::Mutex<Vec<PathBuf>>,
    /// The `uze` a project's portable `setup` and `gate` lines start from.
    uze: uze_core::subprocess::Uze,
}

impl UzeApplication {
    /// Starts one operation: what the last one fetched is not fresh for
    /// this one, whose own fetches are.
    pub(crate) fn begin_operation(&self) {
        if let Ok(mut fetched) = self.mirrors_fetched.lock() {
            fetched.clear();
        }
    }

    /// Production composition. The integration set comes from
    /// `IntegrationRegistry::builtin` — the one place that knows which
    /// harnesses exist; this layer only knows there are integrations.
    pub fn from_env(home: UzeHome) -> Result<Self> {
        let registry = IntegrationRegistry::builtin(&home)?;
        Ok(Self::new_with_runner(
            home,
            registry.into_inner(),
            Box::new(SystemProcessRunner),
        ))
    }

    /// Dependency-injected constructor for deterministic contract tests or
    /// embedded clients. It has the same application behavior as `from_env`.
    pub fn new(home: UzeHome, integrations: Vec<Box<dyn IntegrationPort>>) -> Self {
        Self::new_with_runner(home, integrations, Box::new(SystemProcessRunner))
    }

    /// Same production integration set as `from_env`, with an explicit
    /// process runner instead of the default `SystemProcessRunner`. For a
    /// caller that owns the terminal itself (the TUI's alternate screen), a
    /// vendor installer's inherited-output progress would otherwise print
    /// straight onto the real terminal and corrupt whatever is rendered
    /// there.
    pub fn from_env_with_runner(home: UzeHome, runner: Box<dyn ProcessRunner>) -> Result<Self> {
        let registry = IntegrationRegistry::builtin(&home)?;
        Ok(Self::new_with_runner(home, registry.into_inner(), runner))
    }

    /// Test and embedding composition point for the process runner used only
    /// by explicit harness provisioning. Package lifecycle remains entirely
    /// independent of process execution.
    pub fn new_with_runner(
        home: UzeHome,
        integrations: Vec<Box<dyn IntegrationPort>>,
        runner: Box<dyn ProcessRunner>,
    ) -> Self {
        Self {
            store: UzeStore::new(home.clone()),
            detection_cache: DetectionCache::new(&home),
            inspection_cache: inspection_cache::InspectionCache::new(&home),
            marketplace_catalogues: marketplace_catalogue::MarketplaceCatalogues::new(&home),
            mirrors_fetched: std::sync::Mutex::new(Vec::new()),
            uze: uze_core::subprocess::Uze::ThisProcess,
            home,
            integrations,
            runner,
        }
    }

    /// The same composition, with a project's portable lines started from
    /// `uze` rather than this process: for a client whose own process is
    /// not `uze`.
    pub fn with_uze(mut self, uze: PathBuf) -> Self {
        self.uze = uze_core::subprocess::Uze::At(uze);
        self
    }

    /// The cached path for `IntegrationPort::detect()`: an in-process hit
    /// or a still-fresh on-disk entry (see `detection_cache::
    /// DetectionCache`) is returned with no subprocess spawned; only a
    /// genuine cache miss falls through to a live probe, whose result is
    /// then written through both cache tiers for the next caller — in
    /// this run and in the next CLI invocation alike. Every internal
    /// caller on a path that should stay fast (see
    /// `specs/cli-performance/spec.md`) must go through this rather than
    /// `integration.detect()` directly.
    pub(crate) fn detect_cached(&self, integration: &dyn IntegrationPort) -> HarnessDetection {
        let id = integration.id();
        let candidates = integration.detection_program_candidates();
        if let Some(cached) = self.detection_cache.get(id, &candidates) {
            return cached;
        }
        let _span = tracing::info_span!("integration.detect", integration = id).entered();
        let live = integration.detect();
        self.detection_cache.put(id, &candidates, live.clone());
        live
    }

    pub(crate) fn package_by_name(&self, name: &str) -> Result<StoredPackage> {
        // A plugin is addressable by its active local name (ADR-036) first —
        // its own bare plugin name unless an install-time alias resolved a
        // collision, in which case only one installed package ever answers
        // to a given name at all, so this can never be ambiguous. Falls
        // through to the qualified-id/bare-plugin-name lookup only for a
        // name nothing is currently active under (defensive: normal install
        // flows never leave two packages sharing a bare `plugin_name()`
        // with neither of them active under it).
        if let Some(id) = self.store.find_by_active_name(name)? {
            return self.store.package(&id);
        }
        let matches: Vec<_> = self
            .store
            .package_ids()?
            .into_iter()
            .filter(|id| id.as_str() == name || id.plugin_name() == name)
            .collect();
        match matches.as_slice() {
            [id] => self.store.package(id),
            [] => Err(UzeError::UnknownPackage(name.to_owned())),
            _ => Err(UzeError::ExposureUnavailable(format!(
                "plugin `{name}` is installed from multiple marketplaces; use `plugin@marketplace`"
            ))),
        }
    }

    /// The installed packages among `names` that carry only workspace
    /// extensions, each named as it was given.
    pub(crate) fn extensions_among<'a>(&self, names: impl Iterator<Item = &'a str>) -> Vec<String> {
        names
            .filter(|name| {
                self.package_by_name(name).is_ok_and(|package| {
                    uze_core::engine::package_resources(&package).is_ok_and(|resources| {
                        PackageKind::of(&package, &resources.iter().collect::<Vec<_>>())
                            == PackageKind::Extension
                    })
                })
            })
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn plugin_summary(&self, package: &StoredPackage) -> Result<PluginSummary> {
        let resources = uze_core::engine::package_resources(package)?;
        Ok(PluginSummary {
            id: package.id.as_str().to_owned(),
            kind: PackageKind::of(package, &resources.iter().collect::<Vec<_>>()),
            active_name: package.active_name.clone(),
            source: package.provenance.requested.display(),
            store_path: package.root.clone(),
            commit: match &package.provenance.resolved {
                uze_core::ResolvedSource::Git { commit, .. } => Some(commit.clone()),
                _ => None,
            },
            capability_count: resources.len(),
            freshness: self.freshness_of(package),
            installed_at_unix: package.written_at_unix(),
            requirement_gaps: self
                .requirement_check()
                .of(package)?
                .gaps()
                .cloned()
                .collect(),
            undelivered: state::undelivered(&self.home, package.id.as_str())?
                .into_iter()
                .map(|(integration, error)| UndeliveredHarness {
                    display_name: self.integration_named(&integration).map_or_else(
                        || integration.clone(),
                        |known| known.display_name().to_owned(),
                    ),
                    integration,
                    error,
                })
                .collect(),
        })
    }

    /// What the marketplace registered as `name` at `source` offers, from
    /// the catalogue cache (see `marketplace_catalogue`).
    pub(crate) fn catalogue(
        &self,
        name: &str,
        source: &PackageSource,
    ) -> Result<marketplace_catalogue::Catalogue> {
        self.marketplace_catalogues.read(name, source)
    }

    /// `catalogue`, for a reader that must answer without reaching a
    /// remote — every path a keystroke or a click is waiting on.
    pub(crate) fn catalogue_as_it_stands(
        &self,
        name: &str,
        source: &PackageSource,
    ) -> Result<marketplace_catalogue::Catalogue> {
        self.marketplace_catalogues.read_as_it_stands(name, source)
    }

    /// What the Store holds, read leniently: an unreadable registry lists as
    /// nothing. For listings only — anything that writes from the answer
    /// uses [`Self::installed_packages_checked`], since publishing "nothing"
    /// empties every harness's catalogue.
    pub(crate) fn installed_packages(&self) -> Vec<StoredPackage> {
        self.installed_packages_checked().unwrap_or_default()
    }

    pub(crate) fn installed_packages_checked(&self) -> Result<Vec<StoredPackage>> {
        self.store.packages()
    }

    /// The registered integration a person or a record names: by its stable
    /// id (`claude-code`), an alias people type (`claude`), or the label UZE
    /// shows back (`Claude Code`). There is deliberately no central list of
    /// vendors: an integration declares its own names, so registering one is
    /// the only step needed to make it selectable.
    pub(crate) fn integration_named(&self, name: &str) -> Option<&dyn IntegrationPort> {
        self.integrations
            .iter()
            .map(|integration| integration.as_ref())
            .find(|integration| {
                integration.id() == name
                    || integration.aliases().contains(&name)
                    || integration.display_name() == name
            })
    }

    pub(crate) fn resolve_integration_id(&self, requested: &str) -> Result<&'static str> {
        self.integration_named(requested)
            .map(|integration| integration.id())
            .ok_or_else(|| UzeError::UnknownHarness {
                requested: requested.to_owned(),
                known: self
                    .integrations
                    .iter()
                    .map(|integration| integration.id())
                    .collect::<Vec<_>>()
                    .join(", "),
            })
    }

    pub(crate) fn reconcile(&self, package_id: &str) -> ReconciliationReport {
        reconcile_package(&self.home, package_id, &self.integration_ports())
    }

    fn integration_ports(&self) -> Vec<&dyn IntegrationPort> {
        self.integrations
            .iter()
            .map(|integration| integration.as_ref() as &dyn IntegrationPort)
            .collect()
    }

    /// One receipt's inspection, a fresh `Matched` verdict served from the
    /// inspection cache as [`reconcile_cached_report`](Self::reconcile_cached_report)
    /// serves it, and a live one written back for the next reader.
    pub(crate) fn inspect_receipt_cached(
        &self,
        receipt: &uze_core::integration::AttachmentReceipt,
        integration: &dyn IntegrationPort,
    ) -> uze_core::integration::AttachmentInspection {
        let ledger_key = receipt.cache_key();
        let fingerprint = receipt.artifact.fingerprint();
        if let Some(cached) = self
            .inspection_cache
            .get(&ledger_key, fingerprint.as_deref())
        {
            return cached;
        }
        let live = integration.inspect_receipt(receipt);
        self.inspection_cache.put(&ledger_key, &live, fingerprint);
        live
    }

    /// The READ-ONLY cousin of `reconcile`: same report shape, but each
    /// receipt's `Matched` verdict may come from the inspection cache
    /// (ADR 018) instead of a live vendor-CLI probe. Anomalies are never
    /// cached, so the report's warnings are always fresh. This is for
    /// report/health surfaces only — removal planning and detach MUST keep
    /// going through [`reconcile`](Self::reconcile), whose live verdict is
    /// what makes ownership checks trustworthy.
    pub(crate) fn reconcile_cached_report(&self, package_id: &str) -> ReconciliationReport {
        reconcile_package_with(
            &self.home,
            package_id,
            &self.integration_ports(),
            |ledger_key, receipt, integration| {
                let fingerprint = receipt.artifact.fingerprint();
                if let Some(cached) = self
                    .inspection_cache
                    .get(ledger_key, fingerprint.as_deref())
                {
                    return cached;
                }
                let _span = tracing::info_span!(
                    "integration.inspect",
                    integration = %receipt.integration,
                    receipt = %ledger_key
                )
                .entered();
                let live = integration.inspect_receipt(receipt);
                self.inspection_cache.put(ledger_key, &live, fingerprint);
                live
            },
        )
    }
}

#[cfg(test)]
mod setup_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tracing_tests;
