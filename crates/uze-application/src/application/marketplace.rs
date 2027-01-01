//! Marketplaces: registering one, reading what it offers, and installing
//! from it.

use std::path::PathBuf;
use uze_core::path::Canonical as _;

use uze_core::{
    PackageSource, Result, UzeError,
    acquisition::{
        self, MaterializedPackage, Provenance, ResolvedSource,
        marketplace::{self, Kind},
    },
    manifest::BUILT_IN_MARKETPLACE,
    naming::NameCollisionAuthority,
    store::StoredPackage,
    trust::TrustAuthority,
};

use crate::bootstrap;
use uze_platform::redact::redact;

use super::marketplace_catalogue::{Listings, read_in_place};
use super::services::Marketplace;
use super::*;

/// A marketplace resolved far enough to read from: the repository behind
/// it, the directory of it the catalogue sits in, and the ref the
/// declaration asked for.
#[derive(Clone)]
pub(crate) struct MarketplaceRequest {
    pub(crate) repository: marketplace::MarketplaceRepository,
    pub(crate) reference: Option<String>,
    /// [`Self::reference`] when a project declared it, which the package
    /// then carries as the ref this machine keeps it at. One the machine
    /// registered is not carried: registering another moves the package.
    pub(crate) declared_ref: Option<DeclaredRef>,
}

impl MarketplaceRequest {
    /// How a manifest declares this source: the repository another machine
    /// resolves it by, at the ref it was read at.
    pub(crate) fn declaration(&self) -> uze_core::manifest::DeclaredMarketplace {
        uze_core::manifest::DeclaredMarketplace {
            git: Some(self.repository.identity.clone()),
            r#ref: self.reference.clone(),
            subdirectory: self.repository.subpath.as_path(),
            ..uze_core::manifest::DeclaredMarketplace::default()
        }
    }
}

/// What one marketplace offers, as its catalogue stands on this disk.
pub(crate) struct Offered {
    pub(crate) marketplace: String,
    pub(crate) manifest: marketplace::MarketplaceManifest,
    pub(crate) listings: Listings,
}

/// Names the marketplace and the URL on an access refusal.
///
/// Git says "could not read from remote repository"; only this layer knows
/// *which* repository that was and what the operator calls it. Every other
/// error is passed through untouched — wrapping them all would bury the
/// one that is actually about access.
pub(crate) fn naming_the_marketplace<T>(
    result: Result<T>,
    marketplace: &str,
    url: &str,
) -> Result<T> {
    match result {
        Err(UzeError::RepositoryAccessRefused { detail }) => {
            Err(UzeError::RepositoryAccessRefused {
                detail: format!("marketplace `{marketplace}` at {url}\n{detail}"),
            })
        }
        Err(UzeError::RepositoryOffline { detail }) => Err(UzeError::RepositoryOffline {
            detail: format!("marketplace `{marketplace}` at {url}\n{detail}"),
        }),
        other => other,
    }
}

/// Where a plugin's bytes are fetched from and written to.
///
/// A mirror is per marketplace, so installing needs the name the machine
/// registered it under — the same key its catalogue is filled under, which
/// is what lets one connection serve both.
pub(crate) struct MirrorAt<'a> {
    pub(crate) home: &'a uze_core::UzeHome,
    pub(crate) marketplace: &'a str,
    /// How old an answer about a branch may be: [`RECENT`] for adding and
    /// installing, which ask the remote the same question a `market add`
    /// seconds earlier already did, and `None` for updating, whose whole
    /// point is where the ref points now.
    pub(crate) recent: Option<std::time::Duration>,
    /// What this command already fetched, which is fresh whatever `recent`.
    pub(crate) fetched: &'a std::sync::Mutex<Vec<PathBuf>>,
    /// The catalogue read from the same mirror, told when a fetch moved it.
    pub(crate) catalogues: &'a super::marketplace_catalogue::MarketplaceCatalogues,
}

/// Whether reading a pinned commit from a marketplace's cached clone may
/// fetch it when the clone lacks it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fetch {
    /// A command a person ran: one fetch may reach the commit.
    Allowed,
    /// Maintenance, which never contacts the network (ADR-037): only what
    /// the clone already holds.
    Never,
}

/// Why a plugin's bytes at a pinned commit did not come from its
/// marketplace's cached clone.
#[derive(Debug)]
pub(crate) enum CachedMiss {
    /// The clone lacks the commit, and no fetch reached it: the fetch
    /// failed (its error), or none was allowed.
    Unreached(Option<UzeError>),
    /// The marketplace was reached, or the clone already held the commit,
    /// and the commit, its manifest or the plugin in it is not there.
    Absent(UzeError),
}

/// Brings every marketplace an operation is about to read up to date at
/// once, so a project drawing from four marketplaces waits for the slowest
/// of them rather than for all four in a row.
///
/// Best effort: one that fails is left for the operation to reach on its
/// own, which is where its failure is reported. One this machine reads from
/// a linked checkout has no mirror to fetch.
pub(crate) fn prefetch_mirrors(
    home: &uze_core::UzeHome,
    fetched: &std::sync::Mutex<Vec<PathBuf>>,
    catalogues: &super::marketplace_catalogue::MarketplaceCatalogues,
    wanted: &[(String, MarketplaceRequest)],
    recent: Option<std::time::Duration>,
) {
    let mut seen: Vec<&str> = Vec::new();
    let wanted: Vec<&(String, MarketplaceRequest)> = wanted
        .iter()
        .filter(|(name, _)| {
            let first = !seen.contains(&name.as_str());
            seen.push(name);
            first
        })
        .filter(|(name, _)| {
            !uze_core::state::marketplace_get(home, name)
                .ok()
                .flatten()
                .is_some_and(|record| record.link.is_some())
        })
        .collect();
    if wanted.len() < 2 {
        return;
    }
    let parent = tracing::Span::current();
    std::thread::scope(|scope| {
        for (name, request) in wanted {
            let parent = parent.clone();
            scope.spawn(move || {
                let directory = super::marketplace_catalogue::mirror_dir(home, name);
                let Ok(held) = catalogues.hold(name) else {
                    return;
                };
                let reached = parent.in_scope(|| {
                    acquisition::mirror::ensure_for(
                        &request.repository.fetch,
                        &request.repository.identity,
                        &directory,
                        request.reference.as_deref(),
                        recent,
                    )
                });
                if reached.is_ok() {
                    catalogues.absorb_fetch(home, name, &held);
                    if let Ok(mut fetched) = fetched.lock() {
                        fetched.push(directory);
                    }
                }
            });
        }
    });
}

/// How long a mirror's answer about a branch stands for adding a plugin: as
/// long as the catalogue it was chosen from stands. What a listing showed is
/// what adding installs, rather than something newer nobody has seen;
/// `uze update` is what asks the remote where the ref is now.
pub(crate) const RECENT: std::time::Duration = super::marketplace_catalogue::MAX_AGE;

impl MarketplaceRequest {
    /// What a machine-registered or declared source resolves to. A source
    /// that is not a repository is refused here.
    pub(crate) fn of(source: &PackageSource) -> Result<Self> {
        let repository = marketplace::repository_of(source)?;
        let reference = match source {
            PackageSource::Git { reference, .. } => reference.clone(),
            _ => None,
        };
        Ok(Self {
            repository,
            reference,
            declared_ref: None,
        })
    }

    /// [`Self::of`] a source a project declares, whose `ref:`, or the lack
    /// of one, is what its plugins follow.
    pub(crate) fn declared(source: &PackageSource) -> Result<Self> {
        let request = Self::of(source)?;
        let declared_ref = DeclaredRef::new(request.reference.as_deref());
        Ok(request.at(declared_ref))
    }

    /// This request at what a project declares instead.
    pub(crate) fn at(self, declared_ref: DeclaredRef) -> Self {
        Self {
            reference: declared_ref.named().map(str::to_owned),
            declared_ref: Some(declared_ref),
            ..self
        }
    }

    /// What updates `installed`: its marketplace as this machine registered
    /// it, at what the package was declared to follow when something
    /// declared it.
    pub(crate) fn following(
        record: &uze_core::state::MarketplaceRecord,
        installed: &StoredPackage,
    ) -> Result<Self> {
        let request = Self::of(&record.source)?;
        Ok(match installed.provenance.declared_ref.clone() {
            Some(declared_ref) => request.at(declared_ref),
            None => request,
        })
    }

    /// What `installed` holds already, when it came from this request's
    /// repository: adding a plugin again never moves it, whatever ref is
    /// asked for now.
    pub(crate) fn already_held(
        &self,
        installed: Option<StoredPackage>,
    ) -> Option<MaterializedPackage> {
        let installed = installed?;
        let ResolvedSource::Git { url, .. } = &installed.provenance.resolved else {
            return None;
        };
        acquisition::forge::same_repository(url, &self.repository.identity)
            .then(|| MaterializedPackage::borrowed(installed.root, installed.provenance))
    }

    /// One entry's bytes, taken from a *clone* of the marketplace at a
    /// commit — for a local marketplace exactly as for a remote one.
    ///
    /// Reading a local checkout in place was the alternative, and it is
    /// what made a local marketplace unpinnable: the bytes on disk are
    /// whatever their author last saved, so nothing could say they are the
    /// bytes that were installed, and nothing could say whether something
    /// newer exists. A commit answers both.
    ///
    /// Read from the marketplace's mirror rather than by cloning the
    /// repository again. The clone this replaces was paid per plugin — a
    /// `market add` plus one install was two of them, and each further
    /// plugin another — and then discarded everything but one directory.
    /// The mirror is filled once and fetched after that, and only the
    /// plugin's own subdirectory is ever written out.
    ///
    /// The provenance records the repository's `identity` — the URL
    /// another machine resolves it by — which is not always where these
    /// bytes were fetched from. The returned package is the checkout
    /// narrowed to the plugin's directory, so cleanup still owns the whole
    /// checkout (`MaterializedPackage::retarget`) and the bytes live until
    /// the Store has ingested them.
    /// A plugin read from a checkout this machine develops.
    ///
    /// Its provenance resolves to a *path*, not a commit — because that is
    /// what it is. Nothing downstream can then mistake it for something
    /// reproducible.
    pub(crate) fn materialize_from_link(
        &self,
        kind: Kind,
        name: &str,
        checkout: &Path,
    ) -> Result<MaterializedPackage> {
        let within = self
            .repository
            .subpath
            .linked_entry_path(checkout, kind, name)?;

        let scratch = acquisition::scratch_directory()?;
        let within_marketplace = (within != ".").then(|| PathBuf::from(&within));
        let provenance = Provenance {
            requested: PackageSource::Local {
                path: checkout.to_path_buf(),
            },
            resolved: ResolvedSource::Local {
                path: checkout.to_path_buf(),
            },
            declared_ref: self.declared_ref.clone(),
        };
        let mut package = MaterializedPackage::owned(scratch.clone(), provenance.clone());
        acquisition::mirror::materialize_linked(checkout, Some(&within), &scratch)?;
        let plugin_root = match &within_marketplace {
            Some(within) => scratch.join(within),
            None => scratch,
        };
        package.retarget(plugin_root, provenance);
        Ok(package)
    }

    pub(crate) fn materialize(
        &self,
        kind: Kind,
        name: &str,
        at: MirrorAt<'_>,
    ) -> Result<MaterializedPackage> {
        // A marketplace the operator develops is read from their checkout,
        // working tree and all. The Store still holds the delivered bytes —
        // every harness reads it, and containment is enforced on ingest —
        // so what the link changes is when the Store is refilled, not who
        // is authoritative.
        if let Ok(Some(record)) = uze_core::state::marketplace_get(at.home, at.marketplace)
            && let Some(checkout) = record.link
        {
            return self.materialize_from_link(kind, name, &checkout);
        }

        let repository = super::marketplace_catalogue::mirror_dir(at.home, at.marketplace);
        let fetched_already = at
            .fetched
            .lock()
            .is_ok_and(|fetched| fetched.contains(&repository));
        let recent = if fetched_already {
            Some(std::time::Duration::MAX)
        } else {
            at.recent
        };
        let held = at.catalogues.hold(at.marketplace)?;
        naming_the_marketplace(
            acquisition::mirror::ensure_for(
                &self.repository.fetch,
                &self.repository.identity,
                &repository,
                self.reference.as_deref(),
                recent,
            ),
            at.marketplace,
            &self.repository.identity,
        )?;
        at.catalogues.absorb_fetch(at.home, at.marketplace, &held);
        if let Ok(mut fetched) = at.fetched.lock()
            && !fetched.contains(&repository)
        {
            fetched.push(repository.clone());
        }
        let commit = acquisition::mirror::resolve(&repository, self.reference.as_deref())?;
        if let Some(reference) = &self.declared_ref {
            at.catalogues
                .follow(at.marketplace, reference, &commit, &held);
        }
        self.materialize_at(kind, name, &repository, &commit)
    }

    /// One plugin's bytes at `commit`, from the marketplace's cached clone
    /// and nothing else: the commit a linked plugin was pinned to before the
    /// link, put back once it is unlinked. When the clone lacks the commit,
    /// one fetch is tried if `fetch` allows it; what is missing then is
    /// told apart from what could not be reached ([`CachedMiss`]).
    pub(crate) fn materialize_cached(
        &self,
        plugin: &str,
        at: MirrorAt<'_>,
        commit: &str,
        fetch: Fetch,
    ) -> std::result::Result<MaterializedPackage, CachedMiss> {
        let repository = super::marketplace_catalogue::mirror_dir(at.home, at.marketplace);
        if acquisition::mirror::resolve(&repository, Some(commit)).is_err() {
            if fetch == Fetch::Never {
                return Err(CachedMiss::Unreached(None));
            }
            // A clone pruned or never filled: one fetch may still reach the
            // commit, and offline it fails here rather than later.
            let held = at
                .catalogues
                .hold(at.marketplace)
                .map_err(|error| CachedMiss::Unreached(Some(error)))?;
            acquisition::mirror::ensure_for(
                &self.repository.fetch,
                &self.repository.identity,
                &repository,
                self.reference.as_deref(),
                None,
            )
            .map_err(|error| CachedMiss::Unreached(Some(error)))?;
            at.catalogues.absorb_fetch(at.home, at.marketplace, &held);
        }
        let commit =
            acquisition::mirror::resolve(&repository, Some(commit)).map_err(CachedMiss::Absent)?;
        self.materialize_at(Kind::Plugin, plugin, &repository, &commit)
            .map_err(CachedMiss::Absent)
    }

    fn materialize_at(
        &self,
        kind: Kind,
        name: &str,
        repository: &Path,
        commit: &str,
    ) -> Result<MaterializedPackage> {
        let repository = repository.to_path_buf();
        let commit = commit.to_owned();
        let subpath = &self.repository.subpath;
        let manifest_bytes =
            acquisition::mirror::read_file(&repository, &commit, &subpath.manifest_path())?;
        let manifest = marketplace::parse_manifest(&manifest_bytes)?;
        let within = subpath.entry_path(&manifest, kind, name)?;

        // Scratch the package owns: the bytes live until the Store has
        // ingested them and go with it afterwards. Only the plugin's own
        // directory is written out, never the repository.
        let scratch = acquisition::scratch_directory()?;
        let within_marketplace = (within != ".").then(|| PathBuf::from(&within));
        let identity = self.repository.identity.clone();
        let provenance = Provenance {
            requested: PackageSource::Git {
                url: identity.clone(),
                reference: self.reference.clone(),
                subdirectory: within_marketplace.clone(),
            },
            resolved: ResolvedSource::Git {
                url: identity,
                commit: commit.clone(),
                subdirectory: within_marketplace.clone(),
            },
            declared_ref: self.declared_ref.clone(),
        };
        // Owned before anything is written into it, so a failure below
        // still takes the directory with it.
        let mut package = MaterializedPackage::owned(scratch.clone(), provenance.clone());
        acquisition::mirror::materialize_subdirectory(
            &repository,
            &commit,
            Some(&within),
            &scratch,
        )?;
        let plugin_root = match &within_marketplace {
            Some(within) => scratch.join(within),
            None => scratch,
        };
        package.retarget(plugin_root, provenance);
        Ok(package)
    }
}

impl Marketplace<'_> {
    /// `Ok(true)` when the marketplace was newly registered, `Ok(false)`
    /// when it was already registered from the exact same source
    /// (idempotent no-op — see `state::marketplace_add`). A different
    /// source under the same name is a `MarketplaceConflict` error.
    ///
    /// Registering a Git source again is also how its cached catalogue is
    /// refreshed on demand: the clone made here to learn the marketplace's
    /// name is what the catalogue cache keeps, so the listing that follows
    /// does not pay it a second time.
    #[tracing::instrument(name = "marketplace.add", skip_all, fields(source_str = %redact(source_str)), err)]
    pub fn add(&self, source_str: &str) -> Result<bool> {
        self.register(source_str)
            .map(|registration| registration.added)
    }

    /// [`Self::add`], answering with what the input resolved to.
    ///
    /// A short locator names one host — its prefix, or the machine's
    /// default — and is never tried on another: a forge answers "not
    /// found" for a private repository the caller cannot see, so a
    /// fallback would resolve the operator's own private name to whoever
    /// owns it elsewhere. The failure suggests the other hosts instead.
    #[tracing::instrument(name = "marketplace.register", skip_all, fields(source_str = %redact(source_str)), err)]
    pub fn register(&self, source_str: &str) -> Result<MarketplaceRegistration> {
        let hosts = uze_core::hosts::load(&self.0.home)?;
        let (source, short) = self.parse_source(source_str, &hosts)?;
        let registered = self.register_source(&source);
        let added = match registered {
            Err(error) if short => return Err(suggesting_other_hosts(error, &source, &hosts)),
            other => other?,
        };
        // A local directory that is not a repository yet still registers —
        // its installs will say what it lacks — and names only itself.
        let repository = marketplace::repository_of(&source).ok();
        let identity = repository.as_ref().map_or_else(
            || source.display(),
            |repository| repository.identity.clone(),
        );
        let link = uze_core::state::marketplace_list(&self.0.home)?
            .into_values()
            .find(|record| record.source.same_source(&source))
            .and_then(|record| record.link);
        let (checkout, subpath) = match (&source, &repository) {
            (_, Some(repository)) => (
                link.clone().or_else(|| {
                    matches!(source, PackageSource::Local { .. })
                        .then(|| PathBuf::from(&repository.fetch))
                }),
                repository.subpath.as_path(),
            ),
            (PackageSource::Local { path }, None) => (Some(path.clone()), None),
            _ => (None, None),
        };
        // No `origin`: the identity is the checkout itself.
        let resolves_here_only = matches!(source, PackageSource::Local { .. })
            && repository
                .as_ref()
                .is_none_or(|repository| repository.identity == repository.fetch);
        Ok(MarketplaceRegistration {
            added,
            resolves_here_only,
            identity,
            checkout,
            subpath,
            linked: link.is_some(),
        })
    }

    /// What the operator typed, read by the one locator grammar: a path
    /// spelled as one, a URL, `alias:owner/repo`, or `owner/repo` on the
    /// default host. A remote is recorded in its canonical spelling.
    fn parse_source(
        &self,
        source_str: &str,
        hosts: &uze_core::hosts::Hosts,
    ) -> Result<(PackageSource, bool)> {
        let locator =
            acquisition::forge::parse_locator(source_str, hosts, &|path| Path::new(path).is_dir())
                .map_err(|refusal| UzeError::UnreadableLocator(refusal.to_string()))?;
        match locator {
            acquisition::forge::Locator::Path(typed) => {
                let path = typed
                    .canonical()
                    .map_err(|_| UzeError::MissingPath(typed.clone()))?;
                let manifest_path = path.join(uze_core::anchor::MARKETPLACE_MANIFEST_NAME);
                if !manifest_path.is_file() {
                    return Err(UzeError::MissingManifest(manifest_path));
                }
                Ok((PackageSource::Local { path }, false))
            }
            acquisition::forge::Locator::Remote {
                url,
                reference,
                subdirectory,
                short,
            } => Ok((
                PackageSource::Git {
                    url: acquisition::forge::canonical(&url),
                    reference,
                    subdirectory: marketplace::MarketplaceSubpath::of(subdirectory.as_deref())?
                        .as_path(),
                },
                short,
            )),
        }
    }

    fn register_source(&self, source: &PackageSource) -> Result<bool> {
        let source = source.clone();
        // A Git source is mirrored rather than cloned: the mirror is what
        // answers the name, and it is also what every later read and every
        // install of one of its plugins works from. A local source is read
        // where it is — its author is editing it.
        let registered = uze_core::state::marketplace_list(&self.0.home)?
            .into_iter()
            .find(|(_, record)| record.source.same_source(&source))
            .map(|(name, _)| name);
        let name = match (&source, registered) {
            // Already registered: a fetch into its mirror, reached the way it
            // was last reached, rather than a clone from nothing.
            (PackageSource::Git { .. }, Some(name)) => {
                self.0.marketplace_catalogues.refresh(&name, &source)?;
                name
            }
            (PackageSource::Git { .. }, None) => self.0.marketplace_catalogues.adopt(&source)?.0,
            _ => {
                let checkout = acquisition::acquire(&source)?;
                read_in_place(checkout.root())?.manifest.name
            }
        };
        if name == BUILT_IN_MARKETPLACE {
            return Err(UzeError::ReservedMarketplace(name));
        }
        uze_core::state::marketplace_add(&self.0.home, &name, source.clone())
    }

    /// [`Self::register`], for a caller that already holds a typed source.
    ///
    /// A local directory that is not a repository yet still registers —
    /// its installs will say what it lacks — and names only itself.
    #[tracing::instrument(name = "marketplace.register_source", skip_all, err)]
    pub fn register_typed_source(&self, source: &PackageSource) -> Result<bool> {
        self.register_source(source)
    }

    /// The host aliases this machine resolves, built-ins first.
    #[tracing::instrument(name = "marketplace.hosts", skip_all, err)]
    pub fn hosts(&self) -> Result<Vec<uze_core::hosts::HostEntry>> {
        Ok(uze_core::hosts::load(&self.0.home)?.entries())
    }

    /// Makes `alias` the host a bare `owner/repo` resolves against.
    #[tracing::instrument(name = "marketplace.host_default", skip_all, fields(alias = %alias), err)]
    pub fn set_default_host(&self, alias: &str) -> Result<()> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        uze_core::hosts::set_default(&self.0.home, alias)
    }

    /// Defines `alias` as the forge at `base`.
    #[tracing::instrument(name = "marketplace.host_define", skip_all, fields(alias = %alias), err)]
    pub fn define_host(&self, alias: &str, base: &str) -> Result<()> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        uze_core::hosts::define(&self.0.home, alias, base)
    }

    /// Removes an alias the operator defined; `Ok(true)` when it was the
    /// default, which is `github` again.
    #[tracing::instrument(name = "marketplace.host_remove", skip_all, fields(alias = %alias), err)]
    pub fn remove_host(&self, alias: &str) -> Result<bool> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        uze_core::hosts::remove(&self.0.home, alias)
    }

    /// Reads `name` from `checkout` on this machine from now on.
    ///
    /// Machine scope by construction: the record lives in the machine's own
    /// registry and no project file is touched. That separation is the
    /// point — inferring a link from a `path:` source is the conflation
    /// that put an operator's home directory into a versioned
    /// `agents.yaml`.
    ///
    /// A checkout that does not exist yet, or is an empty directory, is
    /// cloned from the marketplace's source first: on a new machine, linking
    /// is how the working copy comes to be. Returns whether it cloned.
    #[tracing::instrument(name = "marketplace.link", skip_all, fields(name = %name), err)]
    pub fn link(&self, name: &str, checkout: &Path) -> Result<bool> {
        let checkout = std::path::absolute(checkout).map_err(UzeError::read(checkout))?;
        let cloned = uze_core::acquisition::marketplace::checkout_is_vacant(&checkout);
        if cloned {
            let record = uze_core::state::marketplace_list(&self.0.home)?
                .remove(name)
                .ok_or_else(|| UzeError::UnknownMarketplace(name.to_owned()))?;
            // Outside the mutation lock: a clone is a network round trip,
            // and nothing it writes is UZE's until the link records it.
            uze_core::acquisition::marketplace::clone_checkout(&record.source, &checkout)?;
        }
        self.link_existing(
            name,
            &checkout
                .canonical()
                .map_err(|_| UzeError::MissingPath(checkout.clone()))?,
        )?;
        Ok(cloned)
    }

    fn link_existing(&self, name: &str, checkout: &Path) -> Result<()> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        // A linked ingest records the checkout as the provenance, so the
        // commit each installed plugin was pinned to is kept now, for the
        // resolution after `unlink` to put back.
        let pinned = self
            .0
            .installed_packages()
            .into_iter()
            .filter(|package| package.id.marketplace() == name)
            .filter_map(|package| match package.provenance.resolved {
                uze_core::ResolvedSource::Git { commit, .. } => {
                    Some((package.id.plugin_name().to_owned(), commit))
                }
                _ => None,
            })
            .collect();
        uze_core::state::marketplace_link(&self.0.home, name, checkout, pinned)?;
        // What the catalogue holds was read from the source, not from the
        // checkout now answering for it. The mirror stays: it is the source's
        // clone, which `unlink` puts the pinned commits back from.
        self.0.marketplace_catalogues.forget_listing(name);
        Ok(())
    }

    /// Stops reading `name` from a checkout. `Ok(false)` when it was not
    /// linked, which is an answer rather than a failure.
    #[tracing::instrument(name = "marketplace.unlink", skip_all, fields(name = %name), err)]
    pub fn unlink(&self, name: &str) -> Result<bool> {
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        let had = uze_core::state::marketplace_unlink(&self.0.home, name)?;
        self.0.marketplace_catalogues.forget_listing(name);
        Ok(had)
    }

    /// Reads `name` again from where it is registered, however recently it
    /// was read.
    #[tracing::instrument(name = "marketplace.fetch", skip_all, fields(name = %name), err)]
    pub fn fetch(&self, name: &str) -> Result<()> {
        let registered = uze_core::state::marketplace_get(&self.0.home, name)?
            .ok_or_else(|| UzeError::UnknownMarketplace(name.to_owned()))?;
        let catalogues = &self.0.marketplace_catalogues;
        match registered.source {
            PackageSource::Git { .. } => catalogues.refresh(name, &registered.source).map(drop),
            _ => {
                catalogues.forget_listing(name);
                catalogues.read(name, &registered.source).map(drop)
            }
        }
    }

    #[tracing::instrument(name = "marketplace.remove", skip_all, fields(name = %name), err)]
    pub fn remove(&self, name: &str) -> Result<MarketplaceRemovalReport> {
        if name == BUILT_IN_MARKETPLACE {
            return Err(UzeError::ReservedMarketplace(name.to_owned()));
        }
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        // Everything kept of its extensions, and not only the installed: its
        // name can be another repository's next. Read before anything goes, so
        // a record this build cannot read refuses the removal whole.
        let kept = self.0.extensions().kept_from(name)?;
        // Removal changes vendor-visible state; cached inspection verdicts
        // must not outlive it (ADR 018).
        self.0.inspection_cache.invalidate();
        // Taking a marketplace off the machine takes what it delivered with
        // it: every package the Store holds from this marketplace goes
        // through the same teardown a per-package removal runs —
        // inspect-before-detach, receipt-owned, drift safety. The lock is
        // held here, so the inner, lock-free teardown path is what runs;
        // `Plugins::remove` would refuse the re-entrant acquisition.
        let installed: Vec<String> = self
            .0
            .installed_packages()
            .into_iter()
            .filter(|package| package.id.marketplace() == name)
            .map(|package| package.id.as_str().to_owned())
            .collect();
        let mut removed = Vec::new();
        let mut blocked = Vec::new();
        for id in &installed {
            match self.0.plugins().detach_and_remove_unpublished(id, false) {
                Ok(RemovePluginReport::Removed { plugin, .. })
                | Ok(RemovePluginReport::AlreadyAbsent { plugin }) => removed.push(plugin),
                Ok(RemovePluginReport::Blocked { report, plan }) => {
                    blocked.push(BlockedPackageRemoval {
                        package: id.clone(),
                        reason: format!(
                            "{} was blocked ({plan:?}); its bytes were left in place",
                            report.package_id
                        ),
                    });
                }
                Err(error) => blocked.push(BlockedPackageRemoval {
                    package: id.clone(),
                    reason: error.to_string(),
                }),
            }
        }
        if !removed.is_empty() {
            self.0.republish_all_reporting();
        }
        let extensions = self.0.extensions();
        let installed = extensions.installed();
        for extension in kept {
            match extensions.remove_held(&extension) {
                Ok(()) if installed.iter().any(|here| here.identity == extension) => {
                    removed.push(extension.to_string());
                }
                Ok(()) => {}
                Err(error) => blocked.push(BlockedPackageRemoval {
                    package: extension.to_string(),
                    reason: error.to_string(),
                }),
            }
        }
        // The registry entry goes last: a marketplace that could not be
        // emptied stays registered, so the leftovers it still holds are
        // reachable — `market remove` again after the block is cleared.
        let record_removed = blocked.is_empty();
        if record_removed {
            uze_core::state::marketplace_remove(&self.0.home, name)?;
            self.0.marketplace_catalogues.invalidate(name);
        }
        Ok(MarketplaceRemovalReport {
            marketplace: name.to_owned(),
            removed,
            blocked,
            record_removed,
        })
    }

    #[tracing::instrument(name = "marketplace.list", skip_all, err)]
    pub fn list(&self) -> Result<Vec<MarketplaceSummary>> {
        let mut out = Vec::new();
        let official = bootstrap::entries(&[])?;
        out.push(MarketplaceSummary {
            name: BUILT_IN_MARKETPLACE.to_owned(),
            source: format!("embedded:{BUILT_IN_MARKETPLACE}"),
            homepage: official.homepage(),
            plugin_count: official.manifest.plugins.len(),
            extension_count: official.manifest.extensions.len(),
            linked_to: None,
            read_in_place: false,
        });
        for (name, record) in uze_core::state::marketplace_list(&self.0.home)? {
            let manifest = self
                .0
                .catalogue(&name, &record.source)
                .ok()
                .map(|catalogue| catalogue.manifest);
            let (plugin_count, extension_count) = manifest.as_ref().map_or((0, 0), |manifest| {
                (manifest.plugins.len(), manifest.extensions.len())
            });
            // What the marketplace says about itself first; its registered
            // source only when that is a URL a browser can open. A local
            // path is where the manifest was read from, not somewhere to
            // send a reader.
            let source = record.source.display();
            let homepage = manifest
                .and_then(|manifest| manifest.owner.and_then(|owner| owner.url))
                .or_else(|| source.starts_with("http").then(|| source.clone()));
            out.push(MarketplaceSummary {
                name: name.clone(),
                source,
                homepage,
                plugin_count,
                extension_count,
                linked_to: record.link,
                read_in_place: matches!(record.source, PackageSource::Local { .. }),
            });
        }
        Ok(out)
    }

    /// Refuses `name`, bare or `name@marketplace`, when a marketplace this
    /// machine knows lists it as an extension: what a verb that found no
    /// such plugin answers, by the catalogues as they were last read.
    pub(crate) fn refuse_an_extension(&self, name: &str) -> Result<()> {
        let (name, asked) = name
            .split_once('@')
            .map_or((name, None), |(name, marketplace)| {
                (name, Some(marketplace))
            });
        let offered = self.offered(&[], |marketplace| {
            asked.is_none_or(|asked| asked == marketplace)
        })?;
        match offered
            .iter()
            .map(|offered| &offered.manifest)
            .find(|manifest| manifest.kind_of(name) == Some(Kind::Extension))
        {
            Some(manifest) => Err(UzeError::IsAnExtension {
                name: name.to_owned(),
                marketplace: manifest.name.clone(),
            }),
            None => Ok(()),
        }
    }

    /// One marketplace's own detail (source, plugin count) — distinct from
    /// inspecting one plugin *within* a marketplace
    /// (`Marketplace::inspect_plugin`). Filters the same per-entry
    /// computation `Marketplace::list` already does down to one named entry;
    /// no new state or invariant.
    #[tracing::instrument(name = "marketplace.inspect", skip_all, fields(name = %name), err)]
    pub fn inspect(&self, name: &str) -> Result<MarketplaceSummary> {
        self.list()?
            .into_iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| UzeError::UnknownMarketplace(name.to_owned()))
    }

    /// Installs the `plugin@marketplace` a person named.
    #[tracing::instrument(name = "marketplace.install_plugin", skip_all, fields(spec = %redact(spec)), err)]
    pub fn install_plugin(
        &self,
        spec: &str,
        authority: &dyn TrustAuthority,
    ) -> Result<AddPluginReport> {
        self.install_plugin_resolving(spec, authority, &uze_core::naming::NoNameCollisionAuthority)
    }

    /// `Marketplace::install_plugin`, with an explicit answer for a bare-plugin-name
    /// collision with an already-active, differently-marketplaced package
    /// (ADR-036) — see `Marketplace::install_plugin_resolving`.
    #[tracing::instrument(name = "marketplace.install_plugin_resolving", skip_all, fields(spec = %redact(spec)), err)]
    pub fn install_plugin_resolving(
        &self,
        spec: &str,
        authority: &dyn TrustAuthority,
        name_authority: &dyn NameCollisionAuthority,
    ) -> Result<AddPluginReport> {
        self.0.begin_operation();
        let (plugin_name, marketplace_name) = uze_core::store::parse_plugin_marketplace_spec(spec)?;
        let (source, origin) = if marketplace_name == BUILT_IN_MARKETPLACE {
            (None, uze_core::trust::SourceOrigin::Operator)
        } else {
            let record = uze_core::state::marketplace_get(&self.0.home, &marketplace_name)?
                .ok_or_else(|| UzeError::UnknownMarketplace(marketplace_name.to_owned()))?;
            let origin = record.origin();
            (Some(record.source), origin)
        };
        let _mutation = uze_core::persistence::MutationLock::acquire(&self.0.home)?;
        let materialized = match source {
            None => bootstrap::materialize(Kind::Plugin, &plugin_name)?,
            Some(source) => {
                let request = MarketplaceRequest::of(&source)?;
                let installed = self
                    .0
                    .package_by_name(&format!("{plugin_name}@{marketplace_name}"))
                    .ok();
                match request.already_held(installed) {
                    Some(held) => held,
                    None => request.materialize(
                        Kind::Plugin,
                        &plugin_name,
                        MirrorAt {
                            home: &self.0.home,
                            marketplace: &marketplace_name,
                            recent: Some(RECENT),
                            fetched: &self.0.mirrors_fetched,
                            catalogues: &self.0.marketplace_catalogues,
                        },
                    )?,
                }
            }
        };
        self.0.plugins().install_materialized(
            materialized.asked_by_person(true),
            &marketplace_name,
            None,
            authority,
            name_authority,
            origin,
        )
    }

    /// Every plugin from every marketplace this Store knows about — the
    /// embedded `uze` snapshot plus every marketplace registered
    /// via `marketplace add` (`uze_core::state::marketplace_list`). A
    /// marketplace whose manifest can no longer be read (moved/deleted
    /// source) is skipped rather than failing the whole listing, mirroring
    /// `Marketplace::list`'s own `plugin_count: 0` fallback.
    #[tracing::instrument(name = "marketplace.plugins", skip_all, err)]
    pub fn plugins(&self) -> Result<Vec<MarketplacePluginSummary>> {
        self.plugins_offered_by(|_| true)
    }

    /// [`Self::plugins`], asking only the marketplaces `asked` accepts: one
    /// plugin's detail has no reason to read every other catalogue on the
    /// machine, nor to compare every installed package with its source.
    fn plugins_offered_by(
        &self,
        asked: impl Fn(&str) -> bool,
    ) -> Result<Vec<MarketplacePluginSummary>> {
        let installed_packages = self.0.installed_packages();
        // Keyed by the whole `plugin@marketplace` identity (ADR-036): by bare
        // name, a plugin of another marketplace would answer for this one.
        let installed: std::collections::BTreeMap<&str, &StoredPackage> = installed_packages
            .iter()
            .map(|package| (package.id.as_str(), package))
            .collect();
        let mut out = Vec::new();
        for Offered {
            marketplace,
            manifest,
            mut listings,
        } in self.offered(&[Kind::Plugin], asked)?
        {
            out.extend(manifest.plugins.into_iter().map(|entry| {
                let listing = listings.plugins.remove(&entry.name).unwrap_or_default();
                let package = installed.get(format!("{}@{marketplace}", entry.name).as_str());
                MarketplacePluginSummary {
                    is_default: marketplace == BUILT_IN_MARKETPLACE
                        && bootstrap::DEFAULT_PLUGIN_IDS.contains(&entry.name.as_str()),
                    marketplace: marketplace.clone(),
                    name: entry.name,
                    description: listing.description,
                    keywords: listing.keywords,
                    brings: listing.brings,
                    category: entry.category,
                    installed: package.is_some(),
                    freshness: package
                        .map(|package| self.0.freshness_of(package))
                        .unwrap_or_else(Freshness::not_checked),
                    installed_at_unix: package.and_then(|package| package.written_at_unix()),
                }
            }));
        }
        Ok(out)
    }

    /// What each marketplace `asked` accepts offers, the built-in one
    /// first, as its catalogue stands on this disk: what is drawn on every
    /// refresh never waits on a remote. One whose catalogue cannot be read
    /// is left out rather than failing the rest. Only the listings of
    /// `kinds` are promised.
    pub(crate) fn offered(
        &self,
        kinds: &[Kind],
        asked: impl Fn(&str) -> bool,
    ) -> Result<Vec<Offered>> {
        let mut out = Vec::new();
        if asked(BUILT_IN_MARKETPLACE) {
            let official = bootstrap::entries(kinds)?;
            out.push(Offered {
                marketplace: BUILT_IN_MARKETPLACE.to_owned(),
                manifest: official.manifest,
                listings: official.listings,
            });
        }
        for (marketplace, record) in uze_core::state::marketplace_list(&self.0.home)? {
            if asked(&marketplace)
                && let Ok(catalogue) = self.0.catalogue_as_it_stands(&marketplace, &record.source)
            {
                out.push(Offered {
                    marketplace,
                    manifest: catalogue.manifest,
                    listings: catalogue.listings,
                });
            }
        }
        Ok(out)
    }

    #[tracing::instrument(name = "marketplace.inspect_plugin", skip_all, fields(marketplace = %redact(marketplace), name = %name), err)]
    pub fn inspect_plugin(&self, marketplace: &str, name: &str) -> Result<MarketplacePluginDetail> {
        let summary = self
            .plugins_offered_by(|asked| asked == marketplace)?
            .into_iter()
            .find(|plugin| plugin.marketplace == marketplace && plugin.name == name)
            .ok_or_else(|| UzeError::NotInCatalogue {
                name: name.to_owned(),
                marketplace: marketplace.to_owned(),
            })?;
        let materialized = if marketplace == BUILT_IN_MARKETPLACE {
            bootstrap::materialize(Kind::Plugin, name)?
        } else {
            // Read from the catalogue's own checkout: what is on offer is a
            // question about the catalogue, and it is answered without a
            // clone, the way the listing above was. Installing is what
            // clones at a commit.
            let record = uze_core::state::marketplace_get(&self.0.home, marketplace)?
                .ok_or_else(|| UzeError::UnknownMarketplace(marketplace.to_owned()))?;
            let catalogue = self.0.catalogue_as_it_stands(marketplace, &record.source)?;
            let plugin_root = catalogue.entry_root(Kind::Plugin, name)?;
            uze_core::MaterializedPackage::borrowed(
                plugin_root.clone(),
                uze_core::Provenance {
                    requested: record.source,
                    resolved: uze_core::ResolvedSource::Local { path: plugin_root },
                    declared_ref: None,
                },
            )
        };
        let inspected = uze_core::acquisition::inspect_capabilities(&materialized)?;
        Ok(MarketplacePluginDetail {
            // The built-in marketplace has no repository to ask; every
            // other one is asked about this plugin's own directory.
            revision: if marketplace == BUILT_IN_MARKETPLACE {
                Some(Revision::Bundled {
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                })
            } else {
                self.0.offered_revision(marketplace, Kind::Plugin, name)
            },
            capabilities: inspected.resources.iter().map(plugin_capability).collect(),
            summary,
        })
    }
}

/// A short locator's failure, with the prefixed forms to try on the other
/// hosts this machine knows. Only suggested — never tried.
fn suggesting_other_hosts(
    error: UzeError,
    source: &PackageSource,
    hosts: &uze_core::hosts::Hosts,
) -> UzeError {
    let PackageSource::Git { url, .. } = source else {
        return error;
    };
    // The repository's path from its host's root — `my-org/plugins` even
    // when it was typed as `org:plugins` — is the one name another host
    // could hold it under, and only an alias for a host's root spells it.
    let Some(path) = url
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map(|(_, path)| path.trim_matches('/'))
        .filter(|path| !path.is_empty())
    else {
        return error;
    };
    // Host and port: two forges on one machine are two places to look.
    let authority = |url: &str| {
        url.split_once("://")
            .map(|(_, rest)| rest.split('/').next().unwrap_or_default().to_lowercase())
    };
    let asked = authority(url);
    let others: Vec<String> = hosts
        .entries()
        .into_iter()
        .filter(|entry| {
            let at_root = entry
                .base
                .split_once("://")
                .is_some_and(|(_, rest)| !rest.trim_end_matches('/').contains('/'));
            at_root && authority(&entry.base) != asked
        })
        .map(|entry| format!("{}:{path}", entry.alias))
        .collect();
    if others.is_empty() {
        return error;
    }
    let hint = format!("If it lives elsewhere: {}", others.join(", "));
    match error {
        UzeError::RepositoryAccessRefused { detail } => UzeError::RepositoryAccessRefused {
            detail: format!("{detail}\n{hint}"),
        },
        other => other,
    }
}

#[cfg(test)]
mod mirror_tests {
    use crate::UzeApplication;
    use crate::application::marketplace_catalogue::{mirror_dir, mirrored_head};
    use std::fs;
    use uze_core::UzeHome;

    /// A marketplace repository with two plugins, and the commit each of
    /// its two revisions landed on.
    pub(super) fn marketplace(label: &str) -> (uze_testkit::git::Repository, String) {
        let repository = uze_testkit::git::Repository::empty(label);
        let root = repository.root().to_path_buf();
        for plugin in ["flow", "review"] {
            fs::create_dir_all(root.join("plugins").join(plugin).join("skills/one")).unwrap();
            fs::write(
                root.join("plugins").join(plugin).join("plugin.json"),
                format!(r#"{{"name":"{plugin}","description":"d"}}"#),
            )
            .unwrap();
            fs::write(
                root.join("plugins")
                    .join(plugin)
                    .join("skills/one/SKILL.md"),
                format!("---\nname: one\ndescription: d\n---\n\n{plugin} first.\n"),
            )
            .unwrap();
        }
        fs::write(
            root.join("marketplace.json"),
            r#"{"name":"mkt","plugins":[
                {"name":"flow","source":"./plugins/flow"},
                {"name":"review","source":"./plugins/review"}
            ]}"#,
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "first"]);
        let first = repository.head();
        (repository, first)
    }

    #[test]
    fn a_plugins_bytes_are_materialized_in_exactly_one_place() {
        let home_root = uze_testkit::temp::scratch("mirror-one-place");
        let (repository, _first) = marketplace("mirror-one-place-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());

        application
            .marketplace()
            .add(&repository.root().to_string_lossy())
            .unwrap();
        let report = application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();

        let stored = report.plugin.store_path;
        assert!(
            stored.join("skills/one/SKILL.md").is_file(),
            "the Store has the plugin"
        );
        assert!(
            !stored.join(".git").exists(),
            "no repository metadata travels into the Store"
        );

        // The cache holds a repository, not a copy: nothing under it is a
        // second materialized copy of what the Store now has.
        let entry = home.marketplace_cache_dir().join("mkt");
        assert!(mirror_dir(&home, "mkt").join("HEAD").is_file());
        assert!(
            !entry.join("checkout").exists(),
            "the cache keeps no working tree"
        );
        assert!(
            !entry.join("plugins/flow").exists(),
            "installing writes the plugin into the Store, not into the cache"
        );

        fs::remove_dir_all(&home_root).unwrap();
    }

    #[test]
    /// A marketplace that moved makes the plugin installed from it read as
    /// behind — answered from the entry the mirror wrote, with no
    /// subprocess, because every listing pays this read.
    fn a_plugin_reads_as_behind_once_its_marketplace_has_moved() {
        let home_root = uze_testkit::temp::scratch("freshness-distance");
        let (repository, _first) = marketplace("freshness-distance-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());

        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();

        // The marketplace moves twice after the install.
        for subject in ["second", "third"] {
            fs::write(
                repository.root().join("plugins/flow/skills/one/SKILL.md"),
                format!("---\nname: one\ndescription: d\n---\n\nflow {subject}.\n"),
            )
            .unwrap();
            repository.git(&["add", "-A"]);
            repository.git(&["commit", "-m", subject]);
        }

        // Age the cached entry so the next catalogue read refills it, which
        // is what brings the mirror — and the head freshness compares
        // against — up to date.
        let entry = home.marketplace_cache_dir().join("mkt");
        let meta_path = entry.join("catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();
        // A fresh application, the way a new invocation is: the catalogue
        // is refilled from disk rather than answered from this one's memo.
        let application = UzeApplication::new(home.clone(), Vec::new());
        // `list` is the read that refills an expired entry; the plugin
        // reads deliberately answer from the entry as it stands, so that no
        // listing pays the network.
        application.marketplace().list().unwrap();

        let listed = application.plugins().list().unwrap();
        let flow = listed
            .iter()
            .find(|plugin| plugin.active_name == "flow")
            .expect("flow is installed");
        assert_eq!(
            flow.freshness.state,
            crate::application::FreshnessState::Behind { commits: None },
            "a listing reports that there is something newer, and counts nothing"
        );
        assert!(
            flow.freshness.established_at_unix.is_some(),
            "carrying when the comparison was made, which is what makes it \
             readable as an answer rather than as a guess"
        );

        fs::remove_dir_all(&home_root).unwrap();
    }

    /// An open workspace learns of a plugin's new revision from its own
    /// tick: nothing reads a catalogue there, so keeping current is what
    /// fetches the stale marketplace, and only the stale one.
    #[test]
    fn keeping_current_fetches_a_stale_marketplace_and_applies_what_it_brought() {
        let home_root = uze_testkit::temp::scratch("keep-current");
        let (repository, _first) = marketplace("keep-current-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();

        fs::write(
            repository.root().join("plugins/flow/skills/one/SKILL.md"),
            "---\nname: one\ndescription: d\n---\n\nflow second.\n",
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "second"]);
        let second = repository.head();

        assert!(
            application.plugins().keep_current().is_empty(),
            "an answer inside the hour is not asked again"
        );

        let meta_path = home.marketplace_cache_dir().join("mkt/catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();

        let outcomes = application.plugins().keep_current();
        assert_eq!(outcomes.len(), 1, "{outcomes:?}");
        assert!(outcomes[0].applied, "{outcomes:?}");
        assert_eq!(
            mirrored_head(&home, "mkt").map(|head| head.commit),
            Some(second)
        );
        let flow = application.package_by_name("flow").unwrap();
        assert!(
            fs::read_to_string(flow.root.join("skills/one/SKILL.md"))
                .unwrap()
                .contains("flow second."),
            "the new revision is what is installed"
        );

        fs::remove_dir_all(&home_root).unwrap();
    }

    /// An update the pass could not apply is not tried again on every
    /// wake: trying is a fetch of its own, outside the claim, so a wake
    /// tries only the plugins of a marketplace this very pass fetched,
    /// once its hour is out, whether or not the fetch brought anything.
    #[test]
    fn keeping_current_tries_the_plugins_of_marketplaces_due_on_this_wake() {
        let home_root = uze_testkit::temp::scratch("keep-current-unmoved");
        let (repository, _first) = marketplace("keep-current-unmoved-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();
        fs::write(
            repository.root().join("plugins/flow/skills/one/SKILL.md"),
            "---\nname: one\ndescription: d\n---\n\nflow second.\n",
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "second"]);
        // Learned as behind by a fresh read, the way a listing learns it,
        // and left there: an update held for the operator reads the same.
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        assert!(
            application
                .plugin_summary(&application.package_by_name("flow").unwrap())
                .unwrap()
                .freshness
                .behind()
        );

        assert!(
            application.plugins().keep_current().is_empty(),
            "no marketplace was due on this wake, so nothing is tried"
        );

        // The hour passes. The fetch brings nothing new, since something
        // else already moved the mirror, and the plugin is tried all the same.
        let meta_path = home.marketplace_cache_dir().join("mkt/catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();
        let outcomes = application.plugins().keep_current();
        assert_eq!(outcomes.len(), 1, "{outcomes:?}");
        assert!(outcomes[0].applied, "{outcomes:?}");
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A revision that asks to run something new is never applied in the
    /// background, and is reported as waiting for the operator, which a
    /// plain failure is not.
    #[test]
    fn an_update_asking_to_run_something_new_waits_for_the_operator() {
        let home_root = uze_testkit::temp::scratch("keep-current-consent");
        let (repository, _first) = marketplace("keep-current-consent-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();
        fs::write(
            repository.root().join("plugins/flow/mcp.json"),
            r#"{"mcpServers":{"new":{"command":"new-server","args":[]}}}"#,
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "asks for a server"]);
        let meta_path = home.marketplace_cache_dir().join("mkt/catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();

        let outcomes = application.plugins().keep_current();
        assert_eq!(outcomes.len(), 1, "{outcomes:?}");
        assert!(!outcomes[0].applied, "{outcomes:?}");
        assert!(outcomes[0].waits_for_operator, "{outcomes:?}");
        assert!(
            !application
                .package_by_name("flow")
                .unwrap()
                .root
                .join("mcp.json")
                .exists(),
            "the installed revision is untouched"
        );
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A remote that did not answer is not asked again on every wake: the
    /// attempt waits out the hour like an answer, and leaves the entry it
    /// could not refresh as it was.
    #[test]
    fn an_unanswered_marketplace_fetch_waits_the_hour() {
        let home_root = uze_testkit::temp::scratch("keep-current-unanswered");
        let (repository, first) = marketplace("keep-current-unanswered-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        let meta_path = home.marketplace_cache_dir().join("mkt/catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        let aged = serde_json::to_vec_pretty(&meta).unwrap();
        fs::write(&meta_path, &aged).unwrap();

        let away = repository.root().with_extension("away");
        fs::rename(repository.root(), &away).unwrap();
        assert!(
            application
                .marketplace_catalogues
                .refresh_stale(&home)
                .is_empty()
        );
        assert_eq!(
            fs::read(&meta_path).unwrap(),
            aged,
            "the entry is as it was"
        );

        fs::rename(&away, repository.root()).unwrap();
        repository.git(&["commit", "--allow-empty", "-m", "second"]);
        assert!(
            application
                .marketplace_catalogues
                .refresh_stale(&home)
                .is_empty(),
            "not asked again within the hour"
        );
        assert_eq!(
            mirrored_head(&home, "mkt").map(|head| head.commit),
            Some(first)
        );
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A fetch another process is making is not made again: the tick that
    /// finds the claim held fetches nothing.
    #[test]
    fn a_marketplace_fetch_another_process_holds_is_skipped() {
        let home_root = uze_testkit::temp::scratch("keep-current-claimed");
        let (repository, first) = marketplace("keep-current-claimed-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        repository.git(&["commit", "--allow-empty", "-m", "second"]);
        let meta_path = home.marketplace_cache_dir().join("mkt/catalogue.json");
        let mut meta: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
        meta["cached_at_unix_nanos"] = serde_json::json!(0);
        fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();

        let held = uze_core::persistence::FileLock::acquire(
            &home.fetch_lock_path(),
            std::time::Duration::ZERO,
            std::time::Duration::ZERO,
        )
        .unwrap();

        assert!(
            application
                .marketplace_catalogues
                .refresh_stale(&home)
                .is_empty()
        );
        assert_eq!(
            mirrored_head(&home, "mkt").map(|head| head.commit),
            Some(first)
        );

        drop(held);
        assert_eq!(
            application.marketplace_catalogues.refresh_stale(&home),
            ["mkt".to_owned()]
        );
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// Updating fetches the mirror the catalogue is read from, so the head
    /// the catalogue records moves with it: the plugin just updated reads
    /// as up to date at once, not when the catalogue's window runs out.
    #[test]
    fn an_updated_plugin_reads_as_up_to_date_before_its_catalogue_expires() {
        let home_root = uze_testkit::temp::scratch("freshness-after-update");
        let (repository, _first) = marketplace("freshness-after-update-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());

        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();
        application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();
        fs::write(
            repository.root().join("plugins/flow/skills/one/SKILL.md"),
            "---\nname: one\ndescription: d\n---\n\nflow second.\n",
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "second"]);

        application
            .plugins()
            .update("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();

        // A fresh application, the way the next invocation is: nothing it
        // answers can come from the memo of the one that updated.
        let application = UzeApplication::new(home.clone(), Vec::new());
        let listed = application.plugins().list().unwrap();
        let flow = listed
            .iter()
            .find(|plugin| plugin.active_name == "flow")
            .expect("flow is installed");
        assert_eq!(
            flow.freshness.state,
            crate::application::FreshnessState::UpToDate,
            "the revision update installed is the head the catalogue records"
        );
        assert_eq!(
            mirrored_head(&home, "mkt").map(|head| head.commit),
            Some(repository.head())
        );

        fs::remove_dir_all(&home_root).unwrap();
    }

    #[test]
    fn two_plugins_from_one_marketplace_share_one_mirror() {
        let home_root = uze_testkit::temp::scratch("mirror-second");
        let (repository, _first) = marketplace("mirror-second-src");
        let home = UzeHome::at(home_root.join("uze"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        application
            .marketplace()
            .add(&format!("file://{}", repository.root().display()))
            .unwrap();

        let first = application
            .marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();
        let second = application
            .marketplace()
            .install_plugin("review@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();

        // One mirror, whatever was installed from it. The clone this
        // replaces was paid per plugin.
        let entries: Vec<_> = fs::read_dir(home.marketplace_cache_dir())
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(
            entries.len(),
            1,
            "one cache entry per marketplace: {entries:?}"
        );
        assert!(mirror_dir(&home, "mkt").join("HEAD").is_file());

        // And the Store stands on its own once the cache is gone: nothing
        // a harness reads depends on the mirror existing.
        fs::remove_dir_all(home.cache_dir()).unwrap();
        assert!(
            first
                .plugin
                .store_path
                .join("skills/one/SKILL.md")
                .is_file(),
            "the first plugin still reads"
        );
        assert!(
            second
                .plugin
                .store_path
                .join("skills/one/SKILL.md")
                .is_file(),
            "the second plugin still reads"
        );

        fs::remove_dir_all(&home_root).unwrap();
    }
}

#[cfg(test)]
mod mirror_tests_support {
    /// A repository holding a marketplace named `name`, with one plugin.
    pub(super) fn plugin_repository(name: &str) -> std::path::PathBuf {
        let root = uze_testkit::temp::scratch(&format!("prefetch-{name}"));
        std::fs::create_dir_all(root.join("plugins/solo")).unwrap();
        std::fs::write(root.join("plugins/solo/plugin.json"), r#"{"name":"solo"}"#).unwrap();
        std::fs::write(
            root.join("marketplace.json"),
            serde_json::json!({
                "name": name,
                "plugins": [{ "name": "solo", "source": "./plugins/solo" }],
            })
            .to_string(),
        )
        .unwrap();
        uze_testkit::git::commit_everything_in(&root);
        root
    }
}

#[cfg(test)]
mod removal_tests {
    use super::mirror_tests::marketplace;
    use crate::UzeApplication;
    use std::fs;
    use uze_core::UzeError;
    use uze_core::integration::{AttachmentInspection, AttachmentState};
    use uze_core::{PackageSource, UzeHome};

    #[test]
    fn removing_a_marketplace_invalidates_the_inspection_cache() {
        let base = uze_testkit::temp::scratch("market-remove-invalidates");
        let home = UzeHome::at(base.join("home"));
        let application = UzeApplication::new(home.clone(), Vec::new());
        uze_core::state::marketplace_add(
            &home,
            "tools",
            PackageSource::Local {
                path: base.join("tools"),
            },
        )
        .unwrap();
        let matched = AttachmentInspection {
            state: AttachmentState::Matched,
            reason: String::new(),
        };
        application.inspection_cache.put("ledger", &matched, None);

        application.marketplace().remove("tools").unwrap();

        assert!(
            application.inspection_cache.get("ledger", None).is_none(),
            "a verdict cached before the removal must not outlive it"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// A committed marketplace named `name` with one plugin. Not a
    /// `Repository`, which holds the process environment and so allows
    /// only one at a time.
    fn plugin_repository(label: &str, name: &str) -> std::path::PathBuf {
        let root = uze_testkit::temp::scratch(label);
        fs::create_dir_all(root.join("plugins/solo/skills/one")).unwrap();
        fs::write(
            root.join("plugins/solo/plugin.json"),
            r#"{"name":"solo","description":"d"}"#,
        )
        .unwrap();
        fs::write(
            root.join("plugins/solo/skills/one/SKILL.md"),
            "---\nname: one\ndescription: d\n---\n\nsolo.\n",
        )
        .unwrap();
        fs::write(
            root.join("marketplace.json"),
            serde_json::json!({
                "name": name,
                "plugins": [{ "name": "solo", "source": "./plugins/solo" }],
            })
            .to_string(),
        )
        .unwrap();
        uze_testkit::git::commit_everything_in(&root);
        root
    }

    /// A marketplace's plugins are listed, and one asked about by name is
    /// that one, with the revision its own directory was last written at.
    #[test]
    fn a_marketplace_plugin_is_found_by_its_own_name_with_its_revision() {
        let home_root = uze_testkit::temp::scratch("market-inspect-plugin");
        let (repository, _first) = marketplace("market-inspect-plugin-src");
        let app = UzeApplication::new(UzeHome::at(home_root.join("uze")), Vec::new());
        app.marketplace()
            .register_typed_source(&PackageSource::git(repository.root().to_string_lossy()))
            .unwrap();

        let offered: Vec<String> = app
            .marketplace()
            .plugins()
            .unwrap()
            .into_iter()
            .filter(|plugin| plugin.marketplace == "mkt")
            .map(|plugin| plugin.name)
            .collect();
        assert_eq!(offered, ["flow", "review"]);

        let review = app.marketplace().inspect_plugin("mkt", "review").unwrap();
        assert_eq!(review.summary.name, "review");
        assert!(
            matches!(
                review.revision,
                Some(crate::application::Revision::Commit { .. })
            ),
            "{:?}",
            review.revision
        );

        app.marketplace()
            .install_plugin("flow@mkt", &uze_core::trust::AlwaysTrust)
            .unwrap();
        let installed = app.plugins().inspect("flow@mkt").unwrap();
        assert!(
            matches!(
                installed.revision,
                Some(crate::application::Revision::Commit { .. })
            ),
            "{:?}",
            installed.revision
        );
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// Linking keeps the commit each plugin installed from that marketplace
    /// was pinned to, and only those; unlinking says whether there was a
    /// link to stop.
    #[test]
    fn linking_keeps_the_pins_of_that_marketplaces_plugins() {
        let home_root = uze_testkit::temp::scratch("market-link-pins");
        let (repository, first) = marketplace("market-link-pins-src");
        let other = plugin_repository("market-link-pins-other", "other");
        let home = UzeHome::at(home_root.join("uze"));
        let app = UzeApplication::new(home.clone(), Vec::new());
        for source in [repository.root(), other.as_path()] {
            app.marketplace().add(&source.to_string_lossy()).unwrap();
        }
        for plugin in ["flow@mkt", "solo@other"] {
            app.marketplace()
                .install_plugin(plugin, &uze_core::trust::AlwaysTrust)
                .unwrap();
        }

        let checkout = home_root.join("checkout");
        assert!(
            app.marketplace().link("mkt", &checkout).unwrap(),
            "a checkout not there yet is cloned"
        );
        let record = uze_core::state::marketplace_get(&home, "mkt")
            .unwrap()
            .unwrap();
        assert_eq!(
            record.pinned_before_link,
            std::collections::BTreeMap::from([("flow".to_owned(), first)])
        );
        let registration = app
            .marketplace()
            .register(&repository.root().to_string_lossy())
            .unwrap();
        assert!(registration.linked);
        assert_eq!(
            registration
                .checkout
                .map(|path| uze_platform::path::canonical(&path).unwrap()),
            Some(uze_platform::path::canonical(&checkout).unwrap())
        );

        assert!(app.marketplace().unlink("mkt").unwrap());
        assert!(!app.marketplace().unlink("mkt").unwrap());
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A harness whose derived view is rebuilt on every republish, counted.
    struct Republishing(std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl uze_core::integration::IntegrationPort for Republishing {
        fn id(&self) -> &'static str {
            "republishing"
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
        fn republish_packages(
            &self,
            _packages: &[uze_core::StoredPackage],
        ) -> uze_core::Result<()> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }

    /// Removing a marketplace takes its own plugins with it, leaves
    /// another marketplace's alone, and rebuilds the views that listed
    /// what went.
    #[test]
    fn removing_a_marketplace_takes_only_its_own_plugins() {
        let home_root = uze_testkit::temp::scratch("market-remove-own");
        let (repository, _first) = marketplace("market-remove-own-src");
        let other = plugin_repository("market-remove-own-other", "other");
        let republished = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let app = UzeApplication::new(
            UzeHome::at(home_root.join("uze")),
            vec![Box::new(Republishing(republished.clone()))],
        );
        for source in [repository.root(), other.as_path()] {
            app.marketplace().add(&source.to_string_lossy()).unwrap();
        }
        for plugin in ["flow@mkt", "solo@other"] {
            app.marketplace()
                .install_plugin(plugin, &uze_core::trust::AlwaysTrust)
                .unwrap();
        }

        let before = republished.load(std::sync::atomic::Ordering::SeqCst);
        let report = app.marketplace().remove("mkt").unwrap();
        assert_eq!(report.removed, ["flow@mkt"]);
        assert!(
            republished.load(std::sync::atomic::Ordering::SeqCst) > before,
            "the views were rebuilt without what went"
        );
        assert!(report.record_removed);
        let left: Vec<String> = app
            .plugins()
            .list()
            .unwrap()
            .into_iter()
            .map(|plugin| plugin.id)
            .collect();
        assert_eq!(left, ["solo@other"]);
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// What registering says about where a marketplace is read: a local
    /// directory, repository or not, resolves only here; a repository
    /// reached by URL resolves anywhere.
    #[test]
    fn a_registration_says_where_it_is_read_and_whether_it_travels() {
        let home_root = uze_testkit::temp::scratch("market-register");
        let app = UzeApplication::new(UzeHome::at(home_root.join("uze")), Vec::new());

        let plain = home_root.join("plain");
        fs::create_dir_all(&plain).unwrap();
        fs::write(
            plain.join("marketplace.json"),
            r#"{"name":"plain","plugins":[]}"#,
        )
        .unwrap();
        let registered = app
            .marketplace()
            .register(&plain.to_string_lossy())
            .unwrap();
        assert!(registered.added);
        assert!(registered.resolves_here_only);
        assert_eq!(
            registered
                .checkout
                .map(|path| uze_platform::path::canonical(&path).unwrap()),
            Some(uze_platform::path::canonical(&plain).unwrap())
        );

        let travelling = plugin_repository("market-register-travelling", "travelling");
        uze_testkit::git::isolated_git_in(
            &travelling,
            &[
                "remote",
                "add",
                "origin",
                "https://example.com/acme/travelling",
            ],
        );
        let registered = app
            .marketplace()
            .register(&travelling.to_string_lossy())
            .unwrap();
        assert!(
            !registered.resolves_here_only,
            "a checkout with an origin resolves wherever the origin does"
        );

        let local = plugin_repository("market-register-local", "local");
        let registered = app
            .marketplace()
            .register(&local.as_path().to_string_lossy())
            .unwrap();
        assert!(registered.resolves_here_only, "a repository with no origin");
        assert!(registered.checkout.is_some());

        let remote = plugin_repository("market-register-remote", "remote");
        let registered = app
            .marketplace()
            .register_typed_source(&uze_core::PackageSource::git(
                remote.as_path().to_string_lossy(),
            ))
            .unwrap();
        assert!(registered, "newly registered");
        assert!(
            !app.marketplace()
                .register_typed_source(&uze_core::PackageSource::git(
                    remote.as_path().to_string_lossy(),
                ))
                .unwrap(),
            "already registered from the same source"
        );
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A Git source's reference travels with the request for it.
    #[test]
    fn a_marketplace_request_keeps_the_reference_asked_for() {
        let request = super::MarketplaceRequest::of(&uze_core::PackageSource::Git {
            url: "https://example.com/acme/market".to_owned(),
            reference: Some("v1".to_owned()),
            subdirectory: None,
        })
        .unwrap();
        assert_eq!(request.reference.as_deref(), Some("v1"));
    }

    #[test]
    fn host_aliases_are_defined_made_default_and_removed() {
        let home_root = uze_testkit::temp::scratch("market-hosts");
        let app = UzeApplication::new(UzeHome::at(home_root.join("uze")), Vec::new());
        let market = app.marketplace();
        market.define_host("acme", "https://git.acme.test").unwrap();
        market
            .define_host("spare", "https://git.spare.test")
            .unwrap();
        let entry = |alias: &str| {
            market
                .hosts()
                .unwrap()
                .into_iter()
                .find(|entry| entry.alias == alias)
        };
        assert_eq!(entry("acme").unwrap().base, "https://git.acme.test");
        assert!(!entry("acme").unwrap().default);

        market.set_default_host("acme").unwrap();
        assert!(entry("acme").unwrap().default);

        assert!(!market.remove_host("spare").unwrap(), "not the default");
        assert!(entry("spare").is_none());
        assert!(market.remove_host("acme").unwrap(), "it was the default");
        assert!(entry("acme").is_none());
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// A refused short locator suggests the same path on every other host
    /// at a forge's root, and never the host asked or one serving under a
    /// path of its own.
    #[test]
    fn a_refused_locator_suggests_the_other_hosts_at_a_root() {
        let home_root = uze_testkit::temp::scratch("market-suggest");
        let home = UzeHome::at(home_root.join("uze"));
        uze_core::hosts::define(&home, "acme", "https://git.acme.test").unwrap();
        uze_core::hosts::define(&home, "nested", "https://git.nested.test/group").unwrap();
        let hosts = uze_core::hosts::load(&home).unwrap();
        let asked = uze_core::PackageSource::git("https://git.acme.test/my-org/plugins");
        let refused = || UzeError::RepositoryAccessRefused {
            detail: "not found".to_owned(),
        };

        let UzeError::RepositoryAccessRefused { detail } =
            super::suggesting_other_hosts(refused(), &asked, &hosts)
        else {
            panic!("the refusal stays a refusal");
        };
        assert!(detail.contains("github:my-org/plugins"), "{detail}");
        assert!(!detail.contains("acme:"), "the host asked: {detail}");
        assert!(!detail.contains("nested:"), "a host under a path: {detail}");

        let bare = uze_core::PackageSource::git("https://git.acme.test/");
        let UzeError::RepositoryAccessRefused { detail } =
            super::suggesting_other_hosts(refused(), &bare, &hosts)
        else {
            panic!("the refusal stays a refusal");
        };
        assert_eq!(detail, "not found", "no path to suggest elsewhere");
        fs::remove_dir_all(&home_root).unwrap();
    }

    fn prefetched(app: &UzeApplication, wanted: &[(String, super::MarketplaceRequest)]) -> usize {
        app.mirrors_fetched.lock().unwrap().clear();
        super::prefetch_mirrors(
            &app.home,
            &app.mirrors_fetched,
            &app.marketplace_catalogues,
            wanted,
            None,
        );
        app.mirrors_fetched.lock().unwrap().len()
    }

    /// Every distinct marketplace an operation will read, two or more, is
    /// fetched up front, each once; one read from a linked checkout has no
    /// mirror to fetch.
    #[test]
    fn the_marketplaces_an_operation_reads_are_fetched_up_front() {
        let home_root = uze_testkit::temp::scratch("market-prefetch");
        let home = UzeHome::at(home_root.join("uze"));
        let app = UzeApplication::new(home.clone(), Vec::new());
        let repositories: Vec<_> = ["one", "two", "three", "linked"]
            .iter()
            .map(|name| super::mirror_tests_support::plugin_repository(name))
            .collect();
        let request = |index: usize| {
            let source = PackageSource::git(repositories[index].to_string_lossy());
            super::MarketplaceRequest::of(&source).unwrap()
        };
        uze_core::state::marketplace_add(
            &home,
            "linked",
            PackageSource::git(repositories[3].to_string_lossy()),
        )
        .unwrap();
        uze_core::state::marketplace_link(&home, "linked", &repositories[3], Default::default())
            .unwrap();

        let three = [
            ("one".to_owned(), request(0)),
            ("two".to_owned(), request(1)),
            ("one".to_owned(), request(0)),
            ("three".to_owned(), request(2)),
            ("linked".to_owned(), request(3)),
        ];
        assert_eq!(prefetched(&app, &three), 3);
        let two = [
            ("one".to_owned(), request(0)),
            ("two".to_owned(), request(1)),
        ];
        assert_eq!(prefetched(&app, &two), 2);
        fs::remove_dir_all(&home_root).unwrap();
    }

    /// Fetching reads again what this process had already listed, from the
    /// mirror's remote or from the directory the marketplace is read at.
    #[test]
    fn fetching_lists_what_the_marketplace_offers_now() {
        for remote in [false, true] {
            let root = uze_testkit::temp::scratch("market-fetch");
            let market = root.join("market");
            uze_testkit::marketplace::stage_extensions(&market, "studio", &["gsd-band"]);
            let app = UzeApplication::new(UzeHome::at(root.join("uze")), Vec::new());
            let source = if remote {
                PackageSource::git(format!("file://{}", market.display()))
            } else {
                PackageSource::Local {
                    path: market.clone(),
                }
            };
            app.marketplace().register_typed_source(&source).unwrap();
            let offered = || app.marketplace().list().unwrap()[1].extension_count;
            assert_eq!(offered(), 1);
            uze_testkit::marketplace::stage_extensions(
                &market,
                "studio",
                &["gsd-band", "gsd-panel"],
            );
            assert_eq!(offered(), 1, "nothing read it again");

            app.marketplace().fetch("studio").unwrap();

            assert_eq!(offered(), 2, "remote: {remote}");
            fs::remove_dir_all(&root).unwrap();
        }
    }
}
