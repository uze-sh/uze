//! Official default marketplace — a snapshot of this repository's own
//! `marketplace.json`, `plugins/**` and `extensions/**`, compiled into the binary so a fresh
//! install has something to seed without a network fetch or a running
//! registry.
//!
//! The embedded snapshot represents **a marketplace**, not a plugin: this
//! module extracts the whole snapshot and resolves a plugin name against
//! its `marketplace.json` exactly the way a Git or local marketplace root
//! would (`uze_core::acquisition::marketplace`), so adding a plugin to the
//! marketplace never touches this file. `plugins/uze` is not privileged —
//! it is simply the one entry [`DEFAULT_PLUGIN_IDS`] names as installed by
//! default, which is product policy, not a marketplace fact.
//!
//! Every default plugin goes through the exact same lifecycle a normal
//! `uze add` uses (`Plugins::install_materialized`) — Store, Engine,
//! Router and every `IntegrationPort` never learn a plugin's bytes came
//! from the binary rather than disk or Git.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use uze_core::{
    MaterializedPackage, PackageSource, Provenance, ResolvedSource, Result, UzeError,
    acquisition::{
        self,
        marketplace::{self, Kind},
    },
};

use crate::application::marketplace_catalogue::Listings;

include!(concat!(env!("OUT_DIR"), "/embedded_marketplace.rs"));

/// Ids of the plugins installed by default on a fresh `UZE_HOME`. This is
/// product policy over what the official marketplace *offers*, not the
/// marketplace itself — it names plugins, nothing else. A future
/// marketplace entry the policy doesn't list stays available but
/// uninstalled.
pub const DEFAULT_PLUGIN_IDS: &[&str] = uze_core::manifest::BUNDLED_PLUGINS;

/// Materializes the entry `name` from the embedded official marketplace
/// snapshot: extracts the whole snapshot into a fresh scratch directory and
/// resolves the entry against the snapshot's `marketplace.json` the same
/// way any marketplace root would. `Err(NotInCatalogue)` if the snapshot's
/// manifest lists no such entry of that kind.
pub fn materialize(kind: Kind, name: &str) -> Result<MaterializedPackage> {
    let manifest = embedded_manifest()?;
    let provenance = || Provenance {
        requested: PackageSource::Embedded {
            id: name.to_owned(),
        },
        resolved: ResolvedSource::Embedded {
            id: name.to_owned(),
        },
        declared_ref: None,
    };
    let root = extract_embedded_snapshot()?;
    let mut materialized = MaterializedPackage::owned(root.clone(), provenance());
    let entry_root = marketplace::resolve_entry_source(&manifest, kind, name, &root)?;
    materialized.retarget(entry_root, provenance());
    Ok(materialized)
}

/// Whether the embedded marketplace currently carries different content for
/// the entry `name` than what's installed at `stored_root`. Pure read: the
/// embedded side is read straight from the binary, and nothing is written.
/// Generic over its content — compares the resolved directory tree
/// file-for-file, not a fixed list of known filenames — so it needs no
/// per-entry knowledge either.
///
/// Runs on every maintenance pass, so a file is read only when its length
/// already matches, and the first difference is the answer.
pub fn has_update(kind: Kind, name: &str, stored_root: &Path) -> Result<bool> {
    let current = embedded_entry_files(&embedded_manifest()?, kind, name)?;
    let stored = stored_files(stored_root)?;
    if current.len() != stored.len() {
        return Ok(true);
    }
    for (relative, path) in &stored {
        let Some(bytes) = current.get(relative) else {
            return Ok(true);
        };
        let length = fs::metadata(path).map_err(UzeError::read(path))?.len();
        if length != bytes.len() as u64 || fs::read(path).map_err(UzeError::read(path))? != *bytes {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The snapshot's files under the entry `name`, keyed by their path
/// relative to its root — read straight from the
/// binary. Extracting the snapshot to disk to answer this was several
/// directory writes per screen, for a comparison that needs no directory.
fn embedded_entry_files(
    manifest: &marketplace::MarketplaceManifest,
    kind: Kind,
    name: &str,
) -> Result<BTreeMap<PathBuf, &'static [u8]>> {
    let prefix = contained_relative_path(&manifest.entry(kind, name)?.source)?;
    Ok(EMBEDDED_MARKETPLACE_FILES
        .iter()
        .filter_map(|(relative, bytes)| {
            Path::new(relative)
                .strip_prefix(&prefix)
                .ok()
                .map(|within| (within.to_path_buf(), *bytes))
        })
        .collect())
}

/// A manifest `source` as a path inside the snapshot: `./plugins/uze` is
/// `plugins/uze`, and anything that would climb out of the snapshot is
/// refused — the same containment `resolve_entry_source` holds a
/// marketplace directory to, for a root that is never on disk.
fn contained_relative_path(source: &str) -> Result<PathBuf> {
    let mut contained = PathBuf::new();
    for component in Path::new(source).components() {
        match component {
            std::path::Component::Normal(part) => contained.push(part),
            std::path::Component::CurDir => {}
            _ => {
                return Err(UzeError::UnsafePathReference {
                    path: PathBuf::from(format!(
                        "embedded:{}",
                        uze_core::manifest::BUILT_IN_MARKETPLACE
                    )),
                    reference: source.to_owned(),
                });
            }
        }
    }
    Ok(contained)
}

/// The snapshot's own `marketplace.json`, parsed from the binary.
fn embedded_manifest() -> Result<marketplace::MarketplaceManifest> {
    let bytes = EMBEDDED_MARKETPLACE_FILES
        .iter()
        .find(|(relative, _)| {
            Path::new(relative) == Path::new(uze_core::anchor::MARKETPLACE_MANIFEST_NAME)
        })
        .map(|(_, bytes)| *bytes)
        .ok_or_else(|| {
            UzeError::MissingManifest(PathBuf::from(uze_core::anchor::MARKETPLACE_MANIFEST_NAME))
        })?;
    marketplace::parse_manifest(bytes)
}

/// The official embedded marketplace as it describes itself — a pure,
/// read-only parse of its `marketplace.json`. This is the one place
/// `uze-application` reads `marketplace.json` structure directly; the
/// Application facade turns this into product-facing read models, and
/// nothing below `uze-core::acquisition` ever sees it.
pub struct OfficialCatalog {
    pub manifest: marketplace::MarketplaceManifest,
    pub listings: Listings,
}

impl OfficialCatalog {
    /// Where a reader goes to see this marketplace for themselves
    /// (`owner.url`). `None` when the manifest names no owner: the
    /// embedded snapshot has no source URL of its own to fall back on.
    pub fn homepage(&self) -> Option<String> {
        self.manifest
            .owner
            .as_ref()
            .and_then(|owner| owner.url.clone())
    }
}

/// The embedded marketplace, with the listings of `kinds` alone: the rest
/// would be parsed on every read for nobody.
pub fn entries(kinds: &[Kind]) -> Result<OfficialCatalog> {
    let manifest = embedded_manifest()?;
    let listings = Listings::of(
        &manifest,
        kinds,
        |kind, name, file| {
            let directory =
                contained_relative_path(&manifest.entry(kind, name).ok()?.source).ok()?;
            embedded_file(&directory.join(file)).map(<[u8]>::to_vec)
        },
        |name| {
            embedded_entry_files(&manifest, Kind::Plugin, name)
                .unwrap_or_default()
                .into_keys()
                .map(|path| path.to_string_lossy().into_owned())
                .collect()
        },
    );
    Ok(OfficialCatalog { manifest, listings })
}

/// One file of the snapshot, by its path relative to the marketplace root.
fn embedded_file(relative: &Path) -> Option<&'static [u8]> {
    EMBEDDED_MARKETPLACE_FILES
        .iter()
        .find(|(path, _)| Path::new(path) == relative)
        .map(|(_, bytes)| *bytes)
}

/// Extracts the snapshot into a directory only this user can enter, made
/// by this call: what is extracted here is installed as a plugin next, so
/// a directory another account created first under the same name, or a
/// file it placed there, would be bytes UZE installs as its own.
fn extract_embedded_snapshot() -> Result<PathBuf> {
    let scratch = acquisition::scratch_directory()?;
    for (relative, bytes) in EMBEDDED_MARKETPLACE_FILES {
        let destination = scratch.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
        }
        let mut file =
            uze_platform::fs::private_file(fs::OpenOptions::new().write(true).create_new(true))
                .open(&destination)
                .map_err(UzeError::write(&destination))?;
        std::io::Write::write_all(&mut file, bytes).map_err(UzeError::write(&destination))?;
        // A script is committed runnable and the embedding keeps no mode:
        // the one it had is told by its first line.
        if bytes.starts_with(b"#!") {
            uze_platform::executable::make_runnable(&destination)
                .map_err(UzeError::write(&destination))?;
        }
    }
    Ok(scratch)
}

/// Every file under `root`, keyed by its path relative to it.
fn stored_files(root: &Path) -> Result<BTreeMap<PathBuf, PathBuf>> {
    let mut out = BTreeMap::new();
    collect_files_into(root, root, &mut out)?;
    Ok(out)
}

fn collect_files_into(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<PathBuf, PathBuf>,
) -> Result<()> {
    let entries = fs::read_dir(current).map_err(UzeError::read(current))?;
    for entry in entries {
        let entry = entry.map_err(UzeError::read(current))?;
        let path = entry.path();
        // The entry's own type, never what a link leads to: a link back up
        // the tree would otherwise be walked until the path gives out.
        if entry.file_type().map_err(UzeError::read(&path))?.is_dir() {
            collect_files_into(root, &path, out)?;
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("walked path is under root")
                .to_path_buf();
            out.insert(relative, path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is extracted is installed as a plugin next, so it lands in a
    /// directory this call made and only this user can enter, in files
    /// only this user can read.
    // Unix file modes, which Windows does not keep.
    #[cfg(unix)]
    #[test]
    fn the_snapshot_is_extracted_where_only_this_user_reaches() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let root = extract_embedded_snapshot().unwrap();
        assert_eq!(mode(&root), 0o700);
        let (relative, _) = EMBEDDED_MARKETPLACE_FILES[0];
        assert_eq!(mode(&root.join(relative)) & 0o077, 0);
        fs::remove_dir_all(root).unwrap();
    }

    /// A stored copy equal to the snapshot has no update; one file
    /// rewritten in place, its length unchanged, is one.
    #[test]
    fn a_file_changed_at_the_same_length_is_an_update() {
        let id = DEFAULT_PLUGIN_IDS[0];
        let materialized = materialize(Kind::Plugin, id).unwrap();
        let stored = uze_testkit::temp::scratch("bootstrap-has-update");
        uze_testkit::fixtures::copy_tree(materialized.root(), &stored);
        assert!(!has_update(Kind::Plugin, id, &stored).unwrap());

        let (_, file) = stored_files(&stored)
            .unwrap()
            .into_iter()
            .find(|(_, path)| fs::metadata(path).is_ok_and(|meta| meta.len() > 0))
            .expect("the plugin carries a file with something in it");
        let mut bytes = fs::read(&file).unwrap();
        bytes[0] = bytes[0].wrapping_add(1);
        fs::write(&file, &bytes).unwrap();
        assert!(has_update(Kind::Plugin, id, &stored).unwrap());
        let _ = fs::remove_dir_all(stored);
    }

    /// The official marketplace is the reference every author is pointed
    /// at, so it is held to its own check with nothing left to say: no
    /// finding, no warning — a describing field drifting back onto its
    /// entry fails here — and a valid Agent Plugins 1.0 plugin.
    #[test]
    fn the_official_marketplace_checks_clean_with_nothing_to_warn() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let report = uze_core::authoring::check_marketplace(&root).unwrap();

        assert!(report.findings.is_empty(), "{:?}", report.findings);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert!(
            report
                .agent_plugins
                .as_ref()
                .is_some_and(|standard| standard.conformant),
            "{:?}",
            report.agent_plugins
        );
    }

    /// What the official listing shows is the plugin's own `plugin.json`,
    /// read from the snapshot the binary carries.
    #[test]
    fn the_official_listing_is_read_from_the_embedded_plugin_manifest() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../../plugins/uze/plugin.json")).unwrap();
        let listing = &entries(&[Kind::Plugin]).unwrap().listings.plugins["uze"];

        assert_eq!(
            listing.description.as_deref(),
            manifest["description"].as_str()
        );
        assert!(!listing.keywords.is_empty());
    }

    #[test]
    fn the_official_uze_plugin_resolves_from_the_embedded_snapshot() {
        let materialized = materialize(Kind::Plugin, "uze").unwrap();
        assert!(materialized.root().join("plugin.json").is_file());
        assert!(materialized.root().join("skills/init/SKILL.md").is_file());
        assert!(
            materialized
                .root()
                .join("skills/worktree/SKILL.md")
                .is_file()
        );
        assert!(
            materialized
                .root()
                .join("skills/architect/SKILL.md")
                .is_file()
        );
    }

    /// A skill that runs `uze` is read by a harness that keeps it after UZE
    /// is uninstalled, so it says first that it does not apply without it.
    #[test]
    fn every_bundled_skill_that_runs_uze_says_it_needs_uze_first() {
        let materialized = materialize(Kind::Plugin, "uze").unwrap();
        let skills = materialized.root().join("skills");
        for entry in fs::read_dir(&skills).unwrap().flatten() {
            let text = fs::read_to_string(entry.path().join("SKILL.md")).unwrap();
            if !text.contains("`uze ") {
                continue;
            }
            let body = text
                .splitn(3, "---\n")
                .nth(2)
                .unwrap_or_default()
                .trim_start();
            assert!(
                body.lines()
                    .next()
                    .is_some_and(|line| line.contains("`uze` is not on `PATH`")),
                "{} opens without saying it needs `uze`",
                entry.path().display()
            );
        }
    }

    /// The rules engine is a real file of the bundled package, and stays
    /// runnable once extracted from the snapshot the binary carries.
    #[test]
    fn the_rules_engine_ships_runnable_in_the_bundled_package() {
        let materialized = materialize(Kind::Plugin, "uze").unwrap();
        let engine = materialized.root().join("engine/rules");
        assert!(engine.is_file());
        assert!(uze_platform::executable::is_marked_runnable(&engine));
    }

    /// A catalogue entry with no bytes behind it is listed and cannot be
    /// installed, on a machine whose only source is this binary.
    #[test]
    fn every_entry_of_the_official_marketplace_has_its_bytes_in_the_binary() {
        let manifest = embedded_manifest().unwrap();
        for kind in Kind::ALL {
            for entry in manifest.entries(kind) {
                let files = embedded_entry_files(&manifest, kind, &entry.name).unwrap();
                let own = match kind {
                    Kind::Plugin => "plugin.json",
                    Kind::Extension => uze_core::capability::extension::MANIFEST_FILE,
                };
                assert!(
                    files.contains_key(Path::new(own)),
                    "{} ships listed in {}[] and with no {own}",
                    entry.name,
                    kind.list()
                );
            }
        }
    }

    #[test]
    fn an_unknown_plugin_name_is_an_error_not_a_silent_empty_result() {
        assert!(materialize(Kind::Plugin, "does-not-exist").is_err());
    }

    #[test]
    fn a_fresh_materialization_reports_no_update_against_itself() {
        let materialized = materialize(Kind::Plugin, "uze").unwrap();
        assert!(!has_update(Kind::Plugin, "uze", materialized.root()).unwrap());
    }

    #[test]
    fn a_stored_copy_with_different_content_reports_an_update() {
        let root = uze_testkit::temp::scratch("bootstrap-drift");
        let materialized = materialize(Kind::Plugin, "uze").unwrap();
        uze_testkit::fixtures::copy_tree(materialized.root(), &root);
        fs::write(root.join("plugin.json"), "{}").unwrap();
        assert!(has_update(Kind::Plugin, "uze", &root).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}
