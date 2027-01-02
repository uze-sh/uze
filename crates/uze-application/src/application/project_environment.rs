//! A project's declared agent environment: `agents.yaml`, and what it takes
//! for this machine to satisfy it.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use uze_core::path::Canonical as _;

use serde::Serialize;

use uze_core::{
    Result, UzeError,
    manifest::{self, DeclaredMarketplace},
    naming::NameCollisionAuthority,
    project_root,
    trust::{SourceOrigin, TrustAuthority},
};

use super::lifecycle::update::PinRestoration;
use super::marketplace::MarketplaceRequest;
use super::services::Project;
use super::*;

mod plugin_rules;

use plugin_rules::{Expected, checkout_of};
pub use plugin_rules::{PluginRulesReport, PluginRulesStatus, RuleCopies, RuleCopyFinding};
use uze_core::rules::plugin::Namespace;

/// The manifest's spelling of a marketplace the project declares for the
/// first time: the repository another machine resolves it by, at the ref it
/// was read at. The list of plugins is left empty because `declare_plugin`
/// pushes into whatever is already declared rather than replacing it.
///
/// One linked to a working copy this machine develops is declared as that
/// path. One that is the project or sits inside it is spelled relative to
/// the project root, which is what a `path:` is read against, so every clone
/// of the project resolves it; any other resolves on this machine alone, and
/// `plan` says so.
fn declared_marketplace_for(
    request: &MarketplaceRequest,
    linked_source: Option<PathBuf>,
    project_root: &Path,
) -> DeclaredMarketplace {
    match linked_source {
        Some(source) => DeclaredMarketplace {
            path: Some(declared_path(source, project_root)),
            ..DeclaredMarketplace::default()
        },
        None => request.declaration(),
    }
}

fn declared_path(linked_source: PathBuf, project_root: &Path) -> PathBuf {
    let linked_source = linked_source.canonical().unwrap_or(linked_source);
    match linked_source.strip_prefix(project_root) {
        Ok(inside) if inside.as_os_str().is_empty() => PathBuf::from("."),
        Ok(inside) => inside.to_path_buf(),
        Err(_) => linked_source,
    }
}

/// A `path:` a clone of the project resolves the same way: relative, and
/// never climbing out of the project it is read against.
fn stays_inside_the_project(path: &Path) -> bool {
    path.is_relative()
        && !path
            .components()
            .any(|component| component == std::path::Component::ParentDir)
}

/// What bringing one built-in plugin to the running binary's bytes did.
enum SettledBuiltIn {
    /// The machine lacked it.
    Installed(Box<AddPluginReport>),
    /// Another uze build's bytes were there, and made way.
    Replaced(Vec<HarnessDeliveryReport>),
    Unchanged,
    /// Nothing could be replaced, and why.
    Held(String),
}

/// What an install's phases did, gathered for its report.
#[derive(Default)]
pub(super) struct InstallProgress {
    installed: Vec<String>,
    updated: Vec<String>,
    pub(super) skipped: Vec<SkippedPlugin>,
    undelivered: Vec<(String, HarnessDeliveryReport)>,
}

impl InstallProgress {
    /// Adds what one more install did.
    pub(super) fn join(&mut self, other: Self) {
        self.installed.extend(other.installed);
        self.updated.extend(other.updated);
        self.skipped.extend(other.skipped);
        self.undelivered.extend(other.undelivered);
    }

    fn record_undelivered(&mut self, plugin: &str, deliveries: &[HarnessDeliveryReport]) {
        self.undelivered.extend(
            deliveries
                .iter()
                .filter(|delivery| delivery.error().is_some())
                .map(|delivery| (plugin.to_owned(), delivery.clone())),
        );
    }
}

/// A plugin installed to be declared, with the lock held until it is.
pub(super) struct ToDeclare {
    pub(super) report: AddPluginReport,
    /// What was asked of its marketplace; none for the one built into UZE.
    pub(super) request: Option<MarketplaceRequest>,
    linked_source: Option<PathBuf>,
    _mutation: uze_core::persistence::MutationLock,
}

impl Project<'_> {
    /// The project `root` is in. The directory of a dots is a repository and
    /// no project: what acts there acts on its `dots.yaml`.
    fn project_at(&self, root: &Path) -> Result<Option<PathBuf>> {
        if self.0.dots().holding(root)?.is_some() {
            return Ok(None);
        }
        project_root::resolve_project_root(root)
    }

    /// Read-only: what the project declares and this machine does not hold,
    /// and what an earlier release left in it. Answered from the project's
    /// own files and the Store, with nothing acquired.
    #[tracing::instrument(name = "project.plan", skip_all, fields(root = %root.display()), err)]
    pub fn plan(&self, root: &Path) -> Result<ProjectEnvironmentPlan> {
        let canonical = self.project_at(root)?.ok_or_else(|| UzeError::NoProject {
            hint: "a plan is about a project; stand inside one".to_owned(),
        })?;
        let manifest = manifest::load(&canonical)?.unwrap_or_default();
        let stale_projection = self.stale_projection(&canonical);
        let missing: Vec<String> = self
            .declared_health(&manifest)
            .into_iter()
            .filter(DeclaredPluginHealth::is_missing)
            .map(|plugin| plugin.plugin)
            .collect();

        // A marketplace declared as a path outside the project is a
        // directory on one machine. It resolves here and nowhere else —
        // including for the person who wrote it, on their next machine.
        let unreproducible_marketplaces: Vec<String> = manifest
            .marketplaces
            .iter()
            .filter(|(_, declared)| {
                declared.git.is_none()
                    && declared
                        .path
                        .as_deref()
                        .is_some_and(|path| !stays_inside_the_project(path))
            })
            .map(|(name, _)| name.clone())
            .collect();

        Ok(ProjectEnvironmentPlan {
            held_differently: self.held_differently(&canonical, &manifest),
            unread_files: if super::earlier::regions::applies_at(&canonical) {
                uze_core::project_earlier::unread_files(&canonical)
            } else {
                Vec::new()
            },
            missing,
            stale_projection,
            unreproducible_marketplaces,
        })
    }

    /// Each declared plugin, and whether this machine's Store holds it or
    /// never will, by the catalogues as they were last read.
    pub(super) fn declared_health(
        &self,
        manifest: &manifest::ProjectManifest,
    ) -> Vec<DeclaredPluginHealth> {
        let installed: BTreeSet<String> = self
            .0
            .installed_packages()
            .into_iter()
            .map(|package| package.id.as_str().to_owned())
            .collect();
        let absent = |plugin: &str, marketplace: &str| {
            !installed.contains(&format!("{plugin}@{marketplace}"))
        };
        let asked: BTreeSet<&str> = manifest
            .declared_plugins()
            .filter(|(plugin, marketplace)| absent(plugin, marketplace))
            .map(|(_, marketplace)| marketplace)
            .collect();
        let offered = self
            .0
            .marketplace()
            .offered(&[], |marketplace| asked.contains(marketplace))
            .unwrap_or_default();
        let is_an_extension = |plugin: &str, marketplace: &str| {
            absent(plugin, marketplace)
                && offered.iter().any(|offered| {
                    offered.marketplace == marketplace
                        && offered.manifest.kind_of(plugin) == Some(Kind::Extension)
                })
        };
        manifest
            .declared_plugins()
            .map(|(plugin, marketplace)| DeclaredPluginHealth {
                plugin: plugin.to_owned(),
                package: format!("{plugin}@{marketplace}"),
                installed: !absent(plugin, marketplace),
                not_a_plugin: SkippedPlugin::once_carrying_extensions(plugin, marketplace)
                    .or_else(|| {
                        is_an_extension(plugin, marketplace)
                            .then(|| SkippedPlugin::extensions(plugin, marketplace, &[plugin]))
                    })
                    .map(|skipped| skipped.reason),
            })
            .collect()
    }

    /// The declared plugins this machine holds from another repository, or
    /// keeps at another ref, than the project declares. The machine has one
    /// version of each plugin for every project, so this is named and never
    /// settled by anything but the person.
    ///
    /// The ref is compared as declared, whatever commit is installed: two
    /// refs that name one commit today are still two answers to what moves
    /// the plugin. One read from a linked checkout has neither to compare.
    pub(super) fn held_differently(
        &self,
        canonical: &Path,
        manifest: &manifest::ProjectManifest,
    ) -> Vec<HeldDifferently> {
        manifest
            .declared_plugins()
            .filter_map(|(plugin, marketplace)| {
                let installed = self
                    .0
                    .package_by_name(&format!("{plugin}@{marketplace}"))
                    .ok()?;
                let (_, wanted) =
                    Self::declared_request(canonical, manifest, plugin, marketplace).ok()?;
                Some(HeldDifferently {
                    plugin: plugin.to_owned(),
                    marketplace: marketplace.to_owned(),
                    difference: self.difference_from(&installed, wanted)?,
                })
            })
            .collect()
    }

    /// How `installed` differs from what `wanted` declares, if it does.
    fn difference_from(
        &self,
        installed: &StoredPackage,
        wanted: MarketplaceRequest,
    ) -> Option<Difference> {
        let uze_core::ResolvedSource::Git { url, .. } = &installed.provenance.resolved else {
            return None;
        };
        if !uze_core::acquisition::forge::same_repository(url, &wanted.repository.identity) {
            return Some(Difference::Source {
                held: url.clone(),
                declared: wanted.repository.identity,
            });
        }
        let record = uze_core::state::marketplace_get(&self.0.home, installed.id.marketplace())
            .ok()
            .flatten();
        let held = match record {
            Some(record) => {
                MarketplaceRequest::following(&record, installed)
                    .ok()?
                    .reference
            }
            None => installed
                .provenance
                .declared_ref
                .as_ref()
                .and_then(DeclaredRef::named)
                .map(str::to_owned),
        };
        (held != wanted.reference).then_some(Difference::Ref {
            held,
            declared: wanted.reference,
        })
    }

    /// Whether `AGENTS.md`, or a harness's file bridged to it, still
    /// carries a region an earlier release wrote, which `uze install`
    /// removes. Asked of the primary checkout only: a slot's files are its
    /// branch's, and the cleanup never runs there.
    ///
    /// One read of each file, and no harness is asked anything.
    fn stale_projection(&self, canonical: &Path) -> Option<StaleProjection> {
        let plan = super::earlier::regions::pending(self.0, canonical)?;
        let projected_identity = plan.remove.into_iter().next().or_else(|| {
            plan.bridges
                .iter()
                .any(|bridge| !matches!(bridge.fate, BridgeFate::Kept(_)))
                .then(|| uze_core::project_earlier::INSTRUCTION_BRIDGE.to_owned())
        })?;
        let region = projected_identity.rsplit_once('/').map_or_else(
            || projected_identity.clone(),
            |(prefix, _)| prefix.to_owned(),
        );
        Some(StaleProjection {
            region,
            projected_identity,
        })
    }

    /// Whether `dir` is a project's own root — the directory a path names
    /// when it names a project, as opposed to one somewhere inside it.
    #[tracing::instrument(name = "project.is_root", skip_all, fields(dir = %dir.display()))]
    pub fn is_root(&self, dir: &Path) -> bool {
        let Ok(canonical) = dir.canonical() else {
            return false;
        };
        project_root::resolve_project_root(&canonical)
            .ok()
            .flatten()
            .is_some_and(|root| root == canonical)
    }

    /// Installs a plugin on this machine and declares it in the project.
    #[tracing::instrument(name = "project.add", skip_all, fields(plugin = %plugin, marketplace = %uze_platform::redact::redact(marketplace), root = %root.display()), err)]
    pub fn add(
        &self,
        plugin: &str,
        marketplace: &str,
        root: &Path,
        authority: &dyn TrustAuthority,
        name_authority: &dyn NameCollisionAuthority,
    ) -> Result<AddPluginReport> {
        self.0.begin_operation();
        let canonical = project_root::resolve_project_root(root)?;
        // The plugins UZE bundles are not a project's to declare: the
        // machine's own bootstrap installs them for every project, so an
        // entry recording one is a line that cannot be acted on. A directory
        // that is no project takes the same road: the machine half alone,
        // and the report says nothing was declared.
        let bundled = marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE
            && uze_core::manifest::BUNDLED_PLUGINS.contains(&plugin);
        if !bundled && let Some(dots) = self.0.dots().holding(root)? {
            return self
                .0
                .dots()
                .add_plugin(&dots, plugin, marketplace, authority, name_authority);
        }
        let Some(canonical) = canonical.filter(|_| !bundled) else {
            // No mutation lock taken here: the call below takes it, and it
            // is not re-entrant.
            return self.0.marketplace().install_plugin_resolving(
                &format!("{plugin}@{marketplace}"),
                authority,
                name_authority,
            );
        };
        // Asked before anything is installed, and again under the mutation
        // lock the declaration is written under.
        Self::declarable(&canonical, plugin, marketplace)?;
        // What the plugin's copies were judged against before this add:
        // a copy matching it is the plugin's and follows the new revision.
        let previous = self.installed_rules(plugin, marketplace);

        let placed = self.install_to_declare(
            plugin,
            marketplace,
            true,
            &|| Self::declarable(&canonical, plugin, marketplace),
            authority,
            name_authority,
        )?;
        let declaration = placed
            .request
            .as_ref()
            .map_or_else(DeclaredMarketplace::default, |request| {
                declared_marketplace_for(request, placed.linked_source.clone(), &canonical)
            });
        manifest::declare_plugin(&canonical, plugin, marketplace, &declaration)?;
        let rules = self.follow_rules(&checkout_of(&canonical), plugin, marketplace, previous)?;
        Ok(AddPluginReport {
            declared: true,
            rules,
            ..placed.report
        })
    }

    /// The machine half of declaring a plugin: declared only once the Store
    /// holds it, so no declaration names a package this machine failed to
    /// install. `declaring` is the declaration as it is, or why it cannot
    /// take the plugin, and is asked under the lock the answer is kept under.
    /// `asked_by_person` is whether the person adds it for themselves too,
    /// which one who adds it to a dots does not.
    pub(super) fn install_to_declare(
        &self,
        plugin: &str,
        marketplace: &str,
        asked_by_person: bool,
        declaring: &dyn Fn() -> Result<manifest::ProjectManifest>,
        authority: &dyn TrustAuthority,
        name_authority: &dyn NameCollisionAuthority,
    ) -> Result<ToDeclare> {
        if marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE {
            let report = self.install_built_in(plugin, asked_by_person, authority)?;
            let mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
            declaring()?;
            return Ok(ToDeclare {
                report,
                request: None,
                linked_source: None,
                _mutation: mutation,
            });
        }
        let mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        let manifest = declaring()?;
        let registered = uze_core::state::marketplace_get(&self.0.home, marketplace)?
            .ok_or_else(|| UzeError::UnknownMarketplace(marketplace.to_owned()))?;
        let request = Self::request_to_add(
            marketplace,
            &registered,
            manifest.marketplaces.get(marketplace),
        )?;
        let report = self.0.plugins().install_materialized(
            self.resolve(plugin, marketplace, &request)?
                .asked_by_person(asked_by_person),
            marketplace,
            None,
            authority,
            name_authority,
            registered.origin(),
        )?;
        let linked_source = registered.link.map(|link| {
            request
                .repository
                .subpath
                .directory_in(&link)
                .unwrap_or(link)
        });
        Ok(ToDeclare {
            report,
            request: Some(request),
            linked_source,
            _mutation: mutation,
        })
    }

    /// The project's manifest, once it lists `plugin` under no other
    /// marketplace than `marketplace`.
    fn declarable(
        canonical: &Path,
        plugin: &str,
        marketplace: &str,
    ) -> Result<manifest::ProjectManifest> {
        let manifest = manifest::load(canonical)?.unwrap_or_default();
        match manifest.marketplace_of(plugin) {
            Some(declared) if declared != marketplace => Err(UzeError::MarketplaceMismatch {
                plugin: plugin.to_owned(),
                expected: declared.to_owned(),
                found: marketplace.to_owned(),
            }),
            _ => Ok(manifest),
        }
    }

    /// What adding a plugin of `marketplace` reads: where this machine
    /// registered it, at the ref the project declares it at when it does.
    ///
    /// A marketplace name means one repository. The project naming one and
    /// the machine another is a question only a person can settle.
    fn request_to_add(
        marketplace: &str,
        registered: &uze_core::state::MarketplaceRecord,
        declared: Option<&DeclaredMarketplace>,
    ) -> Result<MarketplaceRequest> {
        let registered = MarketplaceRequest::declared(&registered.source)?;
        let Some(declared) = declared else {
            return Ok(registered);
        };
        if let Some(git) = &declared.git
            && !uze_core::acquisition::forge::same_repository(git, &registered.repository.identity)
        {
            return Err(UzeError::MarketplaceConflict {
                name: marketplace.to_owned(),
                existing: registered.repository.identity,
                requested: git.clone(),
            });
        }
        Ok(registered.at(DeclaredRef::new(declared.r#ref.as_deref())))
    }

    /// Brings a built-in plugin to this binary's bytes and reports it as an
    /// add does, whether or not the machine had it.
    fn install_built_in(
        &self,
        plugin: &str,
        asked_by_person: bool,
        authority: &dyn TrustAuthority,
    ) -> Result<AddPluginReport> {
        let marketplace = uze_core::manifest::BUILT_IN_MARKETPLACE;
        let materialized =
            crate::bootstrap::materialize(Kind::Plugin, plugin)?.asked_by_person(asked_by_person);
        match self.settle_built_in(plugin, materialized, authority)? {
            SettledBuiltIn::Installed(report) => Ok(*report),
            SettledBuiltIn::Held(reason) => Err(UzeError::LifecycleBlocked(format!(
                "`{plugin}@{marketplace}` was not brought to this uze's bytes: {reason}"
            ))),
            // The Store is idempotent by origin: installing what it now
            // holds answers with that package's report and changes nothing.
            SettledBuiltIn::Replaced(_) | SettledBuiltIn::Unchanged => {
                let held = self.0.package_by_name(&format!("{plugin}@{marketplace}"))?;
                let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
                self.0.plugins().install_materialized(
                    uze_core::MaterializedPackage::borrowed(held.root, held.provenance)
                        .asked_by_person(asked_by_person),
                    marketplace,
                    None,
                    authority,
                    &uze_core::naming::NoNameCollisionAuthority,
                    SourceOrigin::Project,
                )
            }
        }
    }

    /// One declared plugin of the marketplace built into uze, in `update`:
    /// brought to the running binary's bytes, which is the only newer
    /// revision it has.
    fn update_built_in(
        &self,
        plugin: String,
        authority: &dyn TrustAuthority,
    ) -> Result<UpdateOutcome> {
        let deliveries = match self.settle_built_in(
            &plugin,
            crate::bootstrap::materialize(Kind::Plugin, &plugin)?,
            authority,
        )? {
            SettledBuiltIn::Installed(report) => report.deliveries,
            SettledBuiltIn::Replaced(deliveries) => deliveries,
            SettledBuiltIn::Unchanged => {
                return Ok(UpdateOutcome::AlreadyCurrent {
                    plugin,
                    deliveries: Vec::new(),
                });
            }
            SettledBuiltIn::Held(reason) => return Ok(UpdateOutcome::Held { plugin, reason }),
        };
        Ok(UpdateOutcome::Moved {
            plugin,
            revision: env!("CARGO_PKG_VERSION").to_owned(),
            deliveries,
        })
    }

    /// Removes a plugin's declaration. The Store keeps the bytes: another
    /// project may want them, and this command is about what *this* project
    /// declares.
    #[tracing::instrument(name = "project.remove", skip_all, fields(plugin = %plugin, root = %root.display()), err)]
    pub fn remove(&self, plugin: &str, root: &Path) -> Result<RemoveProjectPluginReport> {
        if let Some(dots) = self.0.dots().holding(root)? {
            return self.0.dots().remove_plugin(&dots, plugin);
        }
        let Some(canonical) = project_root::resolve_project_root(root)? else {
            self.0.marketplace().refuse_an_extension(plugin)?;
            return Err(UzeError::NoProjectEnvironment {
                plugin: plugin.to_owned(),
            });
        };
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        let Some(manifest) = manifest::load(&canonical)? else {
            self.0.marketplace().refuse_an_extension(plugin)?;
            return Ok(RemoveProjectPluginReport::NothingDeclared);
        };
        // `name@marketplace` is how the plugin was added, so it is also how
        // it is taken out; the project itself names it by `name` alone.
        let (name, asked) = plugin
            .split_once('@')
            .map_or((plugin, None), |(name, marketplace)| {
                (name, Some(marketplace))
            });
        let Some(marketplace) = manifest
            .marketplace_of(name)
            .filter(|declared| asked.is_none_or(|asked| asked == *declared))
        else {
            self.0.marketplace().refuse_an_extension(plugin)?;
            return Ok(RemoveProjectPluginReport::NotDeclared {
                plugin: plugin.to_owned(),
            });
        };
        let checkout = checkout_of(&canonical);
        let judged = self.judged_rules(name, marketplace, &checkout);
        manifest::undeclare_plugin(&canonical, name)?;
        let rules = judged
            .map(|expected| {
                self.converge_rules(
                    &checkout,
                    &Namespace::new(name, marketplace),
                    &expected,
                    &Expected::Known(Vec::new()),
                )
            })
            .transpose()?
            .filter(|copies| !copies.is_quiet());

        Ok(RemoveProjectPluginReport::Removed {
            plugin: plugin.to_owned(),
            rules,
            still_applies: Some(format!("{name}@{marketplace}"))
                .filter(|id| self.is_the_persons_here(id, &checkout)),
        })
    }

    /// Moves each plugin this project declares to where the `ref:` it is
    /// declared at points now, for everything on this machine that uses it.
    ///
    /// The half `install` deliberately does not do: a command that adds what
    /// is missing never moves what is there, so moving has to be asked for.
    /// A full commit as `ref:` holds the plugin where it is.
    ///
    /// With no `plugin`, every plugin the manifest declares; with one, only
    /// that one. The project's own files are left as they are, apart from
    /// the copies of the plugin's rules, which follow it.
    ///
    /// Resolution goes through the same request `add` and `install` make, so
    /// the three cannot drift in how they resolve. The trust question is
    /// asked per plugin by the install itself, and a revision that
    /// introduces executable capability the installed one did not have is
    /// held rather than applied — with the rest proceeding.
    #[tracing::instrument(name = "project.update", skip_all, fields(root = %root.display()), err)]
    pub fn update(
        &self,
        root: &Path,
        plugin: Option<&str>,
        machine: bool,
        authority: &dyn TrustAuthority,
    ) -> Result<UpdateReport> {
        self.0.begin_operation();
        // `-m` states machine scope even inside a project; and where there
        // is no project, the machine half alone is all there is. Either
        // way: every installed package re-resolved from its own source, and
        // no project file written anywhere because there is none to write
        // into.
        if machine {
            return self.update_machine(plugin, authority);
        }
        if let Some(dots) = self.0.dots().holding(root)? {
            let manifest = self.0.dots().manifest(&dots)?;
            let scope = UpdateScope::Dots;
            return self.update_declared(dots.root(), &manifest, scope, plugin, authority);
        }
        let Some(canonical) = project_root::resolve_project_root(root)? else {
            return self.update_machine(plugin, authority);
        };
        let manifest = manifest::load(&canonical)?.unwrap_or_default();
        self.update_declared(
            &canonical,
            &manifest,
            UpdateScope::Project,
            plugin,
            authority,
        )
    }

    /// Moves what `manifest`, read at `root`, declares. Only a project keeps
    /// copies of its plugins' rules, which follow them.
    fn update_declared(
        &self,
        root: &Path,
        manifest: &manifest::ProjectManifest,
        scope: UpdateScope,
        plugin: Option<&str>,
        authority: &dyn TrustAuthority,
    ) -> Result<UpdateReport> {
        let declared: Vec<_> = manifest
            .declared_plugins()
            .filter(|(name, _)| plugin.is_none_or(|wanted| wanted == *name))
            .map(|(name, marketplace)| {
                let request = Self::declared_request(root, manifest, name, marketplace);
                (name.to_owned(), marketplace.to_owned(), request)
            })
            .collect();
        if let Some(wanted) = plugin
            && declared.is_empty()
        {
            self.0.marketplace().refuse_an_extension(wanted)?;
            return Err(UzeError::PluginNotUsedByProject {
                plugin: wanted.to_owned(),
            });
        }

        let wanted: Vec<(String, MarketplaceRequest)> = declared
            .iter()
            .filter_map(|(_, marketplace, request)| {
                let (_, request) = request.as_ref().ok()?;
                Some((marketplace.clone(), request.clone()))
            })
            .collect();
        super::marketplace::prefetch_mirrors(
            &self.0.home,
            &self.0.mirrors_fetched,
            &self.0.marketplace_catalogues,
            &wanted,
            None,
        );

        let mut outcomes = Vec::new();
        let mut rules = Vec::new();
        let checkout = (scope == UpdateScope::Project).then(|| checkout_of(root));
        for (name, marketplace, request) in declared {
            if let Some(gone) = SkippedPlugin::once_carrying_extensions(&name, &marketplace) {
                outcomes.push(UpdateOutcome::Held {
                    plugin: name,
                    reason: gone.reason,
                });
                continue;
            }
            match self.update_one(checkout.as_deref(), &name, &marketplace, request, authority) {
                Ok((outcome, copies)) => {
                    outcomes.push(outcome);
                    rules.extend(copies);
                }
                // One named is refused; among the rest it is theirs to say.
                Err(error @ UzeError::IsAnExtension { .. }) if plugin.is_none() => {
                    outcomes.push(UpdateOutcome::Held {
                        plugin: name,
                        reason: error.to_string(),
                    });
                }
                Err(UzeError::NotInCatalogue { marketplace, .. }) if plugin.is_none() => {
                    outcomes.push(UpdateOutcome::NotInCatalogue {
                        plugin: name,
                        marketplace,
                    });
                }
                Err(error) => return Err(error),
            }
        }

        Ok(UpdateReport {
            scope,
            outcomes,
            rules,
        })
    }

    /// One declared plugin brought to where its declaration points now, and
    /// what following it did to its copies in `checkout`. Takes no mutation
    /// lock of its own around `Plugins::update`, which takes one.
    fn update_one(
        &self,
        checkout: Option<&Path>,
        name: &str,
        marketplace: &str,
        request: Result<(PackageSource, MarketplaceRequest)>,
        authority: &dyn TrustAuthority,
    ) -> Result<(UpdateOutcome, Option<RuleCopies>)> {
        let previous_rules = self.installed_rules(name, marketplace);
        let follow = |previous| match checkout {
            Some(checkout) => self.follow_rules(checkout, name, marketplace, previous),
            None => Ok(None),
        };
        if marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE {
            let outcome = self.update_built_in(name.to_owned(), authority)?;
            let rules = follow(previous_rules)?;
            return Ok((outcome, rules));
        }
        let held = |reason: String| {
            Ok((
                UpdateOutcome::Held {
                    plugin: name.to_owned(),
                    reason,
                },
                None,
            ))
        };
        let (fetch_source, request) = request?;
        {
            let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
            self.register_marketplace(marketplace, fetch_source, &request.repository.identity)?;
        }

        let qualified = format!("{name}@{marketplace}");
        let before = self.installed_revision(&qualified);
        // The first resolution after `uze market unlink` puts back the
        // commit held before the link.
        if let Ok(installed) = self.0.package_by_name(&qualified)
            && let Some(restoration) = self.0.plugins().restore_pinned(
                &installed,
                authority,
                crate::application::marketplace::Fetch::Allowed,
            )
        {
            return Ok((restored_outcome(name.to_owned(), restoration)?, None));
        }
        // Replacing, not installing over: the Store is idempotent by
        // origin, so installing again hands back what is already held.
        // `replace_with` is the path that replaces, and it puts the
        // installed revision back if the new one cannot be delivered.
        let (installed_id, deliveries) = if self.0.package_by_name(&qualified).is_ok() {
            let materialized = request.materialize(
                Kind::Plugin,
                name,
                super::marketplace::MirrorAt {
                    home: &self.0.home,
                    marketplace,
                    recent: None,
                    fetched: &self.0.mirrors_fetched,
                    catalogues: &self.0.marketplace_catalogues,
                },
            )?;
            match self.0.plugins().replace_with(
                &qualified,
                materialized,
                authority,
                SourceOrigin::Project,
            ) {
                Ok(UpdatePluginReport::Updated {
                    plugin, deliveries, ..
                }) => (plugin.id, deliveries),
                Ok(UpdatePluginReport::Blocked { .. }) => {
                    return held("managed state has drifted; nothing was changed".to_owned());
                }
                Err(UzeError::TrustRequired { detail, .. }) => {
                    return held(format!(
                        "the newer revision asks to execute something new ({detail}); confirm \
                         it explicitly"
                    ));
                }
                Err(error) => return Err(error),
            }
        } else {
            let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
            let report = self.resolve_and_install(
                name,
                marketplace,
                &request,
                authority,
                &uze_core::naming::NoNameCollisionAuthority,
                SourceOrigin::Project,
            )?;
            (report.plugin.id, report.deliveries)
        };
        let outcome = self.outcome_of_update(name.to_owned(), &installed_id, &before, deliveries);
        let rules = follow(previous_rules)?;
        Ok((outcome, rules))
    }

    /// The machine half of `update`, stated explicitly by `-m` or taken
    /// because there is no project: every installed package — or the one
    /// named — re-resolved from its own source, with no project file
    /// touched and the report naming each package it moved.
    ///
    /// Best-effort like the project update: one package's failure never
    /// stops the rest, and a blocked or trust-held update leaves the
    /// installed revision untouched — `Plugins::update` inspects before it
    /// detaches. A block is an outcome in the report rather than an error,
    /// so the caller can show every package's answer before failing on it.
    fn update_machine(
        &self,
        plugin: Option<&str>,
        authority: &dyn TrustAuthority,
    ) -> Result<UpdateReport> {
        let targets: Vec<String> = match plugin {
            Some(wanted) => match self.0.package_by_name(wanted) {
                Ok(package) => vec![package.id.as_str().to_owned()],
                Err(error) => {
                    self.0.marketplace().refuse_an_extension(wanted)?;
                    return Err(error);
                }
            },
            None => self
                .0
                .installed_packages()
                .iter()
                .map(|package| package.id.as_str().to_owned())
                .collect(),
        };
        let mut outcomes = Vec::new();
        for id in targets {
            if super::earlier::only_carried_extensions(&id) {
                outcomes.push(UpdateOutcome::Held {
                    reason: format!(
                        "it carried extensions alone, which the workspace installs now; \
                         `uze remove {id} -m` takes this copy off"
                    ),
                    plugin: id,
                });
                continue;
            }
            let before = self.installed_revision(&id);
            if let Ok(installed) = self.0.package_by_name(&id)
                && let Some(restoration) = self.0.plugins().restore_pinned(
                    &installed,
                    authority,
                    crate::application::marketplace::Fetch::Allowed,
                )
            {
                outcomes.push(restored_outcome(id, restoration)?);
                continue;
            }
            match self.0.plugins().update(&id, authority) {
                Ok(UpdatePluginReport::Updated { deliveries, .. }) => {
                    outcomes.push(self.outcome_of_update(id.clone(), &id, &before, deliveries));
                }
                Ok(UpdatePluginReport::Blocked { plan, .. }) => {
                    outcomes.push(UpdateOutcome::Blocked {
                        plugin: id,
                        reason: format!("managed state has drifted ({plan:?})"),
                    });
                }
                Err(UzeError::TrustRequired { detail, .. }) => {
                    outcomes.push(UpdateOutcome::Held {
                        plugin: id,
                        reason: format!(
                            "the newer revision asks to execute something new ({detail}); \
                             confirm it explicitly"
                        ),
                    });
                }
                Err(error @ UzeError::IsAnExtension { .. }) if plugin.is_none() => {
                    outcomes.push(UpdateOutcome::Held {
                        reason: format!("{error}; `uze remove {id} -m` takes this copy off"),
                        plugin: id,
                    });
                }
                Err(UzeError::NotInCatalogue { name, marketplace }) if plugin.is_none() => {
                    outcomes.push(UpdateOutcome::NotInCatalogue {
                        plugin: name,
                        marketplace,
                    });
                }
                Err(error) => return Err(error),
            }
        }
        Ok(UpdateReport {
            scope: UpdateScope::Machine,
            outcomes,
            rules: Vec::new(),
        })
    }

    /// What bringing `plugin` up to date came to, judged by what the Store
    /// holds under `installed_id` now against what it held `before`.
    fn outcome_of_update(
        &self,
        plugin: String,
        installed_id: &str,
        before: &InstalledRevision,
        deliveries: Vec<HarnessDeliveryReport>,
    ) -> UpdateOutcome {
        let after = self.installed_revision(installed_id);
        if after.content == before.content {
            return UpdateOutcome::AlreadyCurrent { plugin, deliveries };
        }
        let linked = self
            .0
            .package_by_name(installed_id)
            .ok()
            .and_then(|package| self.linked_source(package.id.marketplace()));
        match linked {
            Some(linked_source) => UpdateOutcome::FollowedLink {
                plugin,
                linked_source,
                deliveries,
            },
            None => UpdateOutcome::Moved {
                plugin,
                revision: after.named_against(before),
                deliveries,
            },
        }
    }

    /// One plugin's copies, carried from the revision they were judged
    /// against before it was added or updated to the one installed now.
    fn follow_rules(
        &self,
        checkout: &Path,
        name: &str,
        marketplace: &str,
        previous: Option<Expected>,
    ) -> Result<Option<RuleCopies>> {
        let Some(next) = self.installed_rules(name, marketplace) else {
            return Ok(None);
        };
        let copies = self.converge_rules(
            checkout,
            &Namespace::new(name, marketplace),
            previous.as_ref().unwrap_or(&next),
            &next,
        )?;
        Ok((!copies.is_quiet()).then_some(copies))
    }

    /// Puts back, for every plugin the project declares, the commit pinned
    /// before its marketplace was linked, once it is unlinked
    /// ([`super::lifecycle::update::PinRestoration`]): what an install
    /// resolves first. A pin that needs the network is a skip, said.
    fn restore_declared_pins(
        &self,
        manifest: &manifest::ProjectManifest,
        authority: &dyn TrustAuthority,
    ) -> Result<InstallProgress> {
        let mut progress = InstallProgress::default();
        for (name, marketplace) in manifest.declared_plugins() {
            let Ok(installed) = self.0.package_by_name(&format!("{name}@{marketplace}")) else {
                continue;
            };
            let Some(restoration) = self.0.plugins().restore_pinned(
                &installed,
                authority,
                crate::application::marketplace::Fetch::Allowed,
            ) else {
                continue;
            };
            let skip = |reason: String| SkippedPlugin::new(name, marketplace, reason);
            match restoration {
                Ok(PinRestoration::Restored {
                    report: UpdatePluginReport::Updated { deliveries, .. },
                    ..
                }) => {
                    progress.record_undelivered(name, &deliveries);
                    progress.updated.push(name.to_owned());
                }
                Ok(PinRestoration::Restored { .. }) => progress.skipped.push(skip(
                    "managed state has drifted; the linked checkout's build was kept".to_owned(),
                )),
                Ok(PinRestoration::NeedsNetwork(error)) => {
                    progress.skipped.push(skip(error.to_string()));
                }
                Err(error @ UzeError::TrustRequired { .. }) => {
                    progress.skipped.push(skip(error.to_string()));
                }
                Err(error) => return Err(error),
            }
        }
        Ok(progress)
    }

    /// The working copy `marketplace` is linked to on this machine, if any.
    fn linked_source(&self, marketplace: &str) -> Option<PathBuf> {
        uze_core::state::marketplace_get(&self.0.home, marketplace)
            .ok()
            .flatten()
            .and_then(|record| record.link)
    }

    /// What decides whether an update changed a package is its content: a
    /// linked marketplace resolves to the same working-copy path however much
    /// its files change, and a new commit can carry the same bytes.
    fn installed_revision(&self, id: &str) -> InstalledRevision {
        let package = self.0.package_by_name(id).ok();
        InstalledRevision {
            content: package
                .as_ref()
                .and_then(|package| self.0.store.digest(package).ok()),
            provenance: package
                .map(|package| package.provenance.resolved.display())
                .unwrap_or_default(),
        }
    }

    /// Brings the project's declared environment about, over the same
    /// lifecycle an ordinary add uses
    /// (`authorize → prepare → ingest → republish → attach`): every plugin
    /// `agents.yaml` declares that this machine lacks is installed from the
    /// source and `ref:` the manifest declares, so a machine that cloned the
    /// repository and never ran `market add` needs nothing else. One the
    /// machine holds is done, whatever its revision: moving it is `update`'s.
    /// A built-in plugin follows the running binary, its only source.
    ///
    /// `authority` is honored exactly as it is in `add`:
    /// `install_materialized`'s own `authorize()` call is what enforces
    /// the trust boundary, per plugin, so this function does no trust
    /// reasoning of its own.
    ///
    /// Stops at the first plugin that fails to acquire or install and
    /// returns that error — an install is either fully applied or (for
    /// whichever plugins came before the failure) partially applied with
    /// the failure surfaced, never silently partial. Plugins already
    /// installed are left untouched; already-successful ones are not
    /// rolled back on a later failure, matching `Project::add`'s own
    /// no-transaction model (the Store has no all-or-nothing multi-package
    /// primitive to build one on).
    #[tracing::instrument(name = "project.install", skip_all, fields(root = %root.display()), err)]
    pub fn install(&self, root: &Path, authority: &dyn TrustAuthority) -> Result<InstallReport> {
        self.0.begin_operation();
        let canonical = self.project_at(root)?;
        // No project here: there is nothing declared to bring about, and
        // creating an `agents.yaml` would turn the directory into a project
        // by being stood in — the exact thing the resolution above refuses.
        // The answer is a report of its own, which the verb reports as
        // "nothing was declared".
        let Some(canonical) = canonical else {
            return Ok(InstallReport::NoProject);
        };
        // `install` is an explicit act of setting this project up, so it is
        // the right moment to create the file a person edits — unlike
        // opening the client, which must write nothing into a repository
        // somebody is only looking at.
        manifest::ensure_exists(&canonical)?;
        let manifest = manifest::load(&canonical)?.unwrap_or_default();

        let progress = self.install_declared(&canonical, &manifest, authority)?;

        // The declared plugins' rules, which live in the checkout rather
        // than on the machine: a copy missing is restored from the installed
        // plugin, and one that differs from it is named and left.
        let rules = self.converge_declared_rules(&canonical, &manifest)?;

        // What an earlier release wrote into `AGENTS.md` and the bridges
        // beside it, taken out once in a main working tree. Nothing is
        // written into either otherwise. A cleanup that failed fails the
        // command: swallowed, it reported `NoChanges` over a read-only
        // `AGENTS.md`.
        let plan = self.plan(&canonical)?;
        let reconciled = plan.stale_projection.is_some();
        if reconciled {
            self.0.context().reconcile(&canonical)?;
        }

        let done = InstalledProject {
            held_differently: plan.held_differently,
            unread_files: plan.unread_files,
            reconciled,
            rules,
            ..self.installed(&manifest, progress)
        };
        Ok(if done.is_quiet() {
            InstallReport::NoChanges
        } else {
            InstallReport::Installed(Box::new(done))
        })
    }

    /// Brings about the plugins `manifest`, read at `root`, declares.
    pub(super) fn install_declared(
        &self,
        root: &Path,
        manifest: &manifest::ProjectManifest,
        authority: &dyn TrustAuthority,
    ) -> Result<InstallProgress> {
        let mut progress = self.restore_declared_pins(manifest, authority)?;
        self.install_missing(root, manifest, authority, &mut progress)?;
        self.settle_built_ins(manifest, authority, &mut progress)?;
        Ok(progress)
    }

    /// What `progress` did for `manifest`, as its report says it.
    pub(super) fn installed(
        &self,
        manifest: &manifest::ProjectManifest,
        progress: InstallProgress,
    ) -> InstalledProject {
        let InstallProgress {
            installed,
            updated,
            skipped,
            undelivered,
        } = progress;
        let moved: Vec<&str> = installed
            .iter()
            .chain(&updated)
            .map(String::as_str)
            .collect();
        InstalledProject {
            revisions: moved
                .iter()
                .filter_map(|plugin| {
                    let marketplace = manifest.marketplace_of(plugin)?;
                    let revision = self.revision_of(&format!("{plugin}@{marketplace}"))?;
                    Some(((*plugin).to_owned(), revision))
                })
                .collect(),
            already_installed: self
                .declared_health(manifest)
                .iter()
                .filter(|plugin| plugin.installed && !moved.contains(&plugin.plugin.as_str()))
                .count(),
            plugins: installed,
            updated,
            skipped,
            undelivered,
            ..InstalledProject::default()
        }
    }

    /// What a person compares an installed plugin's revision by: its commit,
    /// or this uze's version for one built into it. `None` for one read from
    /// a directory, which has no revision.
    fn revision_of(&self, qualified: &str) -> Option<String> {
        match self.0.package_by_name(qualified).ok()?.provenance.resolved {
            uze_core::ResolvedSource::Git { commit, .. } => Some(commit),
            uze_core::ResolvedSource::Embedded { .. } => Some(env!("CARGO_PKG_VERSION").to_owned()),
            uze_core::ResolvedSource::Local { .. } => None,
        }
    }

    /// Installs every declared plugin this machine lacks from the source and
    /// `ref:` its marketplace is declared at. The built-in marketplace's
    /// follow the binary, in a phase of their own.
    fn install_missing(
        &self,
        canonical: &Path,
        manifest: &manifest::ProjectManifest,
        authority: &dyn TrustAuthority,
        progress: &mut InstallProgress,
    ) -> Result<()> {
        let mut reachable = Vec::new();
        for (plugin, marketplace) in manifest.declared_plugins() {
            if marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE
                || self
                    .0
                    .package_by_name(&format!("{plugin}@{marketplace}"))
                    .is_ok()
            {
                continue;
            }
            // A marketplace this machine cannot reach *by declaration* — a
            // path only its author has — is skipped and named, not fatal.
            // A project declaring one is not broken for everybody else who
            // clones it, and failing the whole command over it hands a
            // contributor nothing where they could have had all but one.
            let reason = match Self::declared_request(canonical, manifest, plugin, marketplace) {
                Ok((source, request)) => {
                    reachable.push((plugin, source, (marketplace.to_owned(), request)));
                    continue;
                }
                Err(UzeError::MissingPath(path)) => format!(
                    "its marketplace is declared at {}, which this machine does not have",
                    path.display()
                ),
                Err(UzeError::ForeignDeclaredPath { path, .. }) => format!(
                    "its marketplace is declared at {}, outside the project and owned by another \
                     account",
                    path.display()
                ),
                Err(error) => return Err(error),
            };
            progress
                .skipped
                .push(SkippedPlugin::new(plugin, marketplace, reason));
        }
        if reachable.is_empty() {
            return Ok(());
        }

        let wanted: Vec<(String, MarketplaceRequest)> = reachable
            .iter()
            .map(|(_, _, wanted)| wanted.clone())
            .collect();
        super::marketplace::prefetch_mirrors(
            &self.0.home,
            &self.0.mirrors_fetched,
            &self.0.marketplace_catalogues,
            &wanted,
            Some(super::marketplace::RECENT),
        );
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        for (plugin, source, (marketplace, request)) in reachable {
            self.register_marketplace(&marketplace, source, &request.repository.identity)?;
            let installed = self.resolve_and_install(
                plugin,
                &marketplace,
                &request,
                authority,
                &uze_core::naming::NoNameCollisionAuthority,
                SourceOrigin::Project,
            );
            let report = match installed {
                Err(UzeError::IsAnExtension { .. }) => {
                    progress.skipped.push(SkippedPlugin::extensions(
                        plugin,
                        &marketplace,
                        &[plugin],
                    ));
                    continue;
                }
                Err(UzeError::NotInCatalogue { .. }) => {
                    progress
                        .skipped
                        .push(SkippedPlugin::not_in_catalogue(plugin, &marketplace));
                    continue;
                }
                installed => installed?,
            };
            progress.record_undelivered(plugin, &report.deliveries);
            progress.installed.push(plugin.to_owned());
        }
        Ok(())
    }

    /// Registers the marketplace the project rooted at `root` declares as
    /// `marketplace`, unless this machine knows it.
    pub(crate) fn register_declared(&self, root: &Path, marketplace: &str) -> Result<()> {
        if marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE {
            return Ok(());
        }
        let source = Self::declared_source(root, marketplace)?;
        let request = MarketplaceRequest::declared(&source)?;
        let _mutation = uze_core::persistence::MutationLock::acquire_within(
            &self.0.home,
            super::extensions::UPKEEP_PATIENCE,
        )?;
        self.register_marketplace(marketplace, source, &request.repository.identity)
    }

    /// Where the project rooted at `root` reads `marketplace` from, while
    /// this machine does not know it.
    pub(crate) fn unknown_marketplace(&self, root: &Path, marketplace: &str) -> Option<String> {
        let known = marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE
            || uze_core::state::marketplace_get(&self.0.home, marketplace)
                .ok()?
                .is_some();
        if known {
            return None;
        }
        Some(Self::declared_source(root, marketplace).ok()?.display())
    }

    fn declared_source(root: &Path, marketplace: &str) -> Result<PackageSource> {
        let manifest = manifest::load(root)?.unwrap_or_default();
        let declared = manifest
            .marketplaces
            .get(marketplace)
            .ok_or_else(|| UzeError::UnknownMarketplace(marketplace.to_owned()))?;
        Self::declared_fetch_source(root, marketplace, declared)
    }

    /// Makes sure this machine knows the marketplace, without overruling
    /// what it already knows.
    ///
    /// Identities are compared, not sources: a local clone and the remote
    /// it came from are the same marketplace, and which of the two this
    /// machine reads is its own business. A name already pointing at a
    /// different repository is a conflict only a person can settle.
    fn register_marketplace(
        &self,
        marketplace: &str,
        source: PackageSource,
        identity: &str,
    ) -> Result<()> {
        if let Some(registered) = uze_core::state::marketplace_get(&self.0.home, marketplace)? {
            let known = uze_core::acquisition::marketplace::repository_of(&registered.source)?;
            if uze_core::acquisition::forge::same_repository(&known.identity, identity) {
                return Ok(());
            }
            return Err(UzeError::MarketplaceConflict {
                name: marketplace.to_owned(),
                existing: known.identity,
                requested: identity.to_owned(),
            });
        }
        // The repository, never the project's `ref:`, which each plugin
        // installed for it carries: registered here, a tag the first project
        // to arrive declared became the ref every update on the machine
        // resolved, for every project after it. A ref of the machine's own
        // is `market add`'s to give.
        let source = match source {
            PackageSource::Git {
                url, subdirectory, ..
            } => PackageSource::Git {
                url,
                reference: None,
                subdirectory,
            },
            other => other,
        };
        uze_core::state::marketplace_add_declared(&self.0.home, marketplace, source)?;
        Ok(())
    }

    /// Where the manifest says `marketplace` is read from, for `plugin` of
    /// it, and what that source asks of it.
    fn declared_request(
        canonical: &Path,
        manifest: &manifest::ProjectManifest,
        plugin: &str,
        marketplace: &str,
    ) -> Result<(PackageSource, MarketplaceRequest)> {
        let declared = manifest.marketplaces.get(marketplace).ok_or_else(|| {
            UzeError::MarketplaceMismatch {
                plugin: plugin.to_owned(),
                expected: marketplace.to_owned(),
                found: "not declared in agents.yaml".to_owned(),
            }
        })?;
        let source = Self::declared_fetch_source(canonical, marketplace, declared)?;
        let request = MarketplaceRequest::declared(&source)?;
        Ok((source, request))
    }

    /// Where a declaration says to read the marketplace from. A relative
    /// `path:` is resolved against the project root and canonicalized, so
    /// the source `market add` would have registered and the one a
    /// manifest produces are the same source — two spellings of one
    /// directory would otherwise collide as a conflict under one name.
    fn declared_fetch_source(
        root: &Path,
        marketplace: &str,
        declared: &DeclaredMarketplace,
    ) -> Result<PackageSource> {
        if let Some(url) = &declared.git {
            return Ok(PackageSource::Git {
                url: url.clone(),
                reference: declared.r#ref.clone(),
                subdirectory: declared.subdirectory.clone(),
            });
        }
        let declared_path = declared.path.as_ref().ok_or_else(|| {
            UzeError::UnknownPackage(format!("marketplace `{marketplace}` declares no source"))
        })?;
        let joined = root.join(declared_path);
        let path = joined
            .canonical()
            .map_err(|_| UzeError::MissingPath(joined.clone()))?;
        // A `path:` leaving the project names a directory the clone did not
        // bring. One this user owns is theirs to have declared (a working
        // copy beside the project); one another account owns — anything in
        // a shared `/tmp` — is somebody else's code chosen by a file.
        if !path.starts_with(root) && !project_root::owned_here(&path) {
            return Err(UzeError::ForeignDeclaredPath {
                marketplace: marketplace.to_owned(),
                path,
            });
        }
        Ok(PackageSource::Local { path })
    }

    /// Acquires one plugin from `marketplace`: its installed bytes again when
    /// this machine already holds it from there. One function, so `add`,
    /// `install` and `update` cannot differ in how they resolve.
    fn resolve(
        &self,
        plugin: &str,
        marketplace: &str,
        request: &MarketplaceRequest,
    ) -> Result<uze_core::MaterializedPackage> {
        let installed = self
            .0
            .package_by_name(&format!("{plugin}@{marketplace}"))
            .ok();
        match request.already_held(installed) {
            Some(held) => Ok(held),
            None => request.materialize(
                Kind::Plugin,
                plugin,
                super::marketplace::MirrorAt {
                    home: &self.0.home,
                    marketplace,
                    recent: Some(super::marketplace::RECENT),
                    fetched: &self.0.mirrors_fetched,
                    catalogues: &self.0.marketplace_catalogues,
                },
            ),
        }
    }

    fn resolve_and_install(
        &self,
        plugin: &str,
        marketplace: &str,
        request: &MarketplaceRequest,
        authority: &dyn TrustAuthority,
        name_authority: &dyn NameCollisionAuthority,
        origin: SourceOrigin,
    ) -> Result<AddPluginReport> {
        self.0.plugins().install_materialized(
            self.resolve(plugin, marketplace, request)?,
            marketplace,
            None,
            authority,
            name_authority,
            origin,
        )
    }

    /// The install's phase for the marketplace built into uze: each of its
    /// plugins the manifest declares brought to the running binary's bytes.
    fn settle_built_ins(
        &self,
        manifest: &manifest::ProjectManifest,
        authority: &dyn TrustAuthority,
        progress: &mut InstallProgress,
    ) -> Result<()> {
        let marketplace = uze_core::manifest::BUILT_IN_MARKETPLACE;
        let declared = manifest
            .declared_plugins()
            .filter(|(_, declared)| *declared == marketplace);
        for (plugin, _) in declared {
            if let Some(gone) = SkippedPlugin::once_carrying_extensions(plugin, marketplace) {
                progress.skipped.push(gone);
                continue;
            }
            let settled = match crate::bootstrap::materialize(Kind::Plugin, plugin)
                .and_then(|materialized| self.settle_built_in(plugin, materialized, authority))
            {
                Err(UzeError::IsAnExtension { .. }) => {
                    progress.skipped.push(SkippedPlugin::extensions(
                        plugin,
                        marketplace,
                        &[plugin],
                    ));
                    continue;
                }
                Err(UzeError::NotInCatalogue { .. }) => {
                    progress
                        .skipped
                        .push(SkippedPlugin::not_in_catalogue(plugin, marketplace));
                    continue;
                }
                settled => settled?,
            };
            match settled {
                SettledBuiltIn::Installed(report) => {
                    progress.record_undelivered(plugin, &report.deliveries);
                    progress.installed.push(plugin.to_owned());
                }
                SettledBuiltIn::Replaced(deliveries) => {
                    progress.record_undelivered(plugin, &deliveries);
                    progress.updated.push(plugin.to_owned());
                }
                SettledBuiltIn::Unchanged => {}
                SettledBuiltIn::Held(reason) => {
                    progress
                        .skipped
                        .push(SkippedPlugin::new(plugin, marketplace, reason))
                }
            }
        }
        Ok(())
    }

    /// Brings built-in `plugin` to the running binary's bytes: installed
    /// when the machine lacks it, replaced when its bytes differ, left when
    /// they agree. The binary is the only source, so a difference is another
    /// uze build and is followed, never refused.
    fn settle_built_in(
        &self,
        plugin: &str,
        materialized: uze_core::MaterializedPackage,
        authority: &dyn TrustAuthority,
    ) -> Result<SettledBuiltIn> {
        let marketplace = uze_core::manifest::BUILT_IN_MARKETPLACE;
        let qualified = format!("{plugin}@{marketplace}");
        let stored = match self.0.package_by_name(&qualified) {
            Ok(stored) => stored,
            Err(UzeError::UnknownPackage(_)) => {
                let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
                let report = self.0.plugins().install_materialized(
                    materialized,
                    marketplace,
                    None,
                    authority,
                    &uze_core::naming::NoNameCollisionAuthority,
                    SourceOrigin::Project,
                )?;
                return Ok(SettledBuiltIn::Installed(Box::new(report)));
            }
            Err(error) => return Err(error),
        };
        if self.0.store.digest(&stored)? == materialized.digest()? {
            return Ok(SettledBuiltIn::Unchanged);
        }
        // Held rather than failed: one plugin this machine cannot take does
        // not stop the rest of the project.
        match self.0.plugins().replace_with(
            &qualified,
            materialized,
            authority,
            SourceOrigin::Project,
        ) {
            Ok(UpdatePluginReport::Updated { deliveries, .. }) => {
                Ok(SettledBuiltIn::Replaced(deliveries))
            }
            Ok(UpdatePluginReport::Blocked { .. }) => Ok(SettledBuiltIn::Held(
                "managed state has drifted; nothing was changed".to_owned(),
            )),
            Err(UzeError::TrustRequired { detail, .. }) => Ok(SettledBuiltIn::Held(format!(
                "this uze's revision asks to execute something new ({detail}); confirm it \
                 explicitly"
            ))),
            Err(UzeError::TrustDenied(_)) => Ok(SettledBuiltIn::Held(
                "this uze's revision was not trusted".to_owned(),
            )),
            Err(error) => Err(error),
        }
    }

    /// The plugins this project declares and whether each is installed, for
    /// `uze status` and the overview. Never errors: a manifest that does not
    /// parse is `Malformed`, since both exist to diagnose exactly that.
    #[tracing::instrument(name = "project.declared_plugins", skip_all, fields(root = %root.display()))]
    pub fn declared_plugins(&self, root: &Path) -> DeclaredPlugins {
        let Ok(Some(canonical)) = self.project_at(root) else {
            return DeclaredPlugins::Absent;
        };
        match manifest::load(&canonical) {
            Ok(Some(manifest)) => DeclaredPlugins::Present {
                plugins: self.declared_health(&manifest),
            },
            Ok(None) => DeclaredPlugins::Absent,
            Err(error) => DeclaredPlugins::Malformed {
                reason: error.to_string(),
            },
        }
    }
}

/// The plugins a project declares, and whether this machine holds each.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeclaredPlugins {
    /// The project has no `agents.yaml`.
    Absent,
    Malformed {
        reason: String,
    },
    Present {
        plugins: Vec<DeclaredPluginHealth>,
    },
}

impl DeclaredPlugins {
    /// How many declared plugins this machine lacks.
    pub fn missing(&self) -> usize {
        match self {
            Self::Present { plugins } => {
                plugins.iter().filter(|plugin| plugin.is_missing()).count()
            }
            Self::Absent | Self::Malformed { .. } => 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DeclaredPluginHealth {
    pub plugin: String,
    /// The installed package it answers to, `<plugin>@<marketplace>`.
    pub package: String,
    pub installed: bool,
    /// What an install says of it instead of installing it, when its
    /// marketplace has it as an extension.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_a_plugin: Option<String>,
}

impl DeclaredPluginHealth {
    /// Whether an install would put it here.
    pub fn is_missing(&self) -> bool {
        !self.installed && self.not_a_plugin.is_none()
    }
}

/// A declared plugin this machine holds from another source, or keeps at
/// another `ref:`, than the project declares.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldDifferently {
    pub plugin: String,
    pub marketplace: String,
    #[serde(flatten)]
    pub difference: Difference,
}

impl HeldDifferently {
    /// What is held here and what is declared, in one sentence.
    pub fn summary(&self) -> String {
        match &self.difference {
            Difference::Ref { held, declared } => format!(
                "kept at {}, and declared at {}",
                named_ref(held.as_deref()),
                named_ref(declared.as_deref())
            ),
            Difference::Source { held, declared } => {
                format!("installed from {held}, and declared from {declared}")
            }
        }
    }

    /// What a person does about it.
    pub fn action(&self) -> &'static str {
        match self.difference {
            Difference::Ref { .. } => "`uze update` moves it, for every project here",
            Difference::Source { .. } => {
                "this machine reads a marketplace from one source; declare the same one, or remove \
                 its plugins with `uze remove -m`"
            }
        }
    }
}

fn named_ref(reference: Option<&str>) -> String {
    match reference {
        None => "the default branch".to_owned(),
        Some(commit) if uze_core::acquisition::mirror::is_full_commit_id(commit) => {
            super::lifecycle::update::short_commit(commit).to_owned()
        }
        Some(name) => format!("`{name}`"),
    }
}

/// What is held here against what is declared. A ref of `None` is the
/// repository's default branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "differs_in", rename_all = "snake_case")]
pub enum Difference {
    Ref {
        held: Option<String>,
        declared: Option<String>,
    },
    Source {
        held: String,
        declared: String,
    },
}

/// What a report says of a file in [`ProjectEnvironmentPlan::unread_files`]:
/// the lock an earlier release kept, and what does its job now.
pub const UNREAD_FILE: &str =
    "no longer read; you can delete it: a full commit as `ref:` is the pin now";

#[derive(Clone, Debug, Serialize)]
pub struct ProjectEnvironmentPlan {
    /// Declared in `agents.yaml`, and absent from this machine's Store.
    pub missing: Vec<String>,
    /// Declared one way and held here another. Not something an install
    /// changes.
    pub held_differently: Vec<HeldDifferently>,
    /// `AGENTS.md` still carries a region an earlier release wrote.
    pub stale_projection: Option<StaleProjection>,
    /// Files of the main working tree an earlier release generated and
    /// nothing reads any more.
    pub unread_files: Vec<String>,
    /// Marketplaces this project declares that resolve nowhere but the
    /// machine that declared them. Not a fault here — they work where they
    /// are — but a project depending on one cannot be reproduced
    /// elsewhere, and silence about that is what lets somebody find out by
    /// handing a teammate a repository that does not work.
    pub unreproducible_marketplaces: Vec<String>,
}

/// A region an earlier release wrote into `AGENTS.md`, still there: agents
/// reading the file read instructions no release maintains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StaleProjection {
    /// Which region: its identity's prefix.
    pub region: String,
    /// The identity the region in `AGENTS.md` still carries.
    pub projected_identity: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RemoveProjectPluginReport {
    /// The project has no `agents.yaml`.
    NothingDeclared,
    NotDeclared {
        plugin: String,
    },
    Removed {
        plugin: String,
        /// What happened to the plugin's copies in the checkout.
        #[serde(skip_serializing_if = "Option::is_none")]
        rules: Option<RuleCopies>,
        /// The plugin's `<plugin>@<marketplace>`, when its rules go on
        /// applying here because a person added it to this machine.
        #[serde(skip_serializing_if = "Option::is_none")]
        still_applies: Option<String>,
    },
}

/// A package as an update compares it: by its content, named by where it
/// came from.
struct InstalledRevision {
    content: Option<String>,
    provenance: String,
}

impl InstalledRevision {
    /// The name a moved package's new revision reads under: where it came
    /// from when that moved too, else its content digest, since a source
    /// path that stayed put says nothing about what changed.
    fn named_against(self, before: &Self) -> String {
        if self.provenance != before.provenance {
            return self.provenance;
        }
        self.content
            .map(|digest| digest.trim_start_matches("sha256:").to_owned())
            .unwrap_or(self.provenance)
    }
}

/// What `uze update` did to each plugin it considered.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UpdateOutcome {
    /// The declared ref named something else than what was installed, and
    /// this machine now holds what it names.
    Moved {
        plugin: String,
        revision: String,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        deliveries: Vec<HarnessDeliveryReport>,
    },
    /// The declared ref resolves to what is already installed.
    AlreadyCurrent {
        plugin: String,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        deliveries: Vec<HarnessDeliveryReport>,
    },
    /// The package's marketplace is linked to a working copy on this machine,
    /// and the Store took in what its working tree holds now.
    FollowedLink {
        plugin: String,
        /// The working tree the marketplace is linked to. Serialized under its
        /// earlier name, which `--format json` readers already know.
        #[serde(rename = "checkout")]
        linked_source: PathBuf,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        deliveries: Vec<HarnessDeliveryReport>,
    },
    /// Considered and deliberately not moved, with the reason: a revision
    /// introducing execution waits for an explicit decision.
    Held { plugin: String, reason: String },
    /// The safety check refused to detach what is installed, so it was left
    /// exactly as it was. Unlike `Held`, this fails the command: a script
    /// running `update -m x && …` must not be told the update happened.
    Blocked { plugin: String, reason: String },
    /// Its marketplace lists it no more, so there is nothing to bring it to;
    /// what is installed stays. It fails the command once the rest is done.
    NotInCatalogue { plugin: String, marketplace: String },
}

/// Which plugins an update considered: the ones a project or a dots declares,
/// or every package this machine holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateScope {
    Project,
    Dots,
    Machine,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateReport {
    pub scope: UpdateScope,
    pub outcomes: Vec<UpdateOutcome>,
    /// What happened to each updated plugin's copies in the checkout; only
    /// plugins with something to say.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleCopies>,
}

/// What an update says of a plugin whose pre-link commit it put back.
fn restored_outcome(plugin: String, restoration: Result<PinRestoration>) -> Result<UpdateOutcome> {
    Ok(match restoration {
        Ok(PinRestoration::Restored {
            report: UpdatePluginReport::Updated { deliveries, .. },
            commit,
        }) => UpdateOutcome::Moved {
            plugin,
            revision: commit,
            deliveries,
        },
        Ok(PinRestoration::Restored { .. }) => UpdateOutcome::Blocked {
            plugin,
            reason: "managed state has drifted; nothing was changed".to_owned(),
        },
        Ok(PinRestoration::NeedsNetwork(error)) => UpdateOutcome::Held {
            plugin,
            reason: error.to_string(),
        },
        Err(UzeError::TrustRequired { detail, .. }) => UpdateOutcome::Held {
            plugin,
            reason: format!(
                "the commit pinned before the link asks to execute something new ({detail}); \
                 confirm it explicitly"
            ),
        },
        Err(error) => return Err(error),
    })
}

impl UpdateOutcome {
    /// The plugin this outcome is about.
    pub fn plugin(&self) -> &str {
        match self {
            Self::Moved { plugin, .. }
            | Self::AlreadyCurrent { plugin, .. }
            | Self::FollowedLink { plugin, .. }
            | Self::Held { plugin, .. }
            | Self::Blocked { plugin, .. }
            | Self::NotInCatalogue { plugin, .. } => plugin,
        }
    }
}

impl UpdateReport {
    pub fn moved(&self) -> bool {
        self.outcomes
            .iter()
            .any(|outcome| matches!(outcome, UpdateOutcome::Moved { .. }))
    }

    /// Every harness an updated package stayed installed without reaching,
    /// with the package it is about.
    pub fn undelivered(&self) -> impl Iterator<Item = (&str, &HarnessDeliveryReport)> {
        self.outcomes.iter().flat_map(|outcome| {
            let (plugin, deliveries) = match outcome {
                UpdateOutcome::Moved {
                    plugin, deliveries, ..
                }
                | UpdateOutcome::FollowedLink {
                    plugin, deliveries, ..
                }
                | UpdateOutcome::AlreadyCurrent { plugin, deliveries } => {
                    (plugin.as_str(), deliveries.as_slice())
                }
                _ => ("", &[][..]),
            };
            deliveries
                .iter()
                .filter(|delivery| delivery.error().is_some())
                .map(move |delivery| (plugin, delivery))
        })
    }

    /// The first plugin its marketplace lists no more, as the refusal one
    /// asked for by name gets.
    pub fn not_in_catalogue(&self) -> Option<UzeError> {
        self.outcomes.iter().find_map(|outcome| match outcome {
            UpdateOutcome::NotInCatalogue {
                plugin,
                marketplace,
            } => Some(UzeError::NotInCatalogue {
                name: plugin.clone(),
                marketplace: marketplace.clone(),
            }),
            _ => None,
        })
    }

    /// The packages the safety check refused to touch.
    pub fn blocked(&self) -> impl Iterator<Item = &str> {
        self.outcomes.iter().filter_map(|outcome| match outcome {
            UpdateOutcome::Blocked { plugin, .. } => Some(plugin.as_str()),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstallReport {
    /// The machine already holds everything declared, and nothing is left
    /// to say.
    NoChanges,
    /// There is no project here, so nothing was declared to bring about.
    NoProject,
    Installed(Box<InstalledProject>),
}

/// What an install did, and what it found and left for the person.
#[derive(Clone, Debug, Default, Serialize)]
pub struct InstalledProject {
    /// Declared plugins the machine lacked.
    pub plugins: Vec<String>,
    /// Plugins it held that had to follow: a built-in one left by
    /// another uze build, or one whose marketplace was unlinked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub updated: Vec<String>,
    /// The revision each of `plugins` and `updated` is at now: a commit,
    /// or this uze's version for a built-in one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub revisions: BTreeMap<String, String>,
    /// How many declared plugins were here already, and were left at
    /// their revision.
    #[serde(default)]
    pub already_installed: usize,
    /// Plugins whose marketplace this machine cannot reach. Named
    /// rather than silently absent: a half-installed environment that
    /// says nothing looks complete.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<SkippedPlugin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_differently: Vec<HeldDifferently>,
    /// See [`ProjectEnvironmentPlan::unread_files`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread_files: Vec<String>,
    #[serde(default)]
    pub reconciled: bool,
    /// Harnesses a plugin installed here could not be delivered to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undelivered: Vec<(String, HarnessDeliveryReport)>,
    /// What happened to each declared plugin's copies in the checkout;
    /// only plugins with something to say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleCopies>,
}

impl InstalledProject {
    /// Whether there is nothing to say. A skip is not "nothing to do": it is
    /// something this machine could not do, and it has to be said even when
    /// everything else already agreed. So is what it holds differently, and
    /// a file a person can delete.
    fn is_quiet(&self) -> bool {
        self.plugins.is_empty()
            && self.updated.is_empty()
            && self.skipped.is_empty()
            && self.rules.is_empty()
            && !self.reconciled
            && self.held_differently.is_empty()
            && self.unread_files.is_empty()
    }

    /// How many declared plugins an install could still bring about.
    pub fn lacking(&self) -> usize {
        self.skipped
            .iter()
            .filter(|skipped| skipped.kind != SkipKind::NotAPlugin)
            .count()
    }

    /// The first declared plugin its marketplace lists no more, as the
    /// refusal one asked for by name gets.
    pub fn not_in_catalogue(&self) -> Option<UzeError> {
        self.skipped
            .iter()
            .find(|skipped| skipped.kind == SkipKind::NotInCatalogue)
            .map(|skipped| UzeError::NotInCatalogue {
                name: skipped.plugin.clone(),
                marketplace: skipped.marketplace.clone(),
            })
    }
}

impl InstallReport {
    /// [`InstalledProject::not_in_catalogue`] of what was done.
    pub fn not_in_catalogue(&self) -> Option<UzeError> {
        match self {
            Self::Installed(done) => done.not_in_catalogue(),
            _ => None,
        }
    }

    /// Each harness a plugin this install placed could not reach.
    pub fn undelivered(&self) -> impl Iterator<Item = (&str, &HarnessDeliveryReport)> {
        let entries = match self {
            Self::Installed(installed) => installed.undelivered.as_slice(),
            _ => &[],
        };
        entries
            .iter()
            .map(|(plugin, delivery)| (plugin.as_str(), delivery))
    }
}

/// One plugin `install` could not reach, and why.
#[derive(Clone, Debug, Serialize)]
pub struct SkippedPlugin {
    pub plugin: String,
    pub marketplace: String,
    pub reason: String,
    pub kind: SkipKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipKind {
    /// This machine could not have it.
    Unreachable,
    /// Its marketplace lists no such plugin, which fails the install once
    /// the rest is here.
    NotInCatalogue,
    /// An extension, or a package that only carried some: no install brings
    /// it about, so nothing is missing.
    NotAPlugin,
}

impl SkippedPlugin {
    pub(super) fn new(plugin: &str, marketplace: &str, reason: String) -> Self {
        Self {
            plugin: plugin.to_owned(),
            marketplace: marketplace.to_owned(),
            reason,
            kind: SkipKind::Unreachable,
        }
    }

    fn not_in_catalogue(plugin: &str, marketplace: &str) -> Self {
        Self {
            kind: SkipKind::NotInCatalogue,
            ..Self::new(
                plugin,
                marketplace,
                format!("not in {marketplace}'s catalogue"),
            )
        }
    }

    /// `plugin`, when it is an official package that left the catalogue for
    /// the extensions it carried.
    fn once_carrying_extensions(plugin: &str, marketplace: &str) -> Option<Self> {
        super::earlier::extensions_once_in(plugin, marketplace)
            .map(|carried| Self::extensions(plugin, marketplace, carried))
    }

    /// One declared under `plugins:` that is an extension, or that only
    /// carried the extensions `recommended` now names.
    fn extensions(plugin: &str, marketplace: &str, recommended: &[&str]) -> Self {
        let list = recommended
            .iter()
            .map(|id| format!("{id}@{marketplace}"))
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            kind: SkipKind::NotAPlugin,
            ..Self::new(
                plugin,
                marketplace,
                format!(
                    "not a plugin; the workspace installs extensions. Take it from `plugins:` and \
                     list `recommends: [{list}]` under `workspace:` in a project's agents.yaml to \
                     offer it"
                ),
            )
        }
    }
}

#[cfg(test)]
mod tests;
