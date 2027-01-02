//! The product-facing read models `UzeApplication` hands to the CLI and the
//! TUI, and the queries that build them.
//!
//! These types are the crate's public vocabulary: re-exported from
//! `application` for `src/` to name.

use uze_core::{
    Result,
    integration::{ContextDelivery, IntegrationPort, ProjectResourceRoute, SetupShortfall},
    project_context::AgentsDirectoryResource,
    provisioning::ProvisioningResult,
};

use super::services::Plugins;
use super::*;

impl Plugins<'_> {
    #[tracing::instrument(name = "plugins.list", skip_all, err)]
    pub fn list(&self) -> Result<Vec<PluginSummary>> {
        self.0
            .store
            .package_ids()?
            .into_iter()
            .map(|id| self.0.plugin_summary(&self.0.store.package(&id)?))
            .collect()
    }

    /// Every requirement of the installed plugin named `id`, met or not,
    /// checked against this machine now.
    #[tracing::instrument(name = "plugins.requirements", skip_all, fields(id = %id), err)]
    pub fn requirements(&self, id: &str) -> Result<super::PackageRequirements> {
        let package = self.0.package_by_name(id)?;
        self.0.requirement_check().of(&package)
    }

    #[tracing::instrument(name = "plugins.inspect", skip_all, fields(id = %id), err)]
    pub fn inspect(&self, id: &str) -> Result<PluginInspection> {
        self.inspect_on(id, None)
    }

    /// [`inspect_on`](Self::inspect_on), with the declared extensions the
    /// plugin carries judged for where an agent stands (`here`), or for the
    /// machine with `None`.
    #[tracing::instrument(name = "plugins.inspect_in", skip_all, fields(id = %id), err)]
    pub fn inspect_in(
        &self,
        id: &str,
        harness: Option<&str>,
        here: Option<&super::ExtensionPlace>,
    ) -> Result<PluginInspection> {
        let mut inspection = self.inspect_on(id, harness)?;
        inspection.extensions = self
            .0
            .extensions()
            .reports(here)
            .into_iter()
            .filter(|report| report.plugin_id() == inspection.plugin.id)
            .collect();
        inspection.extensions_project = here.map(|here| here.root.clone());
        Ok(inspection)
    }

    /// [`inspect`](Self::inspect) narrowed to one harness, named any way
    /// [`UzeApplication::integration_named`] accepts. Attaches nothing and
    /// starts no harness: the plans are computed from the Store and the
    /// ledger alone.
    #[tracing::instrument(name = "plugins.inspect_on", skip_all, fields(id = %id), err)]
    pub fn inspect_on(&self, id: &str, harness: Option<&str>) -> Result<PluginInspection> {
        let package = self.0.package_by_name(id)?;
        let only = harness
            .map(|name| {
                self.0
                    .integration_named(name)
                    .map(|integration| integration.id())
                    .ok_or_else(|| {
                        uze_core::UzeError::UnknownPackage(format!("harness `{name}` not found"))
                    })
            })
            .transpose()?;
        let resources = uze_core::engine::package_resources(&package)?;
        let resources: Vec<_> = resources.iter().collect();
        let deliveries = self
            .0
            .integrations
            .iter()
            .filter(|integration| {
                super::lifecycle::attach::delivers_to(&package, &resources, integration.as_ref())
            })
            .filter(|integration| only.is_none_or(|only| integration.id() == only))
            .map(|integration| {
                let integration = integration.as_ref();
                let planned = self.0.plan_delivery_to(&package, &resources, integration);
                HarnessDelivery {
                    integration: integration.id().to_owned(),
                    display_name: integration.display_name().to_owned(),
                    detected: self.0.detect_cached(integration).present,
                    package_plan: planned.package_plan,
                    route: planned.route,
                    capabilities: planned.capabilities,
                    shortfalls: planned
                        .shortfalls
                        .into_iter()
                        .map(CapabilityShortfallReport::from)
                        .collect(),
                    withheld: integration.withheld_paths(&package),
                }
            })
            .collect();
        let reconciliation = self.0.reconcile_cached_report(package.id.as_str());
        Ok(PluginInspection {
            revision: self.0.installed_revision(&package),
            plugin: self.0.plugin_summary(&package)?,
            capabilities: resources
                .iter()
                .map(|resource| plugin_capability(resource))
                .collect(),
            declared_extensions: self
                .0
                .extensions()
                .declared_by(package.id.marketplace(), package.id.plugin_name()),
            deliveries,
            managed_state: managed_state(&reconciliation),
            reconciliation,
            held_back: super::doctor::held_back_notes(self.0, Some(package.id.as_str())),
            extensions: Vec::new(),
            extensions_project: None,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PluginSummary {
    pub id: String,
    /// What a person reads it as: a plugin, or an extension when it carries
    /// only workspace extensions and reaches no harness.
    pub kind: PackageKind,
    /// The local name this plugin currently invokes under (ADR-036) — its
    /// own bare plugin name unless an install-time `alias` resolution gave
    /// it a different one to coexist with another marketplace's same-named
    /// plugin. Always present, never itself marketplace-qualified; `id`
    /// carries the real, marketplace-qualified identity (the origin).
    pub active_name: String,
    /// Human-facing description of where this package came from. Display
    /// only: the typed provenance stays in the registry, and nothing parses
    /// this back.
    pub source: String,
    pub store_path: PathBuf,
    /// The commit the package was installed from, when it came from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub capability_count: usize,
    /// Whether the one installed is the one that exists, and when that was
    /// last established.
    pub freshness: Freshness,
    /// When it was last installed or updated on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at_unix: Option<u64>,
    /// Every harness the package is installed for and could not be
    /// delivered to. Empty for a package every harness received.
    pub undelivered: Vec<UndeliveredHarness>,
    /// What the package needs from the machine and the machine lacks, each
    /// with the command that installs it. Empty when nothing is missing.
    pub requirement_gaps: Vec<super::RequirementLine>,
}

/// What a package is to the person reading about it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageKind {
    /// It carries something a harness reads.
    #[default]
    Plugin,
    /// It carries only workspace extensions: UZE's own, delivered to no
    /// harness.
    Extension,
}

impl PackageKind {
    /// The kind of `package`, whose harness capabilities are `resources`.
    pub(crate) fn of(package: &StoredPackage, resources: &[&uze_core::Resource]) -> Self {
        let extensions_only = !super::lifecycle::attach::reaches_a_harness(package, resources);
        if extensions_only {
            Self::Extension
        } else {
            Self::Plugin
        }
    }
}

/// One harness a package stayed installed without reaching, and the error
/// its delivery ended in.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct UndeliveredHarness {
    pub integration: String,
    /// The harness's own name, for a person reading the listing.
    pub display_name: String,
    pub error: String,
}

/// What UZE can say about whether an installed package is current.
///
/// Every surface reports one of these, and `NotChecked` must never be drawn
/// the way `UpToDate` is: "we have not looked" and "we looked and it is
/// current" are different facts, and collapsing them is what made
/// "Installed" mean both.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Freshness {
    pub state: FreshnessState,
    /// When the comparison behind `state` was made — for a marketplace,
    /// when its mirror was last brought up to date. `None` when nothing was
    /// compared, which is the only honest answer for `Unpinned` and
    /// `NotChecked`.
    pub established_at_unix: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FreshnessState {
    /// The installed revision is the one the marketplace's declared ref
    /// points at.
    UpToDate,
    /// A newer revision exists. `commits` is how many, when the history to
    /// count them is on this machine; `None` when it is not — a snapshot
    /// compared by content rather than by history, or a mirror whose
    /// history was rewritten under the pin. A distance that might be wrong
    /// is worse than no distance, and "there is something newer" is true
    /// either way.
    Behind { commits: Option<usize> },
    /// The marketplace is a checkout this machine develops: its working
    /// tree is what exists, so "newer" means nothing.
    Linked { checkout: PathBuf },
    /// Nothing to compare against — a package installed straight from a
    /// path or a URL, which belongs to no marketplace catalogue. Distinct
    /// from `NotChecked`: there is no question to answer, rather than an
    /// answer UZE does not have.
    Unpinned,
    /// UZE has not established it, or tried and could not. Never a guess.
    NotChecked,
}

impl Freshness {
    pub fn not_checked() -> Self {
        Self {
            state: FreshnessState::NotChecked,
            established_at_unix: None,
        }
    }

    pub fn unpinned() -> Self {
        Self {
            state: FreshnessState::Unpinned,
            established_at_unix: None,
        }
    }

    /// Whether a newer revision exists — the one question every caller
    /// asking "is there an update" is really asking, answered without any
    /// of them re-deriving it from the state.
    pub fn behind(&self) -> bool {
        matches!(self.state, FreshnessState::Behind { .. })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PluginCapability {
    pub identity: String,
    pub name: String,
    pub kind: CapabilityKind,
    /// What a surface shows of it for a reader to look over before
    /// installing or while deciding what a plugin does. Not part of a JSON
    /// report, which names resources rather than reprinting them.
    #[serde(skip)]
    pub preview: CapabilityPreview,
}

/// One resource as a person reads it: where it sits in its package, and
/// its text — Markdown as written, a JSON definition laid out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CapabilityPreview {
    /// Relative to the package root: `skills/review/SKILL.md`.
    pub path: String,
    pub text: String,
}

/// What registering a marketplace did, and what it registered.
#[derive(Clone, Debug, Serialize)]
pub struct MarketplaceRegistration {
    /// `false` when the same repository was already registered.
    pub added: bool,
    /// What was typed resolved to — the full URL a short locator named, so
    /// a repository of the same name on the wrong host is visible now.
    pub identity: String,
    /// A local checkout with no `origin`: a project declaring it resolves
    /// on this machine and nowhere else.
    pub resolves_here_only: bool,
    /// The checkout on this machine its reads come from, `None` for a
    /// marketplace read from its remote. The identity alone reads as if
    /// the remote were what is read.
    pub checkout: Option<PathBuf>,
    /// The directory of the repository its catalogue sits in, `None` at the
    /// root.
    pub subpath: Option<PathBuf>,
    /// Reads follow the checkout's working tree rather than its commits.
    pub linked: bool,
}

impl MarketplaceRegistration {
    /// Where its catalogue is read from on this machine.
    pub fn place(&self) -> String {
        match (&self.checkout, &self.subpath) {
            (Some(checkout), Some(subpath)) => checkout.join(subpath).display().to_string(),
            (Some(checkout), None) => checkout.display().to_string(),
            (None, Some(subpath)) => format!("{}/{}", self.identity, subpath.display()),
            (None, None) => self.identity.clone(),
        }
    }

    /// What is read, and whether it follows a working tree or commits.
    pub fn reads(&self) -> String {
        let place = self.place();
        if self.linked {
            format!("Reads the working tree at {place} (linked)")
        } else {
            format!("Reads {place} at its commits (mirrored)")
        }
    }
}

/// A marketplace teardown's answer: what came off, what was blocked, and
/// whether the registry entry went with them. The record is removed last —
/// a blocked package keeps the marketplace registered, so the leftovers it
/// still holds stay reachable (`market remove` again once the block is
/// cleared).
#[derive(Clone, Debug, Serialize)]
pub struct MarketplaceRemovalReport {
    pub marketplace: String,
    pub removed: Vec<String>,
    pub blocked: Vec<BlockedPackageRemoval>,
    pub record_removed: bool,
}

/// One package the teardown could not take off the machine, and why.
#[derive(Clone, Debug, Serialize)]
pub struct BlockedPackageRemoval {
    pub package: String,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarketplaceSummary {
    pub name: String,
    pub source: String,
    /// Where this marketplace lives for a person: the manifest's
    /// `owner.url`, or its registered source when that is already a URL.
    /// `None` for one registered from a local path — there is nothing to
    /// open, and inventing a link is worse than admitting there is none.
    pub homepage: Option<String>,
    pub plugin_count: usize,
    /// The checkout this machine reads it from, when its operator
    /// develops it. Said out loud because it changes what every answer
    /// about this marketplace means: its plugins follow a working tree,
    /// and nothing pins from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_to: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarketplacePluginSummary {
    /// Which registered marketplace this plugin came from (`uze`
    /// for the embedded snapshot, or the name it was registered under via
    /// `marketplace add`). Needed once more than one marketplace can
    /// contribute plugins to the same list — see `Marketplace::plugins`.
    pub marketplace: String,
    pub name: String,
    pub description: Option<String>,
    pub keywords: Vec<String>,
    /// The marketplace entry's `category`, as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub installed: bool,
    /// The installed package's freshness. `NotChecked` when the plugin is
    /// not installed at all: there is nothing of it here to be current.
    pub freshness: Freshness,
    /// When the installed package was last installed or updated on this
    /// machine; `None` when it is not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at_unix: Option<u64>,
    /// Whether `bootstrap::DEFAULT_PLUGIN_IDS` installs this plugin on a
    /// fresh `UZE_HOME` — product policy, not a marketplace fact.
    pub is_default: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarketplacePluginDetail {
    pub summary: MarketplacePluginSummary,
    pub capabilities: Vec<PluginCapability>,
    /// See [`PluginInspection::declared_extensions`].
    #[serde(skip)]
    pub declared_extensions: Vec<crate::ExtensionIdentity>,
    /// When this plugin was last written in the marketplace that offers
    /// it — what you would be installing, and how old it is.
    pub revision: Option<Revision>,
}

/// One capability as a harness would receive it: the effective view
/// `uze inspect` shows, built by the same routing an install takes and
/// attaching nothing.
#[derive(Clone, Debug, Serialize)]
pub struct CapabilityDelivery {
    pub identity: String,
    pub kind: CapabilityKind,
    pub provided_by_package: bool,
    /// The capability's own plan, for one not provided by the package.
    pub plan: Option<ExposurePlan>,
    /// The name a session sees it under. `None` for a capability the
    /// harness gives no name of its own.
    pub exposed_name: Option<String>,
    /// How it reaches the harness: `Unsupported` when nothing would be
    /// attached for it.
    pub route: CompatibilityRoute,
    /// Where it lands: the artifact its own delivery writes, or the
    /// package entry that carries it.
    pub location: Option<PathBuf>,
    pub evidence: String,
    /// Why it would not be delivered at all: a name something UZE does not
    /// own already holds.
    pub blocked: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HarnessDelivery {
    pub integration: String,
    /// The name a person recognizes (`IntegrationPort::display_name`) —
    /// display only, mirrors `HarnessHealth::display_name`.
    pub display_name: String,
    /// Whether the harness is on this machine. An install delivers only to
    /// one that is; the plan of one that is not is what it would receive.
    pub detected: bool,
    pub package_plan: Option<PackageExposurePlan>,
    /// The route an install takes to this harness, in the words the
    /// install report uses.
    pub route: DeliveryRoute,
    pub capabilities: Vec<CapabilityDelivery>,
    /// Every capability that reaches the harness short of native, exactly
    /// as the install report lists it.
    pub shortfalls: Vec<CapabilityShortfallReport>,
    /// Paths of the package this harness would load as components no
    /// canonical capability defines, and so never receives.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub withheld: Vec<uze_core::integration::WithheldPath>,
}

/// When a plugin was last written, as something a person can place in
/// time.
///
/// The freshness state says *whether* there is something newer; this says
/// how old the thing in front of you is. Answered for a plugin that is
/// merely on offer too — "should I install this, or is it abandoned" is
/// the same question asked one step earlier.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Revision {
    /// The last commit that touched this plugin's own directory, with
    /// Git's account of how long ago it landed and what it was about.
    ///
    /// Its own directory, never the marketplace's head: a repository
    /// carrying several plugins moves whenever any of them does, so its
    /// head says nothing about this one.
    Commit {
        short: String,
        age: String,
        subject: String,
    },
    /// A checkout on this machine. There is no revision to name: what is
    /// installed is whatever its author last saved.
    Checkout { path: PathBuf },
    /// Shipped inside the binary. It has no repository to ask, and the
    /// release it came with is the only date that is true about it.
    Bundled { version: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct PluginInspection {
    /// `None` for a package whose bytes came from nowhere a revision can
    /// be read from — a direct install from a path or URL — or whose
    /// mirror no longer holds the commit it was installed at. Absent
    /// rather than guessed.
    pub revision: Option<Revision>,
    pub plugin: PluginSummary,
    pub capabilities: Vec<PluginCapability>,
    /// The extensions the package declares under `extensions/`: what it
    /// brings to the workspace, as `capabilities` is what it brings to the
    /// harnesses. Read from its contents, whatever their standing; where
    /// each stands is [`Self::extensions`]'s to say.
    #[serde(skip)]
    pub declared_extensions: Vec<crate::ExtensionIdentity>,
    pub deliveries: Vec<HarnessDelivery>,
    pub managed_state: ManagedStateSummary,
    pub reconciliation: ReconciliationReport,
    /// See [`StatusReport::held_back`]; this package's alone.
    pub held_back: Vec<HeldBackNote>,
    /// The declared extensions this plugin carries, and where each stands:
    /// on the machine, or in the project [`Plugins::inspect_in`] was asked
    /// about.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<super::ExtensionReport>,
    /// The project those extensions were judged for; absent when they
    /// were judged for the machine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extensions_project: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ManagedStateSummary {
    pub matched: usize,
    pub missing: usize,
    pub drifted: usize,
    pub conflicts: usize,
    pub blocked: usize,
    pub ledger_error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AttachmentSummary {
    pub integration: String,
    pub location: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicationOutcome {
    pub integration: String,
    /// `None` when the derived view refreshed cleanly. A message here is
    /// actionable on its own: the package is installed and only the view
    /// needs rebuilding.
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockedCapability {
    pub integration: String,
    pub capability: String,
    pub reason: String,
}

/// What one harness received of a package, or why it received nothing.
#[derive(Clone, Debug, Serialize)]
pub struct HarnessDeliveryReport {
    pub integration: String,
    pub display_name: String,
    #[serde(flatten)]
    pub outcome: HarnessDeliveryOutcome,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum HarnessDeliveryOutcome {
    Delivered {
        route: DeliveryRoute,
        /// Every artifact recorded for this harness, the package's own
        /// entry and each capability delivered beside it alike.
        attachments: Vec<PathBuf>,
        blocked: Vec<BlockedCapability>,
        /// Capabilities the harness received short of their canonical
        /// meaning, each saying what it lost.
        shortfalls: Vec<CapabilityShortfallReport>,
    },
    /// The delivery stopped with `error`, and whatever it had attached to
    /// this harness was taken back off.
    Failed { error: String },
}

/// A capability delivered on a route less than native.
#[derive(Clone, Debug, Serialize)]
pub struct CapabilityShortfallReport {
    pub capability: String,
    pub route: uze_core::router::CompatibilityRoute,
    pub evidence: String,
}

/// How a package reached a harness, and why that way rather than another.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeliveryRoute {
    /// As one package, through the harness's own plugin mechanism.
    Package {
        envelope: uze_core::exposure::PackageEnvelope,
        route: uze_core::router::CompatibilityRoute,
        evidence: String,
    },
    /// Each capability attached on its own.
    CapabilityByCapability { reason: String },
}

impl HarnessDeliveryReport {
    pub fn error(&self) -> Option<&str> {
        match &self.outcome {
            HarnessDeliveryOutcome::Failed { error } => Some(error),
            HarnessDeliveryOutcome::Delivered { .. } => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AddPluginReport {
    pub plugin: PluginSummary,
    pub package_plans: Vec<(String, PackageExposurePlan)>,
    pub attachments: Vec<AttachmentSummary>,
    pub publications: Vec<PublicationOutcome>,
    /// Capabilities whose vendor-visible name is held by something UZE
    /// does not own. The package is installed and everything else was
    /// delivered; these are what a person has to settle.
    pub blocked: Vec<BlockedCapability>,
    /// Whether a project declared the package. A project add outside any
    /// project, or from the marketplace built into UZE, installs on the
    /// machine alone — and the scope it reports has to say so.
    pub declared: bool,
    /// The dots that declared it, when it was not a project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dots: Option<String>,
    /// One entry per detected harness, in the registry's order.
    pub deliveries: Vec<HarnessDeliveryReport>,
    /// What a harness holds back of this delivery until the person acts in
    /// it — said at install, the moment the person is there to act.
    pub held_back: Vec<HeldBackNote>,
    /// What happened to the plugin's rules in the declaring project's
    /// checkout. `None` when no project declared it, or there was nothing
    /// to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<crate::application::RuleCopies>,
}

impl AddPluginReport {
    /// The harnesses this install failed on, while the package stayed.
    pub fn undelivered(&self) -> impl Iterator<Item = &HarnessDeliveryReport> {
        self.deliveries
            .iter()
            .filter(|delivery| delivery.error().is_some())
    }
}

#[derive(Clone, Debug, Serialize)]
pub enum UpdatePluginReport {
    Updated {
        /// Boxed, so a report that says nothing was replaced is not as
        /// large as one that describes the whole package.
        plugin: Box<PluginSummary>,
        attachments: Vec<AttachmentSummary>,
        publications: Vec<PublicationOutcome>,
        deliveries: Vec<HarnessDeliveryReport>,
    },
    /// The installed package could not be safely detached, so nothing was
    /// replaced. The newly resolved revision is discarded with its scratch
    /// directory.
    Blocked {
        report: ReconciliationReport,
        plan: PackageRemovalPlan,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct SetupResult {
    pub integration: String,
    pub detection: HarnessDetection,
    pub configured: bool,
    pub provisioning: ProvisioningResult,
    /// `Some` when this integration opted into `EXPERIMENTAL RUNTIME
    /// DELIVERY STRATEGY` (`IntegrationPort::supports_runtime_integration`)
    /// and `ensure_runtime_shim` created/refreshed its PATH shim as an
    /// ordinary part of this `setup` call — see
    /// `context::INSTRUCTION_BRIDGE_IDENTITY` for how this relates to the
    /// existing, still-default,
    /// persistent `CLAUDE.md` bridge. `None` for every
    /// integration with no runtime-integration story (not an error).
    pub runtime_shim: Option<RuntimeShimSetup>,
    /// `Some` when attachment of at least one stored package failed for this
    /// harness (e.g. a foreign `uze` plugin already occupies the Antigravity
    /// name). The harness stays `configured` and other harnesses still
    /// complete — the error is surfaced as a warning, not a fatal `Err`,
    /// matching the production-resilience contract added for real user
    /// environments where `setup` must never abort the whole run on one
    /// harness.
    pub attach_error: Option<String>,
    /// `Some` when the experimental runtime shim failed to be created for
    /// this harness (e.g. no real executable on PATH outside the shim dir).
    /// Also non-fatal: the harness setup completed, the shim just couldn't be
    /// wired.
    pub shim_error: Option<String>,
    /// How the harness receives a project's rules, and what this setup
    /// delivered for them; `None` where setup did not get that far.
    pub rules: Option<RulesSetup>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RuntimeShimSetup {
    pub shim_path: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RemovePluginReport {
    /// No Store registration or attachment receipt remained. This is a safe
    /// idempotent outcome, not historical evidence that the package existed.
    AlreadyAbsent { plugin: String },
    Removed {
        plugin: String,
        kind: PackageKind,
        detached_receipts: Vec<String>,
        already_missing_receipts: Vec<String>,
        /// Why what its extensions were given or kept (consents, stores,
        /// secrets, preferences) was not all forgotten, when it was not:
        /// the plugin is gone either way.
        #[serde(skip_serializing_if = "Option::is_none")]
        unforgotten: Option<String>,
    },
    Blocked {
        report: ReconciliationReport,
        plan: PackageRemovalPlan,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StoreHealth {
    Ready,
    /// Registrations `packages.json` carries that this UZE cannot read —
    /// one sentence each, already carrying its remedy. The Store still
    /// works: every readable package is installed, listed and removable.
    /// These entries simply answer to nothing until they are cleared, and
    /// saying so is what keeps a package that quietly vanished from looking
    /// like a package that was never installed.
    Quarantined(Vec<String>),
    Blocked(String),
}

impl std::fmt::Display for StoreHealth {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreHealth::Ready => formatter.write_str("ready"),
            StoreHealth::Quarantined(entries) => {
                write!(
                    formatter,
                    "ready, with {} registration(s) that could not be read\n    {}",
                    entries.len(),
                    entries.join("\n    ")
                )
            }
            StoreHealth::Blocked(reason) => write!(formatter, "blocked: {reason}"),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HarnessHealth {
    pub integration: String,
    /// The name a person recognizes (`IntegrationPort::display_name`) —
    /// display only. `integration` above stays the stable id everything
    /// else (setup, state, doctor matching) is keyed on.
    pub display_name: String,
    /// A one-line, human-facing description (`IntegrationPort::description`)
    /// — display only, never a lookup key.
    pub description: String,
    pub detection: HarnessDetection,
    /// The version this integration needs, set only when the detected one
    /// is older (`IntegrationPort::minimum_version`).
    pub below_minimum: Option<String>,
    pub setup: String,
    pub strategy: Option<String>,
    pub provisioning: Option<state::ProvisioningRecord>,
    pub publication: PublicationStatus,
    /// This harness's own declared compatibility, independent of any
    /// installed plugin — what a Skill/MCP resource would route to if one
    /// existed. Compare against `PluginInspection::deliveries`, which is
    /// the same routing decision but for one specific installed resource.
    pub capabilities: HarnessCapabilities,
    /// Whether the shim the workspace launches this harness through exists.
    /// Nothing here asks the operator's `PATH`: outside the workspace a
    /// harness is its own binary, by design.
    pub runtime_shim_active: bool,
    /// How this harness can receive a project's portable context on this
    /// machine — declared by the integration, like `capabilities` above,
    /// never resolved against a project. Whether one particular directory
    /// is actually being delivered is `AgentContextStatus`'s question.
    pub context_support: HarnessContextSupport,
    /// Why an agent the workspace launches here is not given its context
    /// invisibly, when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_context: Option<String>,
}

impl HarnessHealth {
    /// On this machine and handed to UZE: the only harnesses a plugin is
    /// delivered to, and so the only ones whose delivery is anyone's concern.
    pub fn configured(&self) -> bool {
        self.detection.present && !self.setup.contains("not configured")
    }
}

/// The mechanism through which one portable project resource (`AGENTS.md`,
/// `.agents/`) reaches a harness on this machine. A property of the harness
/// and of whether its shim exists — never of any project, which is why there
/// is no "absent" variant: a machine-level row has nothing to be absent
/// from.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContextMechanism {
    /// The harness's own binary reads it straight out of the project.
    Native,
    /// The workspace's shim projects it into every launch the workspace
    /// makes, without writing anything into the project. A harness started
    /// any other way does not receive it.
    RuntimeShim,
    /// The workspace would project it through a shim `uze setup` has not
    /// created yet.
    ShimMissing,
    /// No delivery strategy exists for this harness and this resource.
    Unsupported,
    /// What `uze setup` delivered into the harness's own configuration (the
    /// rules engine, a plugin) hands it over, inside the workspace or
    /// outside it.
    SetupDelivered,
    /// What `uze setup` delivers would hand it over, but setup has not
    /// delivered it to this harness yet.
    SetupMissing,
    /// What `uze setup` delivers would hand it over, but a file UZE did not
    /// write holds its path, and setup leaves that file alone.
    Blocked,
}

/// One harness's declared context support, one mechanism per portable
/// resource — answered independently because a harness may read
/// `.agents/skills` natively while needing help with `AGENTS.md`, or with
/// `.agents/agents`, or getting none for it at all.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct HarnessContextSupport {
    pub instructions: ContextMechanism,
    /// `.agents/skills`.
    pub project_skills: ContextMechanism,
    /// `.agents/agents`.
    pub project_agents: ContextMechanism,
    /// `.agents/rules`.
    pub project_rules: ContextMechanism,
}

impl HarnessContextSupport {
    /// Derives the declaration from the integration's own answers plus the
    /// facts that can defeat them: whether its shim exists
    /// (`runtime_shim_active`) and whether setup delivered the rules engine
    /// to it (`rules_engine_delivered`).
    pub fn declared(
        integration: &dyn IntegrationPort,
        runtime_shim_active: bool,
        rules_engine_delivered: bool,
    ) -> Self {
        let projection = RuntimeProjection::of(integration, runtime_shim_active);
        Self {
            instructions: ContextMechanism::for_instructions(integration),
            project_skills: ContextMechanism::for_project_resource(
                integration,
                AgentsDirectoryResource::Skills,
                projection,
            ),
            project_agents: ContextMechanism::for_project_resource(
                integration,
                AgentsDirectoryResource::Agents,
                projection,
            ),
            project_rules: ContextMechanism::for_rules(integration, rules_engine_delivered),
        }
    }
}

/// Whether UZE's runtime shim carries project context into a launch of one
/// harness.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RuntimeProjection {
    /// Nothing is projected: the harness has no runtime projection of
    /// project context, or it has nothing to project here.
    Inactive,
    /// A launch from the workspace goes through the shim, which projects
    /// the context.
    Active,
    /// The harness would be projected, but its shim does not exist.
    Missing,
}

impl RuntimeProjection {
    pub(crate) fn of(integration: &dyn IntegrationPort, runtime_shim_active: bool) -> Self {
        if !(integration.supports_runtime_integration()
            && integration.runtime_projects_project_context())
        {
            Self::Inactive
        } else if runtime_shim_active {
            Self::Active
        } else {
            Self::Missing
        }
    }
}

/// The one precedence every context read model applies: a runtime
/// projection where the workspace makes one, then what the harness reads
/// itself. `AGENTS.md` is never projected: every harness that declares a
/// delivery for it, a bridge file included, reads it itself.
impl ContextMechanism {
    /// How the project's rules reach the harness: read by the harness
    /// itself, handed over by the engine setup delivers, or not at all.
    pub(crate) fn for_rules(integration: &dyn IntegrationPort, engine_delivered: bool) -> Self {
        match integration.rules_route().route {
            uze_core::router::CompatibilityRoute::Native => Self::Native,
            uze_core::router::CompatibilityRoute::Unsupported => Self::Unsupported,
            _ if engine_delivered => Self::SetupDelivered,
            _ => Self::SetupMissing,
        }
    }

    pub(crate) fn for_instructions(integration: &dyn IntegrationPort) -> Self {
        match integration.context_delivery() {
            ContextDelivery::Native { .. } | ContextDelivery::Bridge { .. } => Self::Native,
            ContextDelivery::None => Self::Unsupported,
        }
    }

    pub(crate) fn for_project_resource(
        integration: &dyn IntegrationPort,
        resource: AgentsDirectoryResource,
        projection: RuntimeProjection,
    ) -> Self {
        match (integration.project_resource_route(resource), projection) {
            (ProjectResourceRoute::Native, _) => Self::Native,
            (ProjectResourceRoute::RuntimeProjection, RuntimeProjection::Active) => {
                Self::RuntimeShim
            }
            (ProjectResourceRoute::RuntimeProjection, RuntimeProjection::Missing) => {
                Self::ShimMissing
            }
            (ProjectResourceRoute::SetupDelivered, _) => {
                match integration.project_resource_shortfall(resource) {
                    None => Self::SetupDelivered,
                    Some(SetupShortfall::Missing) => Self::SetupMissing,
                    Some(SetupShortfall::Blocked(_)) => Self::Blocked,
                }
            }
            (ProjectResourceRoute::RuntimeProjection, RuntimeProjection::Inactive)
            | (ProjectResourceRoute::Unsupported, _) => Self::Unsupported,
        }
    }
}

/// One recognized instructions file's observed state — never whether UZE
/// *should* do anything about it, just what is actually there.
#[derive(Clone, Debug, Serialize)]
pub struct InstructionSourceObservation {
    pub file_name: String,
    pub path: PathBuf,
    pub exists: bool,
    /// Content outside any well-formed UZE-managed region — i.e. something
    /// a user (or another tool) wrote independently of UZE.
    pub has_user_content: bool,
    pub managed_region_identities: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "delivery", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HarnessContextDelivery {
    /// Reads the shared `AGENTS.md` directly; nothing else is needed.
    Native,
    /// Reads the shared `AGENTS.md` itself, beside a native file of its
    /// own that an earlier release bridged it into. Nothing is needed: a
    /// bridge left behind is a retired region, reported with the others.
    ReadsNatively,
    /// This harness was not found on the machine at all; nothing here is
    /// evaluated as a gap.
    NotDetected,
}

#[derive(Clone, Debug, Serialize)]
pub struct HarnessContextStatus {
    pub integration: String,
    /// The name a person recognizes (`IntegrationPort::display_name`) —
    /// display only, mirrors `HarnessHealth::display_name`.
    pub display_name: String,
    pub delivery: HarnessContextDelivery,
}

/// The smallest classification that separates "context exists at all" from
/// "context reaches every harness that could use it" — deliberately not a
/// larger taxonomy. See `docs/capabilities/context-manager.md` ("Portability")
/// for why each variant exists and what evidence justified it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "portability", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Portability {
    /// No recognized instructions file exists at all.
    NoContext,
    /// A shared `AGENTS.md` exists, and every harness that reads project
    /// instructions reads it, natively or through the runtime shim.
    Portable,
    /// No shared `AGENTS.md` exists, but one or more vendor-specific files
    /// hold their own content — the original problem this capability set
    /// out to make visible.
    VendorLocked { files: Vec<PathBuf> },
}

#[derive(Clone, Debug, Serialize)]
pub struct ProjectContextStatus {
    pub root: PathBuf,
    pub canonical: PathBuf,
    pub sources: Vec<InstructionSourceObservation>,
    /// Regions an earlier release wrote, present only until the main
    /// working tree's `uze install` removes them. `None` in a linked
    /// worktree, where the files are the branch's.
    #[serde(rename = "retired_regions")]
    pub leftover_regions: Option<RetiredRegionsPlan>,
    pub harnesses: Vec<HarnessContextStatus>,
    pub portability: Portability,
    /// Human-readable notices for a state worth surfacing but that is not
    /// itself a gap or an error — e.g. a harness carrying legitimate
    /// vendor-specific content alongside its bridge. Never a suggestion to
    /// consolidate or an automatic action.
    pub warnings: Vec<String>,
}

/// The regions an earlier release wrote into `AGENTS.md` that this pass
/// would take out, and the ones it would leave.
#[derive(Clone, Debug, Serialize)]
pub struct RetiredRegionsPlan {
    pub file: PathBuf,
    /// Regions still holding what they were written with.
    pub remove: Vec<String>,
    /// Regions edited by hand or malformed, with why each stays.
    pub keep: Vec<(String, String)>,
    /// The `@AGENTS.md` bridges in harnesses' own files, which go once no
    /// package region is left.
    pub bridges: Vec<RetiredBridge>,
}

impl RetiredRegionsPlan {
    /// Whether removing them would change a file.
    pub fn has_changes(&self) -> bool {
        !self.remove.is_empty()
            || self
                .bridges
                .iter()
                .any(|bridge| !matches!(bridge.fate, BridgeFate::Kept(_)))
    }
}

/// The bridge an earlier release wrote into one harness's own file.
#[derive(Clone, Debug, Serialize)]
pub struct RetiredBridge {
    pub file: PathBuf,
    pub fate: BridgeFate,
}

/// What goes of a retired bridge: planned, or done.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "fate", content = "reason", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BridgeFate {
    /// The region, and the operator's lines beside it stay.
    Region,
    /// The whole file, which held nothing but the region.
    File,
    /// Nothing: the region was edited or its markers are malformed.
    Kept(String),
}

/// What removing the regions an earlier release wrote did.
#[derive(Clone, Debug, Serialize)]
pub struct RetiredRegionsStatus {
    pub file: PathBuf,
    pub removed: Vec<String>,
    /// Regions left where they are, with why: an edit by hand is the
    /// operator's text now.
    pub kept: Vec<(String, String)>,
    pub bridges: Vec<RetiredBridge>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ContextPlan {
    pub agents_md: PathBuf,
    /// Regions an earlier release wrote, present only until they are
    /// removed.
    #[serde(rename = "retired_regions")]
    pub leftover_regions: Option<RetiredRegionsPlan>,
}

impl ContextPlan {
    pub fn has_changes(&self) -> bool {
        self.leftover_regions
            .as_ref()
            .is_some_and(RetiredRegionsPlan::has_changes)
    }
}

/// The project's shared instruction file, as `uze status` carries it.
/// Deliberately two facts and not the source's full observation: a
/// person needs to know which document this is and whether it is there.
/// The file is the operator's alone; what an earlier release left in it is
/// [`EnvironmentDrift::stale_projection`].
#[derive(Clone, Debug, Serialize)]
pub struct InstructionsFile {
    pub path: PathBuf,
    pub exists: bool,
}

/// A project-scoped health summary. See `UzeApplication::status` for why
/// this is deliberately not folded into `doctor`.
#[derive(Clone, Debug, Serialize)]
pub struct StatusReport {
    pub root: PathBuf,
    /// The one file every harness's context is read from, and whether this
    /// project has written it yet. Named here because `status` is where a
    /// person asks whether the project is ready, and an answer about
    /// context that never says which document it is about cannot be acted
    /// on.
    pub instructions: InstructionsFile,
    pub portability: Portability,
    pub harnesses: Vec<StatusHarness>,
    pub packages_installed: usize,
    pub declared_plugins: DeclaredPlugins,
    /// Where this machine and the project's files differ from what
    /// `agents.yaml` declares.
    pub drift: EnvironmentDrift,
    /// Human-readable, one-line-each context problems the project itself
    /// has, such as rules that do not validate.
    /// What concerns one harness alone is on that harness instead, so the
    /// project is healthy when this is empty and no harness carries
    /// [`StatusHarness::context_unread`] or [`StatusHarness::outdated`].
    /// Never a substitute for the full detail of `agent context inspect` —
    /// this is the "does anything need my attention" view.
    pub issues: Vec<String>,
    /// What a harness holds back of what UZE delivered until the person
    /// acts in it, with the action. Not an issue of the project's: the
    /// delivery is in place, and only the person can let the harness use it.
    pub held_back: Vec<HeldBackNote>,
    /// What agents and the operator keep for this project and the machine,
    /// with the harnesses' own entries beside UZE's.
    pub memory: crate::application::memory::MemoryReport,
    /// The checkout's rules, read by the same validator `uze agent rules
    /// check` runs. `None` only when the directory could not be read,
    /// which is then one of [`Self::issues`].
    pub rules: Option<crate::application::RulesReport>,
    /// The rules each declared plugin gives this project, judged against
    /// the plugin installed here.
    pub plugin_rules: crate::application::PluginRulesReport,
}

/// One registered harness as `uze status` reports it, keyed by integration
/// id so a surface can place each finding beside the harness it is about.
#[derive(Clone, Debug, Serialize)]
pub struct StatusHarness {
    pub integration: String,
    pub display_name: String,
    /// How the project's instructions reach it. `None` for a harness that
    /// takes no project instructions at all.
    pub context: Option<HarnessContextDelivery>,
    /// Why a detected harness that reads the instructions will not read
    /// them here: a project the person marked untrusted, a file past the
    /// size it reads.
    pub context_unread: Option<String>,
    /// Why an agent the workspace launches on this detected harness is not
    /// given its context invisibly. Not an issue of the project's: it is
    /// the harness's, on this machine.
    pub agent_context: Option<String>,
    /// The sentence saying the detected harness is older than its
    /// integration supports.
    pub outdated: Option<String>,
    /// How the project's rules reach the detected harness.
    pub rules: Option<StatusRulesRoute>,
}

/// How a project's rules reach one harness, in the words `status` shows.
#[derive(Clone, Debug, Serialize)]
pub struct StatusRulesRoute {
    /// `native`, `engine` (the rules engine setup delivers) or
    /// `unsupported`.
    pub route: &'static str,
    pub reason: String,
}

/// What `uze status` answers inside a project: the package manager's
/// report, and what the workspace adds about the commands its policy runs.
#[derive(Clone, Debug, Serialize)]
pub struct ProjectStatus {
    #[serde(flatten)]
    pub report: StatusReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dots: Option<super::ProjectDots>,
    pub steps_not_spelled_here: Vec<super::services::StepNotSpelledHere>,
    /// The plain commands that run here only because `sh` does.
    pub steps_only_in_sh: Vec<super::services::StepOnlyInSh>,
    /// The commands the workspace will not run until the operator
    /// approves them (ADR-055).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commands_awaiting_approval: Option<super::services::CommandsAwaitingApproval>,
    /// Every declared extension installed plugins carry, and where each
    /// stands in this project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<super::ExtensionReport>,
}

/// One delivered capability a harness holds back until the person acts in
/// it — a hook awaiting the harness's review.
#[derive(Clone, Debug, Serialize)]
pub struct HeldBackNote {
    pub harness: String,
    pub plugin: String,
    pub capability: String,
    /// What a person calls the capability: a hook's own id.
    pub name: String,
    pub action: String,
}

/// The machine read model `uze status` answers with when there is no
/// project here: every package installed, from where, and its freshness.
/// The absence of a project is an answer, never a fault.
#[derive(Clone, Debug, Serialize)]
pub struct MachineStatusReport {
    pub packages: Vec<PluginSummary>,
    /// See [`StatusReport::held_back`].
    pub held_back: Vec<HeldBackNote>,
    /// Every declared extension installed plugins carry, and where each
    /// stands on this machine.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<super::ExtensionReport>,
}

/// Where this machine and the project's files differ from what the project
/// declares.
///
/// Every field is a normal state, never an error: a project mid-edit is a
/// project someone is working on. What makes drift worth reporting is that
/// nothing else names it, so a person editing `agents.yaml` gets no signal
/// that anything is owed.
#[derive(Clone, Debug, Default, Serialize)]
pub struct EnvironmentDrift {
    /// Declared in the manifest and absent from this machine's Store.
    pub missing: Vec<String>,
    /// Declared one way and held here another.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_differently: Vec<HeldDifferently>,
    /// See [`ProjectEnvironmentPlan::unread_files`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread_files: Vec<String>,
    /// `AGENTS.md`, or a harness's file bridged to it, still carries a
    /// region an earlier release wrote, which `uze install` removes.
    pub stale_projection: bool,
    /// Marketplaces that resolve nowhere but the machine that declared
    /// them. Carried here so `uze status` and the overview say the same
    /// thing about it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreproducible_marketplaces: Vec<String>,
}

/// The plan's answer, as `uze status` and the overview carry it: both read
/// the one plan, so the two surfaces cannot disagree about what is owed.
impl From<&ProjectEnvironmentPlan> for EnvironmentDrift {
    fn from(plan: &ProjectEnvironmentPlan) -> Self {
        Self {
            missing: plan.missing.clone(),
            held_differently: plan.held_differently.clone(),
            unread_files: plan.unread_files.clone(),
            unreproducible_marketplaces: plan.unreproducible_marketplaces.clone(),
            stale_projection: plan.stale_projection.is_some(),
        }
    }
}

impl EnvironmentDrift {
    /// Whether `uze install` would change nothing. What is held
    /// differently, and files nothing reads, are the person's to settle.
    pub fn is_clear(&self) -> bool {
        self.missing.is_empty() && !self.stale_projection
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ContextReconciliationReport {
    pub agents_md: PathBuf,
    /// What removing the regions an earlier release wrote did; `None` when
    /// there were none, or in a linked worktree.
    #[serde(rename = "retired_regions")]
    pub leftover_regions: Option<RetiredRegionsStatus>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PackageManagedState {
    pub plugin: String,
    pub state: ManagedStateSummary,
    /// One row per canonical hook group × harness — the doctor's Hook
    /// attachment report (ADR-033): semantic event, compatibility verdict,
    /// the exact guarantee weakened on a degraded/unsupported route, and
    /// the receipt-owned artifact and its state when attached.
    pub hooks: Vec<HookHealth>,
}

/// One package's delivery checked against its intent on every detected
/// harness it was delivered to.
#[derive(Clone, Debug, Serialize)]
pub struct PackageDeliveryHealth {
    pub plugin: String,
    pub harnesses: Vec<HarnessDeliveryHealth>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HarnessDeliveryHealth {
    pub integration: String,
    pub display_name: String,
    /// The capabilities the delivery plan says this harness holds.
    pub expected: usize,
    /// How many of those are present under the expected name and readable
    /// by the harness.
    pub present: usize,
    pub findings: Vec<DeliveryFinding>,
}

impl HarnessDeliveryHealth {
    pub fn healthy(&self) -> bool {
        self.findings.is_empty()
    }
}

/// One expected capability a harness does not hold the way the plan says.
#[derive(Clone, Debug, Serialize)]
pub struct DeliveryFinding {
    /// The name the harness should show it under, or its identity when it
    /// has none.
    pub capability: String,
    pub kind: DeliveryFindingKind,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryFindingKind {
    /// Nothing delivers it: no receipt records it, or the artifact is gone.
    Missing,
    /// Delivered under a different name than the plan gives it.
    Renamed,
    /// Its artifact no longer matches what UZE delivered.
    Unhealthy,
    /// In place, and the harness would still not load it.
    Unreadable,
    /// In place, and the harness holds it back until the operator acts in
    /// it: the detail is the action.
    HeldBack,
}

/// Per-(hook group, harness) diagnostic row in the doctor report. `weakened`
/// is `Some` exactly when the route is Degraded/Unsupported — a semantic
/// loss is always stated, never hidden. `artifact`/`state` are `Some` only
/// for an attached hook (a degraded hook attaches nothing, honestly).
#[derive(Clone, Debug, Serialize)]
pub struct HookHealth {
    /// The canonical hook group id (`<package>:<group>` in receipts).
    pub hook: String,
    /// The semantic event this group listens to (abi name, e.g.
    /// `pre_tool_use`).
    pub event: String,
    pub harness: String,
    pub route: CompatibilityRoute,
    pub weakened: Option<String>,
    /// Something about how the hook is delivered that a person should know:
    /// the packager runtime carrying it instead of a generated wrapper, or
    /// a wrapper whose system dependency is not installed. `None` when the
    /// delivery is native and everything it needs is present.
    pub delivery: Option<String>,
    pub artifact: Option<PathBuf>,
    pub state: Option<AttachmentState>,
}

/// Records a previous version wrote that this one could not read, kept
/// where they were.
///
/// Reported because nothing reads them again: without somewhere to say so
/// they accumulate in silence, and the operator's first sign that anything
/// happened is work they cannot find.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct UpgradeLeftovers {
    /// The newest few, which are the ones an operator can still act on.
    pub set_aside: Vec<SetAsideRecord>,
    /// References into `$UZE_HOME` that resolve to nothing and that no
    /// receipt claims — `uze doctor` removes these, unlike `set_aside`,
    /// whose bytes only a person can judge.
    pub dangling: Vec<DanglingReferenceRecord>,
    /// Package directories under the Store that its registry does not
    /// list: bytes an interrupted install or a hand copy left. Reported,
    /// never removed, because a package's bytes are the one thing UZE
    /// cannot always acquire again.
    pub unregistered_packages: Vec<PathBuf>,
    /// How many there are in all, including the ones not listed: a report
    /// that names forty is one nobody reads.
    pub total: usize,
}

/// A reference UZE wrote into a harness's shared discovery root that
/// points into `$UZE_HOME` at something no longer there, and that no
/// receipt claims. Nothing reads it, and it holds a name another package
/// may need.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DanglingReferenceRecord {
    pub path: PathBuf,
    pub target: PathBuf,
    pub remedy: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SetAsideRecord {
    pub path: PathBuf,
    pub set_aside_at_unix: u64,
    /// What to do about it.
    pub remedy: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct DoctorReport {
    pub uze_home: PathBuf,
    pub store: StoreHealth,
    pub plugins: Vec<PluginSummary>,
    pub harnesses: Vec<HarnessHealth>,
    pub attachments: Vec<PackageManagedState>,
    /// Per package and detected harness, what its delivery plan expects
    /// against what is present and readable there.
    pub deliveries: Vec<PackageDeliveryHealth>,
    pub ledger_error: Option<String>,
    pub provisioning_state_error: Option<String>,
    /// What a previous version left behind that this one did not adopt.
    pub leftovers: UpgradeLeftovers,
    pub maintenance: MaintenanceReport,
    /// Whether `git` resolves on this machine. Marketplaces are Git
    /// repositories and agents work in Git checkouts, so without it nothing
    /// but the built-in plugins can be installed.
    pub git_found: bool,
    /// Why this machine's shell would refuse what UZE hands it (a Group
    /// Policy execution policy, a constrained language mode on Windows),
    /// when it would: setup steps, gates and hooks all run in it.
    pub shell_refusal: Option<String>,
    /// Whether a marketplace is reached over SSH while no `ssh` resolves:
    /// the next refresh of it cannot happen.
    pub ssh_missing: bool,
    /// What else about this machine keeps UZE from working as it should.
    pub machine_concerns: Vec<MachineConcern>,
    /// Whether an extension's programs run confined on this machine.
    pub program_confinement: ProgramConfinement,
    /// What the declared extensions cost the workspace that last measured
    /// them, when one did.
    pub extension_costs: Option<super::MeasuredCosts>,
    /// Every finding of the health catalogue, each in the lane that puts
    /// it back.
    pub health: Vec<super::HealthFinding>,
    /// What the home held when `doctor --repair` last measured it: read,
    /// never measured here.
    pub collection: Option<super::CollectionRecord>,
}

/// Whether this machine confines the programs extensions run, and how,
/// right by right.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ProgramConfinement {
    pub confined: bool,
    /// `confined by Landlock ABI 7 and seccomp`, or why not.
    pub summary: String,
}

impl ProgramConfinement {
    /// This machine's, now.
    pub fn of_this_machine() -> Self {
        let availability = uze_platform::confine::availability();
        Self {
            confined: availability.is_available(),
            summary: availability.summary(),
        }
    }
}

/// One thing about the machine a person should know (see
/// `uze_platform::machine`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MachineConcern {
    /// What it is about: `windows`, `smart app control`, `path`.
    pub subject: String,
    /// What is the matter, and what to do about it.
    pub detail: String,
}

/// The friendliest name available for a resource in a `PluginCapability`
/// read model: a Skill's own directory name or a named MCP server's name
/// (`Resource::logical_capability_name`) when one exists, falling back to
/// `Resource::name` (typically a bare file name like `SKILL.md`) otherwise.
/// Display-only — never used for exposure naming, which stays entirely
/// `IntegrationPort::exposure_name_candidates`'s decision.
pub(crate) fn plugin_capability(resource: &uze_core::Resource) -> PluginCapability {
    PluginCapability {
        identity: resource.identity(),
        name: capability_display_name(resource),
        kind: resource.capability.kind,
        preview: capability_preview(resource),
    }
}

/// A resource's payload as text. A named resource — an MCP server, a hook
/// group — carries its own entry re-serialized compactly, which is correct
/// for delivery and unreadable on a screen, so JSON is laid out again.
fn capability_preview(resource: &uze_core::Resource) -> CapabilityPreview {
    let payload = &resource.capability.payload;
    let text = serde_json::from_slice::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| String::from_utf8_lossy(payload).into_owned());
    CapabilityPreview {
        path: resource.capability.display_path(&resource.package_root),
        text,
    }
}

pub(crate) fn capability_display_name(resource: &uze_core::Resource) -> String {
    resource
        .logical_capability_name()
        .unwrap_or_else(|| resource.name())
}

pub(crate) fn managed_state(report: &ReconciliationReport) -> ManagedStateSummary {
    let mut summary = ManagedStateSummary {
        ledger_error: report.ledger_error.clone(),
        ..ManagedStateSummary::default()
    };
    for receipt in &report.receipts {
        match receipt.inspection.state {
            AttachmentState::Matched => summary.matched += 1,
            AttachmentState::Missing => summary.missing += 1,
            AttachmentState::Drifted => summary.drifted += 1,
            AttachmentState::Conflict => summary.conflicts += 1,
            AttachmentState::Blocked => summary.blocked += 1,
        }
    }
    summary
}

/// What one plugin's automatic update attempt did, from
/// [`Plugins::auto_update`].
#[derive(Clone, Debug, Serialize)]
pub struct AutoUpdateOutcome {
    pub plugin: String,
    /// `true` only when the new revision is installed and re-attached.
    pub applied: bool,
    /// Whether only the operator can apply it: a trust it cannot grant on
    /// their behalf, or managed state it refused to disturb. A failure is
    /// not, and is tried again.
    pub waits_for_operator: bool,
    /// Why the pending update was left for a person to apply — trust it
    /// cannot grant on their behalf, managed state it refused to disturb,
    /// or a failure. `None` when `applied`.
    pub detail: Option<String>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use uze_core::integration::{AttachmentInspection, AttachmentReceipt, ManagedArtifact};
    use uze_core::reconciliation::ReconciledReceipt;

    /// A harness row as `doctor` builds one, detected or not and in the
    /// setup state given.
    pub(crate) fn harness(present: bool, setup: &str) -> HarnessHealth {
        HarnessHealth {
            integration: "test".to_owned(),
            display_name: "Test".to_owned(),
            description: String::new(),
            detection: HarnessDetection {
                present,
                version: None,
            },
            below_minimum: None,
            setup: setup.to_owned(),
            strategy: None,
            provisioning: None,
            publication: PublicationStatus::NotApplicable,
            capabilities: uze_core::router::HarnessCapabilities::default(),
            runtime_shim_active: false,
            context_support: HarnessContextSupport {
                instructions: ContextMechanism::Native,
                project_skills: ContextMechanism::Native,
                project_agents: ContextMechanism::Native,
                project_rules: ContextMechanism::Native,
            },
            agent_context: None,
        }
    }

    #[test]
    fn a_harness_is_configured_only_when_present_and_set_up() {
        assert!(harness(true, "installed / verified").configured());
        assert!(!harness(true, "not configured").configured());
        assert!(!harness(false, "installed / verified").configured());
    }

    fn registration(checkout: Option<&str>, subpath: Option<&str>) -> MarketplaceRegistration {
        MarketplaceRegistration {
            added: true,
            identity: "https://example.com/acme/market".to_owned(),
            resolves_here_only: false,
            checkout: checkout.map(PathBuf::from),
            subpath: subpath.map(PathBuf::from),
            linked: false,
        }
    }

    /// A marketplace read from a checkout is placed there, in the
    /// catalogue's directory when it has one; one read from its remote is
    /// placed at its identity.
    #[test]
    fn a_registration_names_where_its_catalogue_is_read() {
        let checkout = PathBuf::from("work").join("market");
        let local = registration(checkout.to_str(), None);
        assert_eq!(local.place(), checkout.display().to_string());
        let nested = registration(checkout.to_str(), Some("catalogue"));
        assert_eq!(
            nested.place(),
            checkout.join("catalogue").display().to_string()
        );
        let remote = registration(None, None);
        assert_eq!(remote.place(), "https://example.com/acme/market");
        let remote_nested = registration(None, Some("catalogue"));
        assert_eq!(
            remote_nested.place(),
            "https://example.com/acme/market/catalogue"
        );
    }

    #[test]
    fn a_registration_says_whether_it_follows_a_working_tree_or_commits() {
        let mut linked = registration(Some("market"), None);
        linked.linked = true;
        let follows = linked.reads();
        assert!(follows.contains("market"), "{follows}");
        assert!(follows.contains("working tree"), "{follows}");
        let mirrored = registration(None, None).reads();
        assert!(
            mirrored.contains("https://example.com/acme/market"),
            "{mirrored}"
        );
        assert!(mirrored.contains("commits"), "{mirrored}");
        assert_ne!(follows, linked.place());
    }

    #[test]
    fn store_health_says_what_holds_it_back() {
        assert_eq!(StoreHealth::Ready.to_string(), "ready");
        let quarantined =
            StoreHealth::Quarantined(vec!["one is unreadable".to_owned(), "two".to_owned()])
                .to_string();
        assert!(quarantined.contains("2 registration"), "{quarantined}");
        assert!(quarantined.contains("one is unreadable"), "{quarantined}");
        let blocked = StoreHealth::Blocked("the ledger is corrupt".to_owned()).to_string();
        assert!(blocked.contains("the ledger is corrupt"), "{blocked}");
    }

    fn regions(remove: &[&str], bridges: Vec<BridgeFate>) -> RetiredRegionsPlan {
        RetiredRegionsPlan {
            file: PathBuf::from("AGENTS.md"),
            remove: remove.iter().map(|region| (*region).to_owned()).collect(),
            keep: vec![("edited".to_owned(), "edited by hand".to_owned())],
            bridges: bridges
                .into_iter()
                .map(|fate| RetiredBridge {
                    file: PathBuf::from("BRIDGE.md"),
                    fate,
                })
                .collect(),
        }
    }

    /// Only a region still to remove, or a bridge that goes, changes a
    /// file: a region or bridge kept is left exactly as it is.
    #[test]
    fn retired_regions_change_a_file_only_when_something_goes() {
        let kept = regions(&[], vec![BridgeFate::Kept("edited".to_owned())]);
        assert!(!kept.has_changes());
        assert!(regions(&["plugins"], Vec::new()).has_changes());
        assert!(regions(&[], vec![BridgeFate::Region]).has_changes());
        assert!(regions(&[], vec![BridgeFate::File]).has_changes());

        let plan = |leftover_regions| ContextPlan {
            agents_md: PathBuf::from("AGENTS.md"),
            leftover_regions,
        };
        assert!(!plan(None).has_changes());
        assert!(!plan(Some(kept)).has_changes());
        assert!(plan(Some(regions(&["plugins"], Vec::new()))).has_changes());
    }

    fn environment() -> crate::application::project_environment::ProjectEnvironmentPlan {
        crate::application::project_environment::ProjectEnvironmentPlan {
            missing: Vec::new(),
            held_differently: Vec::new(),
            unread_files: Vec::new(),
            stale_projection: None,
            unreproducible_marketplaces: Vec::new(),
        }
    }

    /// Each thing the plan owes is drift, and the drift carries what the
    /// plan named.
    #[test]
    fn an_environment_is_clear_only_when_nothing_is_owed() {
        assert!(EnvironmentDrift::from(&environment()).is_clear());

        let mut missing = environment();
        missing.missing = vec!["flow@market".to_owned()];
        let drift = EnvironmentDrift::from(&missing);
        assert_eq!(drift.missing, ["flow@market"]);
        assert!(!drift.is_clear());

        let mut left = environment();
        left.held_differently = vec![HeldDifferently {
            plugin: "review".to_owned(),
            marketplace: "market".to_owned(),
            difference: Difference::Ref {
                held: Some("v1".to_owned()),
                declared: Some("v2".to_owned()),
            },
        }];
        left.unread_files = vec!["generated.before".to_owned()];
        let drift = EnvironmentDrift::from(&left);
        assert_eq!(drift.held_differently, left.held_differently);
        assert_eq!(drift.unread_files, ["generated.before"]);
        assert!(drift.is_clear(), "an install settles neither");

        let mut stale = environment();
        stale.stale_projection = Some(crate::application::project_environment::StaleProjection {
            region: "plugins".to_owned(),
            projected_identity: "plugins:old".to_owned(),
        });
        let drift = EnvironmentDrift::from(&stale);
        assert!(drift.stale_projection);
        assert!(!drift.is_clear());

        let mut unreproducible = environment();
        unreproducible.unreproducible_marketplaces = vec!["local".to_owned()];
        assert_eq!(
            EnvironmentDrift::from(&unreproducible).unreproducible_marketplaces,
            ["local"]
        );
    }

    #[test]
    fn a_delivery_is_healthy_only_without_findings() {
        let mut health = HarnessDeliveryHealth {
            integration: "test".to_owned(),
            display_name: "Test".to_owned(),
            expected: 1,
            present: 1,
            findings: Vec::new(),
        };
        assert!(health.healthy());
        health.findings.push(DeliveryFinding {
            capability: "review".to_owned(),
            kind: DeliveryFindingKind::Missing,
            detail: "nothing delivers it".to_owned(),
        });
        assert!(!health.healthy());
    }

    #[test]
    fn this_machines_confinement_says_how_or_why_not() {
        assert!(!ProgramConfinement::of_this_machine().summary.is_empty());
    }

    fn receipt(state: AttachmentState) -> ReconciledReceipt {
        ReconciledReceipt {
            ledger_key: format!("{state:?}"),
            receipt: AttachmentReceipt {
                package_id: "flow@market".to_owned(),
                resource_identity: None,
                integration: "test".to_owned(),
                artifact: ManagedArtifact::IntegrationOwned {
                    kind: "test".to_owned(),
                    selector: format!("{state:?}"),
                    detail: std::collections::BTreeMap::new(),
                },
            },
            inspection: AttachmentInspection {
                state,
                reason: "test".to_owned(),
            },
        }
    }

    /// Every receipt is counted once, under its own state, and a ledger
    /// that could not be read is carried so destructive work stays blocked.
    #[test]
    fn managed_state_counts_each_receipt_under_its_state() {
        let mut receipts = Vec::new();
        for (state, count) in [
            (AttachmentState::Matched, 3),
            (AttachmentState::Missing, 2),
            (AttachmentState::Drifted, 2),
            (AttachmentState::Conflict, 2),
            (AttachmentState::Blocked, 2),
        ] {
            receipts.extend(std::iter::repeat_with(|| receipt(state)).take(count));
        }
        let report = ReconciliationReport {
            package_id: "flow@market".to_owned(),
            receipts,
            ledger_error: Some("unreadable".to_owned()),
        };
        let summary = managed_state(&report);
        assert_eq!(summary.matched, 3);
        assert_eq!(summary.missing, 2);
        assert_eq!(summary.drifted, 2);
        assert_eq!(summary.conflicts, 2);
        assert_eq!(summary.blocked, 2);
        assert_eq!(summary.ledger_error.as_deref(), Some("unreadable"));
    }

    struct Routed(uze_core::integration::RulesRoute);

    impl IntegrationPort for Routed {
        fn id(&self) -> &'static str {
            "routed"
        }
        fn capabilities(&self) -> uze_core::router::HarnessCapabilities {
            uze_core::router::HarnessCapabilities::default()
        }
        fn exposure_plan(
            &self,
            _resource: &uze_core::capability::Resource,
        ) -> uze_core::exposure::ExposurePlan {
            uze_core::exposure::ExposurePlan {
                route: uze_core::router::CompatibilityRoute::Unsupported,
                mechanism: uze_core::exposure::ExposureMechanism::Unsupported {
                    rationale: "test does not attach".to_owned(),
                },
                evidence: "test".to_owned(),
            }
        }
        fn rules_route(&self) -> uze_core::integration::RulesRoute {
            self.0.clone()
        }
    }

    /// A harness reading rules itself, or reading none, answers that
    /// whatever setup delivered; only one that needs the engine depends on
    /// whether setup delivered it.
    #[test]
    fn rules_reach_a_harness_natively_through_setup_or_not_at_all() {
        use uze_core::integration::RulesRoute;
        for delivered in [false, true] {
            assert_eq!(
                ContextMechanism::for_rules(&Routed(RulesRoute::native("reads them")), delivered),
                ContextMechanism::Native
            );
            assert_eq!(
                ContextMechanism::for_rules(&Routed(RulesRoute::unsupported("none")), delivered),
                ContextMechanism::Unsupported
            );
        }
        let adapted = Routed(RulesRoute::adapted("through the engine"));
        assert_eq!(
            ContextMechanism::for_rules(&adapted, true),
            ContextMechanism::SetupDelivered
        );
        assert_eq!(
            ContextMechanism::for_rules(&adapted, false),
            ContextMechanism::SetupMissing
        );
    }
}
