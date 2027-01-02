//! Cache of what a registered marketplace offers — ADR 018's contract
//! applied to a remote.
//!
//! A marketplace registered by URL is a Git repository somewhere else.
//! Listing what it offers means reading its `marketplace.json`, and doing
//! that by cloning the whole repository into a scratch directory made
//! every listing a network round trip: seconds over SSH, paid by
//! `market list`, by the plugin picker, and twice by every refresh of the
//! management screen. A remote is the one input UZE reads that has no
//! fingerprint at all, so the contract here is TTL plus mutation
//! invalidation, nothing cleverer:
//!
//! - one checkout per Git marketplace under
//!   `UzeHome::marketplace_cache_dir()`, with a small `catalogue.json`
//!   beside it recording the source it was read from and when;
//! - in-process memoization on top, so a marketplace listing and a plugin
//!   listing in one command read the directory once;
//! - a bounded TTL, after which the next read clones again — once per
//!   window, not once per screen;
//! - `market add` fills the entry from the clone it already made to learn
//!   the marketplace's name, so registering the same source again is how
//!   a catalogue is refreshed on demand; `market remove` drops it;
//! - a local marketplace is read in place every time: there is no remote
//!   to spare, and its author is editing it.
//!
//! Fail-open like the other two caches: an unreadable entry is a miss,
//! and a refill that fails while an expired entry still exists answers
//! with what was last seen — a listing must not be worse offline than it
//! was the last time the remote answered.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use uze_core::DeclaredRef;

use super::inspection_cache::now_unix_nanos;

use uze_core::{
    PackageSource, Result, UzeError, UzeHome,
    acquisition::{
        self,
        marketplace::{Kind, MarketplaceManifest, MarketplaceSubpath, PluginListing},
    },
    anchor::MARKETPLACE_MANIFEST_NAME,
    capability::extension,
    engine::{self, Brings},
};

/// How long a catalogue stands for before a read clones the remote again.
/// Shorter than the detection cache's day: a marketplace has a person on
/// the other end pushing to it, and nothing here can see that happen.
pub(crate) const MAX_AGE: Duration = Duration::from_secs(60 * 60);

const META_FILE: &str = "catalogue.json";
/// When the background pass last tried to fetch, answered or not: an
/// unanswered fetch waits out [`MAX_AGE`] like an answered one, since a
/// remote that is down stays down for longer than one wake. A file of its
/// own, so stamping an attempt never rewrites an entry another process
/// may have just refreshed.
const ATTEMPT_FILE: &str = "fetch-attempt";
/// The plugin's own manifest, where its listing is read from.
const PLUGIN_MANIFEST: &str = "plugin.json";
/// The mirror itself: a bare, blobless clone.
const REPOSITORY_DIR: &str = "repo";
/// Where a plugin's bytes are written when something asks about one.
const MATERIALIZED_DIR: &str = "plugins";
/// How a materialization still being written is named, beside the plugin
/// it will become.
const STAGING_PREFIX: &str = ".staging-";

/// A marketplace's manifest, and how to reach the bytes of a plugin it
/// offers.
///
/// The two are separate because a Git marketplace has no directory: its
/// catalogue is a mirror, which answers "what is offered" from history and
/// materializes a plugin's own subdirectory only when something asks for
/// it. A local marketplace is the directory, read where it is.
#[derive(Clone, Debug)]
pub struct Catalogue {
    pub manifest: MarketplaceManifest,
    pub reach: Reach,
    /// What each entry's own manifest says about it, at the revision the
    /// catalogue was read at.
    pub listings: Listings,
}

/// What entries say about themselves, by name. One missing here is listed
/// without a description.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Listings {
    pub plugins: BTreeMap<String, PluginListing>,
    pub extensions: BTreeMap<String, extension::Listing>,
}

impl Listings {
    /// The listings of each of `kinds` that `manifest` offers, from the
    /// files `read` opens for an entry by its kind and name, and `paths`,
    /// every file of a plugin from its own root.
    pub(crate) fn of(
        manifest: &MarketplaceManifest,
        kinds: &[Kind],
        read: impl Fn(Kind, &str, &str) -> Option<Vec<u8>>,
        paths: impl Fn(&str) -> Vec<String>,
    ) -> Self {
        let entries = |kind| {
            let asked = kinds.contains(&kind);
            manifest.entries(kind).iter().filter(move |_| asked)
        };
        Self {
            plugins: entries(Kind::Plugin)
                .map(|entry| {
                    let read = |file: &str| read(Kind::Plugin, &entry.name, file);
                    let mut listing = PluginListing::read(read(PLUGIN_MANIFEST).as_deref());
                    listing.brings =
                        Brings::count(paths(&entry.name).iter().map(String::as_str), read);
                    (entry.name.clone(), listing)
                })
                .collect(),
            extensions: entries(Kind::Extension)
                .filter_map(|entry| {
                    let bytes = read(Kind::Extension, &entry.name, extension::MANIFEST_FILE)?;
                    let listing = extension::Listing::read(bytes, &entry.name)?;
                    Some((entry.name.clone(), listing))
                })
                .collect(),
        }
    }
}

/// Where a catalogue's plugins are read from.
#[derive(Clone, Debug)]
pub enum Reach {
    /// The marketplace's own directory on this machine — its author is
    /// editing it, so it is read in place and never copied.
    InPlace { root: PathBuf },
    /// A mirror and the commit this catalogue was read at. A plugin's
    /// bytes are written out on demand, under `materialized`, and only
    /// for the plugins something actually asks about.
    Mirrored {
        repository: PathBuf,
        commit: String,
        subpath: MarketplaceSubpath,
        materialized: PathBuf,
    },
}

impl Catalogue {
    /// The directory holding the entry `name`'s bytes, materializing them when the
    /// catalogue is a mirror and they are not out yet.
    ///
    /// Bounded by what is asked for: browsing a marketplace's listing
    /// materializes nothing, and looking at one plugin materializes that
    /// plugin. The whole-tree copy this replaces wrote out every directory
    /// in the repository, installed or not.
    pub fn entry_root(&self, kind: Kind, name: &str) -> Result<PathBuf> {
        match &self.reach {
            Reach::InPlace { root } => {
                acquisition::marketplace::resolve_entry_source(&self.manifest, kind, name, root)
            }
            Reach::Mirrored {
                repository,
                commit,
                subpath,
                materialized,
            } => {
                // One directory per commit, published whole: a commit never
                // changes, so nothing written there is ever rewritten or
                // cleared under a reader, in this process or another.
                let out = materialized.join(commit).join(directory_name(name));
                let within = subpath.entry_path(&self.manifest, kind, name)?;
                if !out.exists() {
                    publish(&out, |staging| {
                        acquisition::mirror::materialize_subdirectory(
                            repository,
                            commit,
                            Some(&within),
                            staging,
                        )
                    })?;
                }
                acquisition::marketplace::resolve_entry_source(
                    &self.manifest,
                    kind,
                    name,
                    &subpath.directory_in(&out)?,
                )
            }
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Meta {
    source: PackageSource,
    cached_at_unix_nanos: u128,
    /// The commit the mirror was read at. Recorded because the whole
    /// reason to keep a repository rather than a copied tree is to be able
    /// to say which revision an answer is about.
    #[serde(default)]
    commit: Option<String>,
    /// The listings read at `commit`, so a listing served from this entry
    /// runs no process for them. Absent from an entry an older build wrote;
    /// read and written back on the next read, since this is cache.
    #[serde(default)]
    listed: Option<Listings>,
    /// What each ref an installed plugin is declared at named when the
    /// mirror was last fetched, beside `commit`, which answers for the
    /// registered ref alone. Kept here so that saying whether such a plugin
    /// is current runs no process either.
    #[serde(default)]
    followed: BTreeMap<DeclaredRef, String>,
}

pub struct MarketplaceCatalogues {
    home: UzeHome,
    root: PathBuf,
    memo: std::sync::Mutex<HashMap<String, Catalogue>>,
}

/// Proof that this process holds a marketplace's mirror: what writes the
/// mirror, or the entry recorded from it, asks for one. Released when
/// dropped.
pub(crate) struct MirrorHold {
    _lock: uze_core::persistence::FileLock,
}

/// How long a writer waits for another to finish with a mirror: a fetch
/// over a slow link, a clone of a large marketplace.
const MIRROR_PATIENCE: Duration = Duration::from_secs(120);
/// How long the background pass waits: only long enough to outlast a holder
/// that is not fetching, as the collector is while it prunes. The pass has
/// stamped its attempt by then, so giving up at once would put the fetch off
/// by [`MAX_AGE`]. A mirror another process is fetching is that process's to
/// bring up to date.
const BACKGROUND_PATIENCE: Duration = Duration::from_millis(25);

impl MarketplaceCatalogues {
    pub fn new(home: &UzeHome) -> Self {
        Self {
            home: home.clone(),
            root: home.marketplace_cache_dir(),
            memo: std::sync::Mutex::new(HashMap::new()),
        }
    }

    /// Holds `name`'s mirror against every other writer, in this process
    /// or another, waiting up to [`MIRROR_PATIENCE`] for one to finish.
    pub(crate) fn hold(&self, name: &str) -> Result<MirrorHold> {
        self.hold_within(name, MIRROR_PATIENCE)
    }

    fn hold_within(&self, name: &str, patience: Duration) -> Result<MirrorHold> {
        uze_core::persistence::FileLock::acquire(
            &self.home.mirror_lock_path(&directory_name(name)),
            patience,
            Duration::from_millis(1).max(patience / 100),
        )
        .map(|lock| MirrorHold { _lock: lock })
    }

    /// The catalogue registered as `name` at `source`. A Git source is
    /// answered from the cache while its entry stands, and refilled by
    /// cloning when it does not; a local source is read where it is.
    pub fn read(&self, name: &str, source: &PackageSource) -> Result<Catalogue> {
        if let Some(catalogue) = self
            .memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
        {
            return Ok(catalogue.clone());
        }
        let catalogue =
            match source {
                PackageSource::Local { path } => read_in_place(path)?,
                PackageSource::Embedded { .. } => {
                    return Err(UzeError::ExposureUnavailable(
                        "embedded marketplace cannot be used as marketplace source".to_owned(),
                    ));
                }
                PackageSource::Git { .. } => match self.on_disk(name, source, false) {
                    Some(catalogue) => catalogue,
                    // Read again once held: the writer waited on may have
                    // just refilled it.
                    None => match self.hold(name).and_then(|held| {
                        match self.on_disk(name, source, false) {
                            Some(catalogue) => Ok(catalogue),
                            None => self.refill(name, source, &held),
                        }
                    }) {
                        Ok(catalogue) => catalogue,
                        Err(error) => self.on_disk(name, source, true).ok_or(error)?,
                    },
                },
            };
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.to_owned(), catalogue.clone());
        Ok(catalogue)
    }

    /// The catalogue as it stands on this disk, however old — never
    /// refilled.
    ///
    /// For a reader that must answer *now*: selecting a plugin used to
    /// reach `read`, which refills an entry past its window, which is a
    /// `git fetch` to a remote. A click then paid an SSH round trip, and a
    /// second click during it cancelled the first part-way.
    ///
    /// Refreshing belongs to the background pass that already runs when
    /// the client opens. An answer here is as old as the last one of those,
    /// which is what the established-at date beside it is for.
    pub fn read_as_it_stands(&self, name: &str, source: &PackageSource) -> Result<Catalogue> {
        if let Some(catalogue) = self
            .memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
        {
            return Ok(catalogue.clone());
        }
        let catalogue = match source {
            PackageSource::Local { path } => read_in_place(path)?,
            _ => self
                .on_disk(name, source, true)
                .ok_or_else(|| UzeError::UnknownMarketplace(name.to_owned()))?,
        };
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.to_owned(), catalogue.clone());
        Ok(catalogue)
    }

    /// Brings `name`'s mirror up to date from `source` now, whatever the age
    /// of its entry: registering a marketplace again is how an operator asks
    /// for that, and it costs a fetch into the mirror this machine already
    /// has rather than a clone.
    pub fn refresh(&self, name: &str, source: &PackageSource) -> Result<Catalogue> {
        self.refresh_within(name, source, MIRROR_PATIENCE)
    }

    fn refresh_within(
        &self,
        name: &str,
        source: &PackageSource,
        patience: Duration,
    ) -> Result<Catalogue> {
        let held = self.hold_within(name, patience)?;
        let catalogue = self.refill(name, source, &held)?;
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.to_owned(), catalogue.clone());
        Ok(catalogue)
    }

    /// Fetches each registered Git marketplace whose entry is past
    /// [`MAX_AGE`], and answers the names it fetched, whether or not the
    /// fetch brought anything: something else may have moved the mirror
    /// since the last pass.
    ///
    /// What an open workspace runs on its tick: nothing else fetches a
    /// mirror until something reads a catalogue, and keeping plugins
    /// current reads none. One process at a time, under
    /// [`UzeHome::fetch_lock_path`]; one that finds it held
    /// fetches nothing and reads what the holder writes. The attempt is
    /// stamped before the fetch, so a remote that does not answer is not
    /// asked again every tick. A marketplace with no entry yet is left to
    /// the first read, and a linked one is read in place.
    pub fn refresh_stale(&self, home: &UzeHome) -> Vec<String> {
        let Some(_claim) = claim_fetch(home) else {
            return Vec::new();
        };
        let Ok(marketplaces) = uze_core::state::marketplace_list(home) else {
            return Vec::new();
        };
        let now = now_unix_nanos();
        let mut fetched = Vec::new();
        for (name, record) in marketplaces {
            if record.link.is_some() || !matches!(record.source, PackageSource::Git { .. }) {
                continue;
            }
            let entry = self.entry_dir(&name);
            let Some(meta) = fs::read(entry.join(META_FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Meta>(&bytes).ok())
            else {
                continue;
            };
            let attempted = fs::read_to_string(entry.join(ATTEMPT_FILE))
                .ok()
                .and_then(|text| text.trim().parse::<u128>().ok())
                .unwrap_or(0);
            if now.saturating_sub(meta.cached_at_unix_nanos.max(attempted)) < MAX_AGE.as_nanos() {
                continue;
            }
            let _ = uze_core::persistence::write_atomic(
                &entry.join(ATTEMPT_FILE),
                now.to_string().as_bytes(),
            );
            match self.refresh_within(&name, &record.source, BACKGROUND_PATIENCE) {
                Ok(_) => fetched.push(name),
                // Another process is fetching it, and what it brings is
                // recorded for every reader.
                Err(UzeError::MutationInProgress { .. }) => {}
                Err(error) => {
                    tracing::warn!(marketplace = %name, %error, "the marketplace could not be fetched");
                }
            }
        }
        fetched
    }

    /// Forgets what `name`'s listing says in both tiers, and keeps its
    /// mirror: what a link or an unlink changes is who answers for the
    /// marketplace, not the clone of its source, which is where the commit
    /// pinned before a link is put back from.
    pub fn forget_listing(&self, name: &str) {
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(name);
        let _held = self.hold(name);
        let Ok(entries) = fs::read_dir(self.entry_dir(name)) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.file_name() == REPOSITORY_DIR {
                continue;
            }
            let path = entry.path();
            let _ = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
    }

    /// Forgets `name` in both tiers. Best effort, as cache: an entry a
    /// writer kept past the wait is removed all the same.
    pub fn invalidate(&self, name: &str) {
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(name);
        let _held = self.hold(name);
        let _ = fs::remove_dir_all(self.entry_dir(name));
    }

    /// Brings `name`'s mirror up to date and reads the manifest out of it.
    ///
    /// The first call clones; every one after it fetches. Nothing is
    /// checked out: the manifest is read from the commit, which is the
    /// whole reason the mirror has no working tree.
    fn refill(&self, name: &str, source: &PackageSource, held: &MirrorHold) -> Result<Catalogue> {
        let _span = tracing::info_span!("marketplace.fetch", marketplace = name).entered();
        let PackageSource::Git { url, reference, .. } = source else {
            return Err(UzeError::ExposureUnavailable(
                "only a Git marketplace is mirrored".to_owned(),
            ));
        };
        let entry = self.entry_dir(name);
        let repository = entry.join(REPOSITORY_DIR);
        super::marketplace::naming_the_marketplace(
            acquisition::mirror::ensure(url, &acquisition::forge::canonical(url), &repository),
            name,
            url,
        )?;
        let commit = acquisition::mirror::resolve(&repository, reference.as_deref())?;
        self.record(name, source, commit, held)
    }

    /// Records what `name`'s registered ref resolves to in its mirror now,
    /// after an install or an update fetched into it.
    ///
    /// Those fetch the same mirror a catalogue is read from, and freshness
    /// compares an installed commit against the head this entry records.
    /// Left alone, `uze update` installed the new head while the entry went
    /// on naming the old one, so every surface reported the plugin it had
    /// just updated as behind until the entry expired.
    ///
    /// Resolved against the *registered* source's ref, not the one the
    /// fetch was made for: a project may declare a different ref, and what
    /// this entry answers is what the marketplace offers. Best effort, as
    /// cache: an entry that cannot be rewritten expires on its own.
    pub(crate) fn absorb_fetch(&self, home: &UzeHome, name: &str, held: &MirrorHold) {
        let Ok(Some(record)) = uze_core::state::marketplace_get(home, name) else {
            return;
        };
        let PackageSource::Git { reference, .. } = &record.source else {
            return;
        };
        if record.link.is_some() {
            return;
        }
        let repository = self.entry_dir(name).join(REPOSITORY_DIR);
        let Ok(commit) = acquisition::mirror::resolve(&repository, reference.as_deref()) else {
            return;
        };
        let followed = self.followed_now(name, &repository);
        let recorded = fs::read(self.entry_dir(name).join(META_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Meta>(&bytes).ok());
        if recorded.is_some_and(|meta| {
            meta.commit.as_deref() == Some(commit.as_str())
                && meta.source.same_source(&record.source)
                && meta.followed == followed
        }) {
            return;
        }
        if let Ok(catalogue) = self.record(name, &record.source, commit, held) {
            self.memo
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(name.to_owned(), catalogue);
        }
    }

    /// Writes `name`'s entry as read from its mirror at `commit`.
    fn record(
        &self,
        name: &str,
        source: &PackageSource,
        commit: String,
        _held: &MirrorHold,
    ) -> Result<Catalogue> {
        let entry = self.entry_dir(name);
        let repository = entry.join(REPOSITORY_DIR);
        let subpath = subpath_of(source)?;
        let manifest = self.manifest_at(&repository, &commit, &subpath)?;
        let listings = mirrored_listings(&repository, &commit, &subpath, &manifest);

        let meta = Meta {
            source: source.clone(),
            cached_at_unix_nanos: now_unix_nanos(),
            commit: Some(commit.clone()),
            listed: Some(listings.clone()),
            followed: self.followed_now(name, &repository),
        };
        let payload = serde_json::to_vec_pretty(&meta).expect("catalogue meta is serializable");
        fs::create_dir_all(&entry).map_err(UzeError::write(&entry))?;
        fs::write(entry.join(META_FILE), payload)
            .map_err(UzeError::write(entry.join(META_FILE)))?;
        prune_materialized(&entry.join(MATERIALIZED_DIR), &commit, MAX_AGE);

        Ok(Catalogue {
            manifest,
            reach: Reach::Mirrored {
                repository,
                commit,
                subpath,
                materialized: entry.join(MATERIALIZED_DIR),
            },
            listings,
        })
    }

    /// Each ref a plugin installed from `name` is declared at, and the commit
    /// it names in the mirror now. A full commit id names itself.
    fn followed_now(&self, name: &str, repository: &Path) -> BTreeMap<DeclaredRef, String> {
        uze_core::store::UzeStore::new(self.home.clone())
            .packages()
            .unwrap_or_default()
            .into_iter()
            .filter(|package| package.id.marketplace() == name)
            .filter_map(|package| package.provenance.declared_ref)
            .filter(|reference| !acquisition::mirror::is_full_commit_id(reference.as_str()))
            .collect::<std::collections::BTreeSet<DeclaredRef>>()
            .into_iter()
            .filter_map(|reference| {
                let commit = acquisition::mirror::resolve(repository, reference.named()).ok()?;
                Some((reference, commit))
            })
            .collect()
    }

    /// Records that `reference` named `commit` in `name`'s mirror, for the
    /// plugin about to be installed at it: the Store, which
    /// [`Self::followed_now`] asks, does not hold it yet. Best effort, as
    /// cache.
    pub(crate) fn follow(
        &self,
        name: &str,
        reference: &DeclaredRef,
        commit: &str,
        _held: &MirrorHold,
    ) {
        if acquisition::mirror::is_full_commit_id(reference.as_str()) {
            return;
        }
        let path = self.entry_dir(name).join(META_FILE);
        let Some(mut meta) = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Meta>(&bytes).ok())
        else {
            return;
        };
        meta.followed.insert(reference.clone(), commit.to_owned());
        if let Ok(payload) = serde_json::to_vec_pretty(&meta) {
            let _ = fs::write(&path, payload);
        }
    }

    fn manifest_at(
        &self,
        repository: &Path,
        commit: &str,
        subpath: &MarketplaceSubpath,
    ) -> Result<MarketplaceManifest> {
        tracing::info!(target: uze_core::acquisition::git::STEP, step = "catalogue");
        let bytes = acquisition::mirror::read_file(repository, commit, &subpath.manifest_path())?;
        acquisition::marketplace::parse_manifest(&bytes)
    }

    /// Registers a Git source whose marketplace name is not known yet:
    /// mirrors it, reads the name out of the manifest, and keeps the mirror
    /// under that name. `market add` used to clone the whole repository for
    /// this and then hand the copy to the cache.
    pub fn adopt(&self, source: &PackageSource) -> Result<(String, Catalogue)> {
        let PackageSource::Git { url, reference, .. } = source else {
            return Err(UzeError::ExposureUnavailable(
                "only a Git marketplace is mirrored".to_owned(),
            ));
        };
        let subpath = subpath_of(source)?;
        let staging = self.root.join(format!(
            ".adopting-{}-{}",
            std::process::id(),
            now_unix_nanos()
        ));
        let adopted = (|| {
            acquisition::mirror::ensure(url, &acquisition::forge::canonical(url), &staging)?;
            let commit = acquisition::mirror::resolve(&staging, reference.as_deref())?;
            let manifest = self.manifest_at(&staging, &commit, &subpath)?;
            let listings = mirrored_listings(&staging, &commit, &subpath, &manifest);
            Ok((manifest.name.clone(), manifest, commit, listings))
        })();
        let (name, manifest, commit, listings) = match adopted {
            Ok(answer) => answer,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };

        let entry = self.entry_dir(&name);
        let repository = entry.join(REPOSITORY_DIR);
        let held = match self.hold(&name) {
            Ok(held) => held,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        let moved = (|| {
            if entry.exists() {
                fs::remove_dir_all(&entry).map_err(UzeError::write(&entry))?;
            }
            fs::create_dir_all(&entry).map_err(UzeError::write(&entry))?;
            fs::rename(&staging, &repository).map_err(UzeError::write(&repository))?;
            let meta = Meta {
                source: source.clone(),
                cached_at_unix_nanos: now_unix_nanos(),
                commit: Some(commit.clone()),
                listed: Some(listings.clone()),
                followed: self.followed_now(&name, &repository),
            };
            let payload = serde_json::to_vec_pretty(&meta).expect("catalogue meta is serializable");
            fs::write(entry.join(META_FILE), payload)
                .map_err(UzeError::write(entry.join(META_FILE)))
        })();
        if moved.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        moved?;
        drop(held);

        let catalogue = Catalogue {
            manifest,
            reach: Reach::Mirrored {
                repository,
                commit,
                subpath,
                materialized: entry.join(MATERIALIZED_DIR),
            },
            listings,
        };
        self.memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.clone(), catalogue.clone());
        Ok((name, catalogue))
    }

    /// The on-disk entry for `name`, if it was read from `source` and,
    /// unless `accept_expired`, inside the TTL.
    fn on_disk(
        &self,
        name: &str,
        source: &PackageSource,
        accept_expired: bool,
    ) -> Option<Catalogue> {
        let entry = self.entry_dir(name);
        let mut meta: Meta = serde_json::from_slice(&fs::read(entry.join(META_FILE)).ok()?).ok()?;
        if !meta.source.same_source(source) {
            return None;
        }
        let age_nanos = now_unix_nanos().saturating_sub(meta.cached_at_unix_nanos);
        if !accept_expired && age_nanos >= MAX_AGE.as_nanos() {
            return None;
        }
        // An entry written by a build that kept a copied tree has no
        // commit; there is nothing to carry across in the cache tier, so it
        // is a miss and the mirror is made.
        let commit = meta.commit.clone()?;
        let repository = entry.join(REPOSITORY_DIR);
        let subpath = subpath_of(source).ok()?;
        let manifest = self.manifest_at(&repository, &commit, &subpath).ok()?;
        let listings = match meta.listed.clone() {
            Some(listings) => listings,
            None => {
                let listings = mirrored_listings(&repository, &commit, &subpath, &manifest);
                meta.listed = Some(listings.clone());
                if let Ok(payload) = serde_json::to_vec_pretty(&meta) {
                    let _ = fs::write(entry.join(META_FILE), payload);
                }
                listings
            }
        };
        Some(Catalogue {
            manifest,
            reach: Reach::Mirrored {
                repository,
                commit,
                subpath,
                materialized: entry.join(MATERIALIZED_DIR),
            },
            listings,
        })
    }

    fn entry_dir(&self, name: &str) -> PathBuf {
        self.root.join(directory_name(name))
    }
}

/// Where a mirrored source's catalogue sits in its repository. A Git
/// source carries it, so answering costs no process.
fn subpath_of(source: &PackageSource) -> Result<MarketplaceSubpath> {
    acquisition::marketplace::repository_of(source).map(|repository| repository.subpath)
}

/// The marketplace manifest at `root`, read where it is.
pub(crate) fn read_in_place(root: &Path) -> Result<Catalogue> {
    let path = root.join(MARKETPLACE_MANIFEST_NAME);
    let bytes = fs::read(&path).map_err(UzeError::read(&path))?;
    let manifest = acquisition::marketplace::parse_manifest(&bytes)?;
    let directory = |kind, name: &str| {
        acquisition::marketplace::resolve_entry_source(&manifest, kind, name, root).ok()
    };
    let listings = Listings::of(
        &manifest,
        &Kind::ALL,
        |kind, name, file| fs::read(directory(kind, name)?.join(file)).ok(),
        |name| {
            directory(Kind::Plugin, name)
                .and_then(|plugin| {
                    let found = engine::discover_files(&plugin, |_| true).ok()?;
                    let within = |path: PathBuf| {
                        let path = path.strip_prefix(&plugin).ok()?;
                        Some(path.to_string_lossy().into_owned())
                    };
                    Some(found.into_iter().filter_map(within).collect())
                })
                .unwrap_or_default()
        },
    );
    Ok(Catalogue {
        manifest,
        reach: Reach::InPlace {
            root: root.to_path_buf(),
        },
        listings,
    })
}

/// Each entry's listing, from its own manifest at `commit` — a read or two
/// per entry against blobs the fetch already brought, and one of the tree.
fn mirrored_listings(
    repository: &Path,
    commit: &str,
    subpath: &MarketplaceSubpath,
    manifest: &MarketplaceManifest,
) -> Listings {
    // From the repository's root to an entry's own, as Git spells it.
    let prefix = |kind, name: &str| {
        let directory = subpath.entry_path(manifest, kind, name).ok()?;
        Some(if directory == "." {
            String::new()
        } else {
            format!("{directory}/")
        })
    };
    let tree = acquisition::mirror::paths(repository, commit).unwrap_or_default();
    Listings::of(
        manifest,
        &Kind::ALL,
        |kind, name, file| {
            let path = prefix(kind, name)? + file;
            acquisition::mirror::read_file(repository, commit, &path).ok()
        },
        |name| {
            let Some(prefix) = prefix(Kind::Plugin, name) else {
                return Vec::new();
            };
            tree.iter()
                .filter_map(|path| path.strip_prefix(&prefix).map(str::to_owned))
                .collect()
        },
    )
}

/// Where `name`'s mirror lives under `home`.
///
/// Public so acquisition can install a plugin from the same mirror a
/// listing already filled — which is the whole point of keeping one: the
/// second plugin from a marketplace costs no second connection.
pub(crate) fn mirror_dir(home: &UzeHome, name: &str) -> PathBuf {
    home.marketplace_cache_dir()
        .join(directory_name(name))
        .join(REPOSITORY_DIR)
}

/// A marketplace name is whatever its manifest declared; as a directory
/// name it must not be able to leave the cache. Two names that collapse
/// to one directory cannot corrupt each other: the entry records the
/// source it was read from, and a mismatch is a miss.
fn directory_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|character| match character {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' => character,
            _ => '_',
        })
        .collect();
    if sanitized.is_empty() {
        "_".to_owned()
    } else {
        sanitized
    }
}

/// Writes `out` whole or not at all: `write` fills a staging directory
/// beside it, which is then renamed into place. A process that finds `out`
/// already published by another, or by a materialization this one started
/// earlier, keeps that one and drops its own; an interrupted write leaves
/// only its staging directory, which [`prune_materialized`] collects.
fn publish(out: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parent = out
        .parent()
        .expect("a materialized plugin has a commit directory");
    fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
    let staging = parent.join(format!(
        "{STAGING_PREFIX}{}-{}",
        std::process::id(),
        now_unix_nanos()
    ));
    let written = write(&staging).and_then(|()| match fs::rename(&staging, out) {
        Ok(()) => Ok(()),
        Err(_) if out.exists() => Ok(()),
        Err(error) => Err(UzeError::Write {
            path: out.to_path_buf(),
            source: error,
        }),
    });
    let _ = fs::remove_dir_all(&staging);
    written
}

/// Removes what no reader can still be using: the plugins materialized
/// from a commit other than `commit`, and staging an interrupted write
/// left, once each is `cold_after` old ([`MAX_AGE`] when an entry is
/// recorded). Never `commit`'s own plugins, nor anything recent, which a
/// reader in another process may be reading.
fn prune_materialized(materialized: &Path, commit: &str, cold_after: Duration) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    let cold = |path: &Path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age >= cold_after)
    };
    let Ok(entries) = fs::read_dir(materialized) else {
        return removed;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name() == commit {
            for staged in fs::read_dir(&path).into_iter().flatten().flatten() {
                if staged
                    .file_name()
                    .to_string_lossy()
                    .starts_with(STAGING_PREFIX)
                    && cold(&staged.path())
                    && fs::remove_dir_all(staged.path()).is_ok()
                {
                    removed.push(staged.path());
                }
            }
        } else if cold(&path) && fs::remove_dir_all(&path).is_ok() {
            removed.push(path);
        }
    }
    removed
}

/// The plugins each marketplace mirror materialized, by
/// [`prune_materialized`]'s rule: the commit its entry records, or anything
/// touched within [`MAX_AGE`], stays. Each mirror is collected under its
/// own [`MirrorHold`]'s lock, waited for only as long as the background
/// pass waits; a mirror another process holds is that process's to prune,
/// as recording its entry does.
pub(crate) struct MarketplaceMirrors;

impl super::Collectable for MarketplaceMirrors {
    fn name(&self) -> &'static str {
        "marketplace mirrors"
    }

    fn roots(&self) -> &'static [&'static str] {
        &["marketplace_cache_dir"]
    }

    fn collect(&self, home: &UzeHome) -> super::Collected {
        let mut removed = Vec::new();
        for entry in fs::read_dir(home.marketplace_cache_dir())
            .into_iter()
            .flatten()
            .flatten()
        {
            let Some(commit) = fs::read(entry.path().join(META_FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Meta>(&bytes).ok())
                .and_then(|meta| meta.commit)
            else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(_held) = uze_core::persistence::FileLock::acquire(
                &home.mirror_lock_path(&directory_name(&name)),
                BACKGROUND_PATIENCE,
                Duration::from_millis(1),
            ) else {
                continue;
            };
            removed.extend(prune_materialized(
                &entry.path().join(MATERIALIZED_DIR),
                &commit,
                MAX_AGE,
            ));
        }
        super::Collected::removed(self.name(), removed)
    }
}

/// The right to fetch marketplaces in the background, held by one process
/// at a time; `None` while another holds it, which is never waited for: what
/// it fetches is recorded for every reader.
fn claim_fetch(home: &UzeHome) -> Option<uze_core::persistence::FileLock> {
    uze_core::persistence::FileLock::acquire(
        &home.fetch_lock_path(),
        Duration::ZERO,
        Duration::ZERO,
    )
    .ok()
}

/// What `name`'s mirror last resolved its declared ref to, and when.
///
/// The read half of freshness: comparing an installed package against this
/// is a JSON read, which is what keeps the answer off every listing's
/// budget. `None` when there is no entry, or one written before a mirror
/// recorded its commit — an answer UZE does not have, reported as such
/// rather than as a claim with nothing behind it.
pub(crate) struct MirroredHead {
    pub commit: String,
    pub at_unix: u64,
}

pub(crate) fn mirrored_head(home: &UzeHome, name: &str) -> Option<MirroredHead> {
    mirrored_at(home, name, None)
}

/// [`mirrored_head`] for a plugin declared at `declared_ref`: what that ref
/// named when the mirror was last fetched. A full commit id names itself.
pub(crate) fn mirrored_at(
    home: &UzeHome,
    name: &str,
    declared_ref: Option<&DeclaredRef>,
) -> Option<MirroredHead> {
    let entry = home.marketplace_cache_dir().join(directory_name(name));
    let mut meta: Meta = serde_json::from_slice(&fs::read(entry.join(META_FILE)).ok()?).ok()?;
    let commit = match declared_ref {
        None => meta.commit?,
        Some(reference) if acquisition::mirror::is_full_commit_id(reference.as_str()) => {
            reference.as_str().to_owned()
        }
        Some(reference) => meta.followed.remove(reference)?,
    };
    Some(MirroredHead {
        commit,
        at_unix: u64::try_from(meta.cached_at_unix_nanos / 1_000_000_000).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kind nobody asked for costs no read: the management screens list
    /// plugins on every refresh, and parsing every extension's manifest
    /// beside them was most of what a refresh took.
    #[test]
    fn a_listing_opens_only_the_entries_of_the_kinds_asked_for() {
        let manifest = acquisition::marketplace::parse_manifest(
            br#"{"name":"studio",
                "plugins":[{"name":"flow","source":"./plugins/flow"}],
                "extensions":[{"name":"board","source":"./extensions/board"}]}"#,
        )
        .unwrap();
        let opened = |kinds: &[Kind]| {
            let opened = std::cell::RefCell::new(Vec::new());
            Listings::of(
                &manifest,
                kinds,
                |_, name, _| {
                    opened.borrow_mut().push(name.to_owned());
                    None
                },
                |_| Vec::new(),
            );
            opened.into_inner()
        };
        assert!(opened(&[]).is_empty());
        assert_eq!(opened(&[Kind::Plugin]), ["flow"]);
        assert_eq!(opened(&[Kind::Extension]), ["board"]);
    }

    fn marketplace_at(root: &Path, name: &str, plugins: &[&str]) {
        fs::create_dir_all(root).unwrap();
        let entries: Vec<serde_json::Value> = plugins
            .iter()
            .map(|plugin| {
                fs::create_dir_all(root.join("plugins").join(plugin)).unwrap();
                fs::write(
                    root.join("plugins").join(plugin).join("plugin.json"),
                    format!(r#"{{"name":"{plugin}","description":"{plugin} itself"}}"#),
                )
                .unwrap();
                serde_json::json!({ "name": plugin, "source": format!("./plugins/{plugin}") })
            })
            .collect();
        fs::write(
            root.join(MARKETPLACE_MANIFEST_NAME),
            serde_json::json!({ "name": name, "plugins": entries }).to_string(),
        )
        .unwrap();
    }

    /// A marketplace that is a real repository, which is what one is.
    /// The `Repository` is returned because dropping it releases the
    /// isolated Git configuration the fixture runs under.
    fn marketplace_repository(
        label: &str,
        name: &str,
        plugins: &[&str],
    ) -> (uze_testkit::git::Repository, PackageSource) {
        let repository = uze_testkit::git::Repository::empty(label);
        marketplace_at(repository.root(), name, plugins);
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "marketplace"]);
        let source = PackageSource::Git {
            url: repository.root().to_string_lossy().into_owned(),
            reference: None,
            subdirectory: None,
        };
        (repository, source)
    }

    fn git_source(url: &str) -> PackageSource {
        PackageSource::Git {
            url: url.to_owned(),
            reference: None,
            subdirectory: None,
        }
    }

    #[test]
    fn a_mirrored_catalogue_answers_without_the_source_being_reachable() {
        let root = uze_testkit::temp::scratch("catalogue-mirrored");
        let (repository, source) =
            marketplace_repository("cat-mirrored", "remote", &["flow", "review"]);
        let home = UzeHome::at(root.join("uze"));

        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        fs::remove_dir_all(repository.root()).unwrap();

        let fresh = MarketplaceCatalogues::new(&home);
        let catalogue = fresh.read("remote", &source).unwrap();
        assert_eq!(catalogue.manifest.plugins.len(), 2);
        assert!(
            matches!(catalogue.reach, Reach::Mirrored { .. }),
            "the entry is answered from its mirror, at a recorded commit"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// The listing is the plugins' own manifests at the catalogue's
    /// revision, recorded with it: answered with the repository gone.
    #[test]
    fn a_mirrored_catalogue_lists_from_each_plugin_manifest() {
        let root = uze_testkit::temp::scratch("catalogue-listings");
        let (repository, source) =
            marketplace_repository("cat-listings", "remote", &["flow", "review"]);
        let home = UzeHome::at(root.join("uze"));

        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        fs::remove_dir_all(repository.root()).unwrap();

        let catalogue = MarketplaceCatalogues::new(&home)
            .read("remote", &source)
            .unwrap();
        assert_eq!(
            catalogue.listings.plugins["flow"].description.as_deref(),
            Some("flow itself")
        );
        assert_eq!(
            catalogue.listings.plugins["review"].description.as_deref(),
            Some("review itself")
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// A catalogue says what an extension is before anyone installs it:
    /// from its manifest at the mirrored revision, and from the working
    /// tree of a marketplace read in place. One whose manifest cannot be
    /// read is offered all the same.
    #[test]
    fn a_catalogue_lists_an_extension_from_its_own_manifest() {
        let root = uze_testkit::temp::scratch("catalogue-extensions");
        let repository = uze_testkit::git::Repository::empty("cat-extensions");
        let market = repository.root();
        for (name, manifest) in [
            (
                "board",
                "protocol 1\nid \"board\"\nname \"Board\"\ndescription \"Plans\"\n",
            ),
            ("broken", "protocol {"),
        ] {
            let dir = market.join("extensions").join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("extension.kdl"), manifest).unwrap();
        }
        fs::write(
            market.join(MARKETPLACE_MANIFEST_NAME),
            r#"{"name":"remote","extensions":[
                {"name":"board","source":"./extensions/board"},
                {"name":"broken","source":"./extensions/broken"}]}"#,
        )
        .unwrap();
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "marketplace"]);
        let source = git_source(&market.to_string_lossy());
        let home = UzeHome::at(root.join("uze"));

        let (_, mirrored) = MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        for catalogue in [mirrored, read_in_place(market).unwrap()] {
            assert_eq!(catalogue.manifest.extensions.len(), 2);
            assert_eq!(catalogue.listings.extensions["board"].description, "Plans");
            assert!(!catalogue.listings.extensions.contains_key("broken"));
        }
        fs::remove_dir_all(&root).unwrap();
    }

    /// An entry an older build wrote has no listings; they are read on the
    /// next read and written back, since this is cache.
    #[test]
    fn an_entry_without_listings_is_filled_on_its_next_read() {
        let root = uze_testkit::temp::scratch("catalogue-fill");
        let (_repository, source) = marketplace_repository("cat-fill", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();

        let entry = home.marketplace_cache_dir().join("remote");
        let mut meta: Meta =
            serde_json::from_slice(&fs::read(entry.join(META_FILE)).unwrap()).unwrap();
        meta.listed = None;
        fs::write(entry.join(META_FILE), serde_json::to_vec(&meta).unwrap()).unwrap();

        let catalogue = MarketplaceCatalogues::new(&home)
            .read("remote", &source)
            .unwrap();
        assert_eq!(
            catalogue.listings.plugins["flow"].description.as_deref(),
            Some("flow itself")
        );
        let written: Meta =
            serde_json::from_slice(&fs::read(entry.join(META_FILE)).unwrap()).unwrap();
        assert!(written.listed.is_some(), "and recorded for the next read");
        fs::remove_dir_all(&root).unwrap();
    }

    /// A linked or local marketplace is read where it is, so editing a
    /// plugin's manifest is what the next listing shows.
    #[test]
    fn editing_a_local_plugin_manifest_changes_its_listing() {
        let root = uze_testkit::temp::scratch("catalogue-local-listing");
        marketplace_at(&root, "local", &["flow", "broken"]);
        fs::write(
            root.join("plugins/flow/plugin.json"),
            r#"{"name":"flow","description":"Rewritten","keywords":["a"]}"#,
        )
        .unwrap();
        fs::write(root.join("plugins/broken/plugin.json"), "not json").unwrap();

        let catalogue = read_in_place(&root).unwrap();
        assert_eq!(
            catalogue.listings.plugins["flow"].description.as_deref(),
            Some("Rewritten")
        );
        assert_eq!(catalogue.listings.plugins["flow"].keywords, ["a"]);
        assert_eq!(
            catalogue.listings.plugins["broken"],
            PluginListing::default(),
            "a broken manifest lists its plugin without a description"
        );
        assert_eq!(catalogue.manifest.plugins.len(), 2, "and drops no plugin");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn nothing_is_materialized_until_a_plugin_is_asked_about() {
        let root = uze_testkit::temp::scratch("catalogue-lazy");
        let (_repository, source) =
            marketplace_repository("cat-lazy", "remote", &["flow", "review"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        let (_, catalogue) = cache.adopt(&source).unwrap();

        let entry = home.marketplace_cache_dir().join("remote");
        assert!(
            !entry.join(MATERIALIZED_DIR).exists(),
            "listing a marketplace writes no plugin out"
        );
        assert!(
            !entry
                .join(REPOSITORY_DIR)
                .join(MARKETPLACE_MANIFEST_NAME)
                .exists(),
            "the mirror has no working tree"
        );

        let flow = catalogue.entry_root(Kind::Plugin, "flow").unwrap();
        assert!(flow.join("plugin.json").is_file());
        let Reach::Mirrored { commit, .. } = &catalogue.reach else {
            panic!("a Git marketplace is mirrored");
        };
        let at_commit = entry.join(MATERIALIZED_DIR).join(commit);
        assert!(at_commit.join("flow").is_dir(), "{}", flow.display());
        assert!(
            !at_commit.join("review").exists(),
            "only the plugin asked about is written out"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_entry_read_from_another_source_is_a_miss() {
        let root = uze_testkit::temp::scratch("catalogue-other-source");
        let (_repository, source) = marketplace_repository("cat-other", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();

        let fresh = MarketplaceCatalogues::new(&home);
        let other = git_source("ssh://elsewhere.invalid/remote.git");
        assert!(
            fresh.read("remote", &other).is_err(),
            "a different source under the same name must not be answered from this entry"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_expired_entry_still_answers_when_the_refill_fails() {
        let root = uze_testkit::temp::scratch("catalogue-expired");
        let (repository, source) = marketplace_repository("cat-expired", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();

        // Age the entry past its window, then take the source away.
        let entry = home.marketplace_cache_dir().join("remote");
        let mut meta: Meta =
            serde_json::from_slice(&fs::read(entry.join(META_FILE)).unwrap()).unwrap();
        meta.cached_at_unix_nanos = 0;
        fs::write(
            entry.join(META_FILE),
            serde_json::to_vec_pretty(&meta).unwrap(),
        )
        .unwrap();
        fs::remove_dir_all(repository.root()).unwrap();

        let fresh = MarketplaceCatalogues::new(&home);
        let catalogue = fresh.read("remote", &source).unwrap();
        assert_eq!(
            catalogue.manifest.plugins.len(),
            1,
            "an expired entry answers rather than nothing when the refill fails"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_local_marketplace_is_read_where_it_is() {
        let root = uze_testkit::temp::scratch("catalogue-local");
        let source_dir = root.join("local");
        marketplace_at(&source_dir, "local", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);

        let catalogue = cache
            .read(
                "local",
                &PackageSource::Local {
                    path: source_dir.clone(),
                },
            )
            .unwrap();

        match &catalogue.reach {
            Reach::InPlace { root } => assert_eq!(root, &source_dir),
            other => panic!("a local marketplace is read in place, got {other:?}"),
        }
        assert!(
            !home.marketplace_cache_dir().join("local").exists(),
            "a local source leaves no cache entry"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn invalidating_drops_both_tiers() {
        let root = uze_testkit::temp::scratch("catalogue-invalidate");
        let (repository, source) = marketplace_repository("cat-invalidate", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        cache.adopt(&source).unwrap();

        cache.invalidate("remote");

        assert!(!home.marketplace_cache_dir().join("remote").exists());
        fs::remove_dir_all(repository.root()).unwrap();
        assert!(
            cache.read("remote", &source).is_err(),
            "the memo went with it"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// A materialization interrupted part-way leaves only its staging
    /// directory: the plugin is published whole or not at all, so what was
    /// left behind never reads as done, and the next ask writes it again.
    #[test]
    fn a_materialization_that_was_interrupted_is_done_again() {
        let root = uze_testkit::temp::scratch("catalogue-interrupted");
        let (_repository, source) = marketplace_repository("cat-interrupted", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let (_, catalogue) = MarketplaceCatalogues::new(&home).adopt(&source).unwrap();

        // What an interrupted run leaves behind.
        let Reach::Mirrored { commit, .. } = &catalogue.reach else {
            panic!("a Git marketplace is mirrored");
        };
        let abandoned = home
            .marketplace_cache_dir()
            .join("remote")
            .join(MATERIALIZED_DIR)
            .join(commit)
            .join(format!("{STAGING_PREFIX}1-1"));
        fs::create_dir_all(abandoned.join("plugins/flow")).unwrap();

        let resolved = catalogue.entry_root(Kind::Plugin, "flow").unwrap();

        assert!(
            resolved.join("plugin.json").is_file(),
            "the plugin is materialized again rather than left unresolvable"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// Selecting a plugin must answer from what is on this disk. Reaching
    /// a remote there put an SSH round trip inside a click, and a second
    /// click during it cancelled the first part-way.
    #[test]
    fn reading_as_it_stands_answers_an_expired_entry_without_the_source() {
        let root = uze_testkit::temp::scratch("catalogue-as-it-stands");
        let (repository, source) = marketplace_repository("cat-stands", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();

        // Past its window, and the source gone.
        let entry = home.marketplace_cache_dir().join("remote");
        let mut meta: Meta =
            serde_json::from_slice(&fs::read(entry.join(META_FILE)).unwrap()).unwrap();
        meta.cached_at_unix_nanos = 0;
        fs::write(
            entry.join(META_FILE),
            serde_json::to_vec_pretty(&meta).unwrap(),
        )
        .unwrap();
        fs::remove_dir_all(repository.root()).unwrap();

        let fresh = MarketplaceCatalogues::new(&home);
        let catalogue = fresh.read_as_it_stands("remote", &source).unwrap();

        assert_eq!(catalogue.manifest.plugins.len(), 1);
        assert!(
            fresh.read_as_it_stands("remote", &source).is_ok(),
            "and it never tries to refill, however old the entry is"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_name_cannot_leave_the_cache_directory() {
        assert_eq!(directory_name("../../etc"), "______etc");
        assert_eq!(directory_name("a/b"), "a_b");
        assert_eq!(directory_name(""), "_");
    }

    /// A writer of a marketplace's mirror holds it against every other,
    /// in this process or another: a second fetch into one bare
    /// repository fights the first over its refs and its `origin`.
    #[test]
    fn a_mirror_another_writer_holds_is_waited_for_not_shared() {
        let root = uze_testkit::temp::scratch("catalogue-held");
        let (_repository, source) = marketplace_repository("cat-held", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        cache.adopt(&source).unwrap();

        let held = cache.hold("remote").unwrap();
        assert!(matches!(
            cache.refresh_within("remote", &source, Duration::from_millis(10)),
            Err(UzeError::MutationInProgress { .. })
        ));
        drop(held);
        cache
            .refresh_within("remote", &source, Duration::from_millis(10))
            .unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    /// Recording a newer commit leaves what was materialized from the
    /// last one where it is, since a reader in another process may be
    /// reading it, and collects it only once it has gone cold.
    #[test]
    fn a_newer_commit_leaves_the_last_ones_plugins_until_they_are_cold() {
        let root = uze_testkit::temp::scratch("catalogue-commits");
        let (repository, source) = marketplace_repository("cat-commits", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        let (_, first) = cache.adopt(&source).unwrap();
        let read_before = first.entry_root(Kind::Plugin, "flow").unwrap();

        repository.git(&["commit", "--allow-empty", "-m", "second"]);
        let second = cache.refresh("remote", &source).unwrap();
        assert!(
            read_before.join("plugin.json").is_file(),
            "what a reader holds is still there"
        );
        assert!(
            second
                .entry_root(Kind::Plugin, "flow")
                .unwrap()
                .join("plugin.json")
                .is_file()
        );

        let (
            Reach::Mirrored { commit: old, .. },
            Reach::Mirrored {
                commit: current, ..
            },
        ) = (&first.reach, &second.reach)
        else {
            panic!("a Git marketplace is mirrored");
        };
        let materialized = home
            .marketplace_cache_dir()
            .join("remote")
            .join(MATERIALIZED_DIR);
        prune_materialized(&materialized, current, Duration::ZERO);
        assert!(
            !materialized.join(old).exists(),
            "a cold commit's plugins are collected"
        );
        assert!(
            materialized.join(current).join("flow").is_dir(),
            "the recorded commit's never are"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    fn age_entry(home: &UzeHome, name: &str, by: Duration) {
        let entry = home.marketplace_cache_dir().join(name);
        let mut meta: Meta =
            serde_json::from_slice(&fs::read(entry.join(META_FILE)).unwrap()).unwrap();
        meta.cached_at_unix_nanos = now_unix_nanos() - by.as_nanos();
        fs::write(entry.join(META_FILE), serde_json::to_vec(&meta).unwrap()).unwrap();
    }

    /// The background pass fetches a mirrored marketplace once its entry
    /// is older than the catalogue's hour, and leaves a younger one and a
    /// linked one alone.
    #[test]
    fn the_background_pass_fetches_only_what_has_gone_stale() {
        let root = uze_testkit::temp::scratch("catalogue-refresh-stale");
        // Committed without a `Repository`, which allows one at a time.
        let committed = |label: &str, name: &str| {
            let at = root.join(label);
            marketplace_at(&at, name, &["a"]);
            uze_testkit::git::commit_everything_in(&at);
            git_source(&at.to_string_lossy())
        };
        let fresh = committed("fresh-source", "fresh");
        let stale = committed("stale-source", "stale");
        let linked = committed("linked-source", "linked");
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        for source in [&fresh, &stale, &linked] {
            let (name, _) = cache.adopt(source).unwrap();
            uze_core::state::marketplace_add(&home, &name, source.clone()).unwrap();
        }
        uze_core::state::marketplace_link(
            &home,
            "linked",
            &root.join("linked-source"),
            std::collections::BTreeMap::new(),
        )
        .unwrap();
        age_entry(&home, "fresh", Duration::from_secs(30 * 60));
        age_entry(&home, "stale", Duration::from_secs(2 * 60 * 60));
        age_entry(&home, "linked", Duration::from_secs(2 * 60 * 60));

        assert_eq!(cache.refresh_stale(&home), ["stale"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// Forgetting a listing drops what the entry says and keeps the mirror
    /// a pinned commit is put back from.
    #[test]
    fn forgetting_a_listing_keeps_the_mirror() {
        let root = uze_testkit::temp::scratch("catalogue-forget-listing");
        let (_repository, source) = marketplace_repository("cat-forget", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let cache = MarketplaceCatalogues::new(&home);
        cache.adopt(&source).unwrap();
        let entry = home.marketplace_cache_dir().join("remote");

        cache.forget_listing("remote");
        assert!(!entry.join(META_FILE).exists(), "the listing went");
        assert!(entry.join(REPOSITORY_DIR).is_dir(), "the mirror stayed");
        fs::remove_dir_all(&root).unwrap();
    }

    /// A Git source naming the directory its catalogue sits in is read
    /// there.
    #[test]
    fn a_catalogue_in_a_subdirectory_is_read_there() {
        let root = uze_testkit::temp::scratch("catalogue-subpath");
        let repository = uze_testkit::git::Repository::empty("cat-subpath");
        marketplace_at(&repository.root().join("catalogue"), "nested", &["flow"]);
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-m", "marketplace"]);
        let source = PackageSource::Git {
            url: repository.root().to_string_lossy().into_owned(),
            reference: None,
            subdirectory: Some(PathBuf::from("catalogue")),
        };
        let home = UzeHome::at(root.join("uze"));
        let (name, catalogue) = MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        assert_eq!(name, "nested");
        assert_eq!(catalogue.manifest.plugins.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A plugin another writer published first is kept, and this writer's
    /// copy dropped, rather than the publish failing.
    #[test]
    fn a_plugin_published_first_by_another_writer_is_kept() {
        let root = uze_testkit::temp::scratch("catalogue-publish-race");
        let out = root.join("commit").join("flow");
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("plugin.json"), "theirs").unwrap();

        publish(&out, |staging| {
            fs::create_dir_all(staging).unwrap();
            fs::write(staging.join("plugin.json"), "ours").unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(out.join("plugin.json")).unwrap(),
            "theirs"
        );
        let leftovers: Vec<_> = fs::read_dir(root.join("commit"))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(leftovers, ["flow"], "no staging is left behind");
        fs::remove_dir_all(&root).unwrap();
    }

    /// The head a mirror resolved is dated when it was recorded, in
    /// seconds since the epoch.
    #[test]
    fn a_mirrored_head_is_dated_when_it_was_recorded() {
        let root = uze_testkit::temp::scratch("catalogue-mirrored-head");
        let (repository, source) = marketplace_repository("cat-head", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        let before = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        let head = mirrored_head(&home, "remote").expect("recorded");
        assert_eq!(head.commit, repository.head());
        assert!(
            head.at_unix >= before && head.at_unix <= before + 3600,
            "{} against {before}",
            head.at_unix
        );
        fs::remove_dir_all(&root).unwrap();
    }

    // Ageing a directory needs a handle on it, which std opens on Unix and
    // not on Windows, where a directory needs a flag std does not set.
    #[cfg(unix)]
    #[test]
    fn the_mirrors_collector_takes_a_cold_commits_plugins() {
        let root = uze_testkit::temp::scratch("catalogue-mirrors-collect");
        let (_repository, source) = marketplace_repository("cat-collect", "remote", &["flow"]);
        let home = UzeHome::at(root.join("uze"));
        MarketplaceCatalogues::new(&home).adopt(&source).unwrap();
        let old = home
            .marketplace_cache_dir()
            .join("remote")
            .join(MATERIALIZED_DIR)
            .join("0000000000000000000000000000000000000000");
        fs::create_dir_all(old.join("flow")).unwrap();
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        fs::File::open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();

        let collected = crate::application::Collectable::collect(&MarketplaceMirrors, &home);
        assert_eq!(
            collected.collector,
            crate::application::Collectable::name(&MarketplaceMirrors)
        );
        assert_eq!(collected.removed, std::slice::from_ref(&old));
        assert!(!old.exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
