//! `marketplace.json` — the contract a marketplace root answers "what is
//! offered here, of which kind, and where" with.
//!
//! Reading a manifest and resolving an entry's name against a directory is
//! a pure, deterministic, offline primitive, and has no opinion on how that
//! directory got there. Nothing here names a specific plugin; adding one to
//! `marketplace.json` and its directory under the root is the entire
//! integration surface.
//!
//! # A marketplace is a Git repository
//!
//! [`repository_of`] is the one thing in this module that is not pure, and
//! it is here because it states what a marketplace *is*: a Git repository,
//! whether it is a URL or a directory on this machine. Not because Git is
//! how the bytes travel — a plain directory would do that — but because a
//! commit is the only thing that answers the two questions a distribution
//! layer exists to answer: *are these the same bytes I installed?* and *is
//! there something newer?* A directory answers neither; the best it can do
//! is a timestamp, which says when UZE last looked rather than whether
//! anything changed.
//!
//! A local checkout is therefore not a lesser kind of marketplace. It is
//! the same kind, read from a clone that happens to be on this disk, and
//! it pins exactly as well.

use crate::path::Canonical as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{
    acquisition::PackageSource,
    error::{Result, UzeError},
};

/// Where a marketplace is read from, and what it is called elsewhere.
///
/// The two differ for a local clone: `fetch` is the directory on this
/// machine, and `identity` is the URL another machine resolves the same
/// repository by. A package records the identity — a path only this machine
/// has is not something a project can be reproduced from — while the
/// machine that has the clone keeps reading it locally.
///
/// `subpath` is where the catalogue sits inside that repository. It is
/// beside the identity rather than in it: two marketplaces in one
/// repository are one repository read at two directories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketplaceRepository {
    pub fetch: String,
    pub identity: String,
    pub subpath: MarketplaceSubpath,
}

impl MarketplaceRepository {
    /// What stands for the marketplace built into UZE, which is in no
    /// repository: its reserved name.
    pub fn built_in() -> Self {
        let name = crate::manifest::BUILT_IN_MARKETPLACE.to_owned();
        Self {
            fetch: name.clone(),
            identity: name,
            subpath: MarketplaceSubpath::root(),
        }
    }

    /// Whether this is the repository once recorded as `identity`. A
    /// directory is recorded by its path until it has an `origin`, and
    /// gaining one does not make it another.
    pub fn is(&self, identity: &str) -> bool {
        [&self.identity, &self.fetch]
            .into_iter()
            .any(|known| super::forge::same_repository(known, identity))
    }
}

/// The directory of a repository a marketplace's catalogue sits in: its
/// root, or a relative path below it.
///
/// The one answer to "where is the catalogue, and where is an entry": every
/// reader, mirrored or linked, asks it rather than composing a path of its
/// own, which is how a reader comes to read the root of a marketplace that
/// is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketplaceSubpath(Option<String>);

impl MarketplaceSubpath {
    /// The repository's root.
    pub fn root() -> Self {
        Self(None)
    }

    /// A typed or recorded subpath, normalized. Judged lexically, like a
    /// plugin's `source`: a mirror has no directory to canonicalize
    /// against, so a `..` or an absolute path is refused as written.
    pub fn parse(subpath: &Path) -> Result<Self> {
        let escapes = || UzeError::MarketplaceSubpathEscapes {
            subpath: subpath.display().to_string(),
        };
        if crate::path::is_anchored(subpath) {
            return Err(escapes());
        }
        let mut parts = Vec::new();
        for component in subpath.components() {
            match component {
                std::path::Component::Normal(part) => {
                    parts.push(part.to_str().ok_or_else(escapes)?)
                }
                std::path::Component::CurDir => {}
                _ => return Err(escapes()),
            }
        }
        Ok(Self((!parts.is_empty()).then(|| parts.join("/"))))
    }

    /// [`Self::parse`] of an optional subpath, absent meaning the root.
    pub fn of(subpath: Option<&Path>) -> Result<Self> {
        subpath.map_or_else(|| Ok(Self::root()), Self::parse)
    }

    /// Where `directory` sits inside the checkout whose top level is
    /// `toplevel`, refusing one outside it.
    pub fn within_checkout(toplevel: &Path, directory: &Path) -> Result<Self> {
        let toplevel = toplevel
            .canonical()
            .unwrap_or_else(|_| toplevel.to_path_buf());
        let canonical = directory
            .canonical()
            .unwrap_or_else(|_| directory.to_path_buf());
        let relative =
            canonical
                .strip_prefix(&toplevel)
                .map_err(|_| UzeError::MarketplaceSubpathEscapes {
                    subpath: directory.display().to_string(),
                })?;
        Self::parse(relative)
    }

    pub fn is_root(&self) -> bool {
        self.0.is_none()
    }

    /// As a repository-relative path, `None` at the root — the spelling a
    /// source carries.
    pub fn as_path(&self) -> Option<PathBuf> {
        self.0.as_ref().map(PathBuf::from)
    }

    /// The catalogue's path relative to the repository.
    pub fn manifest_path(&self) -> String {
        self.join(crate::anchor::MARKETPLACE_MANIFEST_NAME)
    }

    /// The repository-relative directory the entry `name` occupies, `.` for
    /// the whole repository. Containment is [`entry_subdirectory`]'s: an
    /// entry is inside its marketplace, and so inside this directory.
    pub fn entry_path(
        &self,
        manifest: &MarketplaceManifest,
        kind: Kind,
        name: &str,
    ) -> Result<String> {
        let within = entry_subdirectory(manifest, kind, name)?;
        Ok(if within == "." {
            self.0.clone().unwrap_or_else(|| ".".to_owned())
        } else {
            self.join(&within)
        })
    }

    /// The catalogue's directory inside `checkout`, a working tree of the
    /// repository. Canonicalized and checked, because a working tree can
    /// hold a symbolic link where the history holds a directory.
    pub fn directory_in(&self, checkout: &Path) -> Result<PathBuf> {
        let Some(subpath) = &self.0 else {
            return Ok(checkout.to_path_buf());
        };
        let joined = checkout.join(subpath);
        let canonical = joined
            .canonical()
            .map_err(|_| UzeError::MissingPath(joined.clone()))?;
        let top = checkout.canonical().map_err(UzeError::read(checkout))?;
        if !canonical.starts_with(&top) {
            return Err(UzeError::MarketplaceSubpathEscapes {
                subpath: subpath.clone(),
            });
        }
        Ok(canonical)
    }

    /// The repository-relative directory the entry `name` occupies in
    /// `checkout`, a working tree of the repository, read from the catalogue
    /// that working tree carries: `.` for an entry that is the whole
    /// repository.
    ///
    /// What a linked marketplace reads an entry from, and the one place
    /// that answer is computed: installing from the link and finding the
    /// files of a linked extension ask the same question.
    pub fn linked_entry_path(&self, checkout: &Path, kind: Kind, name: &str) -> Result<String> {
        let manifest_path = self
            .directory_in(checkout)?
            .join(crate::anchor::MARKETPLACE_MANIFEST_NAME);
        let manifest_bytes =
            std::fs::read(&manifest_path).map_err(UzeError::read(&manifest_path))?;
        let manifest = parse_manifest(&manifest_bytes)?;
        self.entry_path(&manifest, kind, name)
    }

    /// [`Self::linked_entry_path`] as a directory inside `checkout`.
    pub fn linked_entry_dir(&self, checkout: &Path, kind: Kind, name: &str) -> Result<PathBuf> {
        let within = self.linked_entry_path(checkout, kind, name)?;
        Ok(if within == "." {
            checkout.to_path_buf()
        } else {
            checkout.join(within)
        })
    }

    fn join(&self, relative: &str) -> String {
        match &self.0 {
            Some(subpath) => format!("{subpath}/{relative}"),
            None => relative.to_owned(),
        }
    }
}

impl std::fmt::Display for MarketplaceSubpath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_deref().unwrap_or("."))
    }
}

/// The repository behind a marketplace source, refusing anything that is
/// not one.
///
/// A local directory must be a Git work tree with at least one commit. Its
/// identity is `origin` when it has one — the URL a teammate would clone,
/// in its canonical spelling — and otherwise the checkout's own absolute
/// path, which is still a valid Git URL and is honest about resolving
/// nowhere else.
pub fn repository_of(source: &PackageSource) -> Result<MarketplaceRepository> {
    match source {
        PackageSource::Git {
            url, subdirectory, ..
        } => Ok(MarketplaceRepository {
            fetch: url.clone(),
            identity: super::forge::canonical(url),
            subpath: MarketplaceSubpath::of(subdirectory.as_deref())?,
        }),
        PackageSource::Local { path } => {
            let toplevel = git_answer(path, &["rev-parse", "--show-toplevel"])
                .map(|printed| {
                    uze_git::native_path(&printed)
                        .to_string_lossy()
                        .into_owned()
                })
                .ok_or_else(|| UzeError::MarketplaceNotARepository {
                    path: path.to_path_buf(),
                })?;
            // A repository with no commit has no revision to pin and
            // nothing to compare a later one against.
            if git_answer(path, &["rev-parse", "HEAD"]).is_none() {
                return Err(UzeError::MarketplaceNotARepository {
                    path: path.to_path_buf(),
                });
            }
            let identity = git_answer(path, &["remote", "get-url", "origin"]).map_or_else(
                || toplevel.clone(),
                |origin| super::forge::canonical(&origin),
            );
            let subpath = MarketplaceSubpath::within_checkout(Path::new(&toplevel), path)?;
            Ok(MarketplaceRepository {
                fetch: toplevel,
                identity,
                subpath,
            })
        }
        PackageSource::Embedded { id } => Err(UzeError::AcquisitionFailed(format!(
            "`{id}` is built into UZE and is not a repository"
        ))),
    }
}

/// Whether `checkout` has nothing in it yet — absent, or an empty
/// directory — so a link there is a clone to make rather than one to read.
pub fn checkout_is_vacant(checkout: &Path) -> bool {
    match std::fs::read_dir(checkout) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Clones the repository behind `source` into `checkout`, for a
/// marketplace linked on a machine that has no working copy of it yet.
///
/// Unlike the mirrors acquisition keeps, this clone is the operator's: they
/// develop in it and push from it, so Git runs with their own environment
/// and credentials. It tries every way the machine may reach the
/// repository, in the order acquisition does, and keeps the first that
/// answers.
pub fn clone_checkout(source: &PackageSource, checkout: &Path) -> Result<()> {
    let fetch = repository_of(source)?.fetch;
    clone_by_any(&fetch, reachable_at(&fetch)?, checkout)
}

/// Clones the repository at `address` into `checkout` for a person to work
/// in. The address is tried as it is written first, because it is the remote
/// they will push to.
pub fn clone_repository(address: &str, checkout: &Path) -> Result<()> {
    let mut urls = vec![address.to_owned()];
    urls.extend(
        reachable_at(address)?
            .into_iter()
            .filter(|url| url != address),
    );
    clone_by_any(address, urls, checkout)
}

/// Every address this machine may reach the repository at, each once.
fn reachable_at(fetch: &str) -> Result<Vec<String>> {
    let mut urls: Vec<String> = Vec::new();
    for transport in super::forge::transports(fetch)? {
        if !urls.contains(&transport.url) {
            urls.push(transport.url);
        }
    }
    Ok(urls)
}

fn clone_by_any(named: &str, urls: Vec<String>, checkout: &Path) -> Result<()> {
    let parent = checkout
        .parent()
        .ok_or_else(|| UzeError::MissingPath(checkout.to_path_buf()))?;
    std::fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
    tracing::info!(target: super::git::STEP, step = "clone", repository = %super::git::redact(named));
    let target = checkout.to_string_lossy();
    let mut failures = Vec::new();
    for url in &urls {
        let answered = uze_git::write_within(
            parent,
            &["clone", "--", url, &target],
            uze_git::NETWORK_TIMEOUT,
        )
        .map_err(|error| error.to_string())
        .and_then(uze_git::Output::successful);
        match answered {
            Ok(_) => return Ok(()),
            Err(reason) => failures.push(format!("{url}: {reason}")),
        }
    }
    Err(UzeError::AcquisitionFailed(format!(
        "could not clone {named} into {}:\n  {}",
        checkout.display(),
        failures.join("\n  ")
    )))
}

/// One Git question with a single-line answer, or `None` when Git said no.
/// Every caller here is asking something whose absence is an answer — not
/// a repository, no commit yet, no remote — so a non-zero exit is not an
/// error to propagate.
fn git_answer(root: &Path, args: &[&str]) -> Option<String> {
    let output = uze_git::read(root, args).ok()?;
    let stdout = output.successful().ok()?;
    let answer = stdout.trim();
    (!answer.is_empty()).then(|| answer.to_owned())
}

/// What an entry is, which the list naming it says and the files it holds
/// never do: a plugin is read by an agent, an extension is run by the
/// workspace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Plugin,
    Extension,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Plugin, Kind::Extension];

    /// The `marketplace.json` key its entries are listed under.
    pub fn list(self) -> &'static str {
        match self {
            Kind::Plugin => "plugins",
            Kind::Extension => "extensions",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct MarketplaceManifest {
    pub name: String,
    #[serde(default)]
    pub owner: Option<MarketplaceOwner>,
    #[serde(default)]
    pub plugins: Vec<MarketplaceEntry>,
    #[serde(default)]
    pub extensions: Vec<MarketplaceEntry>,
}

impl MarketplaceManifest {
    pub fn entries(&self, kind: Kind) -> &[MarketplaceEntry] {
        match kind {
            Kind::Plugin => &self.plugins,
            Kind::Extension => &self.extensions,
        }
    }

    /// What `name` is here, or `None` for a name nothing lists.
    pub fn kind_of(&self, name: &str) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|kind| self.entry(*kind, name).is_ok())
    }

    pub fn entry(&self, kind: Kind, name: &str) -> Result<&MarketplaceEntry> {
        self.entries(kind)
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| {
                let (name, marketplace) = (name.to_owned(), self.name.clone());
                if kind == Kind::Plugin && self.extensions.iter().any(|entry| entry.name == name) {
                    UzeError::IsAnExtension { name, marketplace }
                } else {
                    UzeError::NotInCatalogue { name, marketplace }
                }
            })
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct MarketplaceOwner {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// One entry as a catalogue names it: where it is, and how the catalogue
/// files it. Nothing here describes it — that is its own manifest's, read
/// for a plugin as a [`PluginListing`] — and a field this type does not
/// name is ignored, so an entry written with `description` or `keywords`
/// still parses (`agent market check` says where they belong).
#[derive(Clone, Debug, Deserialize)]
pub struct MarketplaceEntry {
    pub name: String,
    /// A path relative to the marketplace root. Nothing else is supported
    /// yet — a bare Git or registry reference here would need its own
    /// acquisition pass this module deliberately does not perform.
    pub source: String,
    /// What kind of work the entry is for — `productivity`,
    /// `development`, `security` — the one word a catalogue is browsed
    /// by. The catalogue's, not the entry's own: the marketplace's owner
    /// files it, the way a store files an app.
    #[serde(default)]
    pub category: Option<String>,
}

/// What a listing shows about a plugin: what its own `plugin.json` says, and
/// what it brings.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct PluginListing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    pub brings: crate::engine::Brings,
}

impl PluginListing {
    /// The listing `bytes` hold — a plugin's `plugin.json`, when there is
    /// one. Never an error: a manifest that is missing, is not JSON or
    /// carries a field of the wrong type lists its plugin without that
    /// field, because one broken plugin must not empty a catalogue.
    /// `agent plugin check` is where it is reported.
    pub fn read(bytes: Option<&[u8]>) -> Self {
        let Some(manifest) =
            bytes.and_then(|bytes| crate::authored::json::<serde_json::Value>(bytes).ok())
        else {
            return Self::default();
        };
        let description = manifest
            .get("description")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let keywords = manifest
            .get("keywords")
            .and_then(serde_json::Value::as_array)
            .map(|keywords| {
                keywords
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            description,
            keywords,
            brings: Default::default(),
        }
    }
}

/// Parses and validates a `marketplace.json` payload. Validation is limited
/// to what this module itself must be able to rely on: well-formed JSON
/// matching the shape, a marketplace name every package id it qualifies
/// can carry, and no two entries claiming the same name, whichever lists
/// they stand in. It does not check that any `source` exists — that
/// happens per-lookup in [`resolve_entry_source`], scoped to the one entry
/// actually requested.
pub fn parse_manifest(bytes: &[u8]) -> Result<MarketplaceManifest> {
    let manifest: MarketplaceManifest =
        crate::authored::json(bytes).map_err(|source| UzeError::Json {
            path: PathBuf::from("marketplace.json"),
            source,
        })?;
    // Checked on read rather than only on record: a Git marketplace's mirror
    // is keyed by this name before anything is recorded.
    if !crate::store::is_valid_package_name(&manifest.name) {
        return Err(UzeError::InvalidMarketplaceName(manifest.name));
    }
    if let Some(entry) = manifest
        .extensions
        .iter()
        .find(|entry| !uze_contract::is_valid_id(&entry.name))
    {
        return Err(UzeError::InvalidExtensionId(entry.name.clone()));
    }
    let mut seen = std::collections::BTreeMap::new();
    for kind in Kind::ALL {
        for entry in manifest.entries(kind) {
            if let Some(first) = seen.insert(entry.name.as_str(), kind) {
                return Err(UzeError::DuplicateMarketplaceEntry {
                    name: entry.name.clone(),
                    lists: if first == kind {
                        format!("`{}[]`", kind.list())
                    } else {
                        format!("`{}[]` and `{}[]`", first.list(), kind.list())
                    },
                });
            }
        }
    }
    Ok(manifest)
}

/// The repository-relative directory the entry `name` occupies, judged
/// without a filesystem.
///
/// [`resolve_entry_source`] answers the same question against a directory
/// that exists, by canonicalizing and comparing. A mirror has no directory
/// to canonicalize against — the point of asking is to decide what to write
/// out — so containment is enforced lexically instead: no component may be
/// `..`, and the path may not be absolute. Both are what would let a
/// manifest name a directory outside the repository it belongs to.
pub fn entry_subdirectory(
    manifest: &MarketplaceManifest,
    kind: Kind,
    name: &str,
) -> Result<String> {
    let entry = manifest.entry(kind, name)?;
    let source = Path::new(&entry.source);
    let unsafe_reference = || UzeError::UnsafePathReference {
        path: PathBuf::from("marketplace.json"),
        reference: entry.source.clone(),
    };
    if source.is_absolute() {
        return Err(unsafe_reference());
    }
    let mut parts = Vec::new();
    for component in source.components() {
        match component {
            std::path::Component::Normal(part) => {
                parts.push(part.to_str().ok_or_else(unsafe_reference)?)
            }
            std::path::Component::CurDir => {}
            _ => return Err(unsafe_reference()),
        }
    }
    if parts.is_empty() {
        // The marketplace root itself: the whole repository is the entry.
        return Ok(".".to_owned());
    }
    Ok(parts.join("/"))
}

/// Resolves the entry `name` against `manifest` to an absolute, canonicalized
/// directory under `marketplace_root`. Rejects a `source` that does not
/// exist and one that escapes `marketplace_root` (a `../` or an absolute
/// path smuggled into the manifest) — the same containment rule package
/// acquisition already holds every source to.
pub fn resolve_entry_source(
    manifest: &MarketplaceManifest,
    kind: Kind,
    name: &str,
    marketplace_root: &Path,
) -> Result<PathBuf> {
    let entry = manifest.entry(kind, name)?;
    let canonical_root = marketplace_root
        .canonical()
        .map_err(UzeError::read(marketplace_root))?;
    let joined = canonical_root.join(&entry.source);
    let canonical_source = joined
        .canonical()
        .map_err(|_| UzeError::MissingPath(joined.clone()))?;
    if !canonical_source.starts_with(&canonical_root) {
        return Err(UzeError::UnsafePathReference {
            path: marketplace_root.to_path_buf(),
            reference: entry.source.clone(),
        });
    }
    Ok(canonical_source)
}

#[cfg(test)]
mod subdirectory_tests {
    use super::*;

    fn manifest(source: &str) -> MarketplaceManifest {
        parse_manifest(
            format!(r#"{{"name":"m","plugins":[{{"name":"flow","source":"{source}"}}]}}"#)
                .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn a_plain_subdirectory_is_returned_as_a_repository_relative_path() {
        assert_eq!(
            entry_subdirectory(&manifest("./plugins/flow"), Kind::Plugin, "flow").unwrap(),
            "plugins/flow"
        );
    }

    #[test]
    fn the_marketplace_root_itself_is_the_whole_repository() {
        assert_eq!(
            entry_subdirectory(&manifest("."), Kind::Plugin, "flow").unwrap(),
            "."
        );
    }

    #[test]
    fn a_source_climbing_out_of_the_repository_is_refused() {
        assert!(matches!(
            entry_subdirectory(&manifest("../elsewhere"), Kind::Plugin, "flow"),
            Err(UzeError::UnsafePathReference { .. })
        ));
        assert!(matches!(
            entry_subdirectory(&manifest("plugins/../../elsewhere"), Kind::Plugin, "flow"),
            Err(UzeError::UnsafePathReference { .. })
        ));
    }

    #[test]
    fn an_absolute_source_is_refused() {
        assert!(matches!(
            entry_subdirectory(&manifest("/etc"), Kind::Plugin, "flow"),
            Err(UzeError::UnsafePathReference { .. })
        ));
    }

    #[test]
    fn a_subpath_resolves_the_catalogue_and_its_plugins_below_it() {
        let subpath = MarketplaceSubpath::parse(Path::new("./aikit/")).unwrap();
        assert_eq!(subpath.as_path(), Some(PathBuf::from("aikit")));
        assert_eq!(subpath.manifest_path(), "aikit/marketplace.json");
        assert_eq!(
            subpath
                .entry_path(&manifest("./flow"), Kind::Plugin, "flow")
                .unwrap(),
            "aikit/flow"
        );
        assert_eq!(
            subpath
                .entry_path(&manifest("."), Kind::Plugin, "flow")
                .unwrap(),
            "aikit"
        );
    }

    #[test]
    fn the_root_subpath_reads_exactly_what_a_root_marketplace_always_read() {
        let root = MarketplaceSubpath::of(None).unwrap();
        assert_eq!(MarketplaceSubpath::parse(Path::new(".")).unwrap(), root);
        assert_eq!(root.as_path(), None);
        assert_eq!(root.manifest_path(), "marketplace.json");
        assert_eq!(
            root.entry_path(&manifest("./plugins/flow"), Kind::Plugin, "flow")
                .unwrap(),
            "plugins/flow"
        );
        assert_eq!(
            root.entry_path(&manifest("."), Kind::Plugin, "flow")
                .unwrap(),
            "."
        );
    }

    #[test]
    fn a_subpath_leaving_the_repository_is_refused() {
        for escaping in ["..", "../elsewhere", "aikit/../../elsewhere", "/etc"] {
            assert!(
                matches!(
                    MarketplaceSubpath::parse(Path::new(escaping)),
                    Err(UzeError::MarketplaceSubpathEscapes { .. })
                ),
                "{escaping}"
            );
        }
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_working_tree_directory_linked_outside_the_checkout_is_refused() {
        let root = uze_testkit::temp::scratch("subpath-symlink");
        let checkout = root.join("checkout");
        let outside = root.join("outside");
        std::fs::create_dir_all(&checkout).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, checkout.join("aikit")).unwrap();

        let refused = MarketplaceSubpath::parse(Path::new("aikit"))
            .unwrap()
            .directory_in(&checkout);

        assert!(
            matches!(refused, Err(UzeError::MarketplaceSubpathEscapes { .. })),
            "{refused:?}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_unknown_plugin_is_not_a_containment_failure() {
        assert!(matches!(
            entry_subdirectory(&manifest("plugins/flow"), Kind::Plugin, "other"),
            Err(UzeError::NotInCatalogue { .. })
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_manifest(root: &Path, plugins_json: &str) {
        fs::write(
            root.join("marketplace.json"),
            format!(r#"{{"name":"test","plugins":[{plugins_json}]}}"#),
        )
        .unwrap();
    }

    fn plugin_dir(root: &Path, relative: &str) -> PathBuf {
        let dir = root.join(relative);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("plugin.json"), r#"{"name":"x"}"#).unwrap();
        dir
    }

    #[test]
    fn a_well_formed_manifest_parses() {
        let manifest = parse_manifest(
            br#"{"name":"uze","plugins":[{"name":"uze","source":"./plugins/uze"}]}"#,
        )
        .unwrap();
        assert_eq!(manifest.name, "uze");
        assert_eq!(manifest.plugins.len(), 1);
        assert_eq!(manifest.plugins[0].category, None, "a category is optional");
    }

    /// An entry written when it still described its plugin is a valid
    /// entry: the fields are ignored, never refused.
    #[test]
    fn an_entry_that_still_describes_its_plugin_parses() {
        let manifest = parse_manifest(
            br#"{"name":"uze","plugins":[{"name":"uze","source":"./plugins/uze","description":"x","keywords":["a"]}]}"#,
        )
        .unwrap();
        assert_eq!(manifest.plugins[0].name, "uze");
    }

    #[test]
    fn a_listing_reads_what_the_manifest_says() {
        let listing = PluginListing::read(Some(
            br#"{"name":"x","description":"Says hi","keywords":["a","b"]}"#,
        ));
        assert_eq!(listing.description.as_deref(), Some("Says hi"));
        assert_eq!(listing.keywords, ["a", "b"]);
    }

    /// A broken manifest lists its plugin without the field, never fails.
    #[test]
    fn a_listing_is_empty_rather_than_wrong() {
        for bytes in [
            None,
            Some(&b"not json"[..]),
            Some(&br#"{"description":3,"keywords":"a"}"#[..]),
        ] {
            assert_eq!(PluginListing::read(bytes), PluginListing::default());
        }
        let mixed = PluginListing::read(Some(br#"{"keywords":["a",1]}"#));
        assert_eq!(mixed.keywords, ["a"], "a non-string keyword is skipped");
    }

    #[test]
    fn an_entry_carries_its_category() {
        let manifest = parse_manifest(
            br#"{"name":"uze","plugins":[{"name":"uze","source":"./plugins/uze","category":"productivity"}]}"#,
        )
        .unwrap();
        assert_eq!(
            manifest.plugins[0].category.as_deref(),
            Some("productivity")
        );
    }

    #[test]
    fn a_marketplace_named_outside_the_rule_is_refused_with_the_name_it_meant() {
        let refused = parse_manifest(br#"{"name":"My_Market","plugins":[]}"#)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("`My_Market`"), "{refused}");
        assert!(refused.contains("try `my-market`"), "{refused}");
    }

    #[test]
    fn a_malformed_manifest_is_rejected() {
        assert!(parse_manifest(b"not json").is_err());
    }

    #[test]
    fn a_duplicate_plugin_name_is_rejected() {
        let error = parse_manifest(
            br#"{"name":"uze","plugins":[
                {"name":"foo","source":"./a"},
                {"name":"foo","source":"./b"}
            ]}"#,
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "marketplace lists `foo` more than once, in `plugins[]`"
        );
    }

    #[test]
    fn a_name_in_both_lists_is_refused_naming_both() {
        let error = parse_manifest(
            br#"{"name":"uze",
                "plugins":[{"name":"board","source":"./a"}],
                "extensions":[{"name":"board","source":"./b"}]}"#,
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "marketplace lists `board` more than once, in `plugins[]` and `extensions[]`"
        );
    }

    #[test]
    fn either_list_may_be_absent_and_an_entry_is_what_its_list_says() {
        let extensions = parse_manifest(
            br#"{"name":"uze","extensions":[{"name":"board","source":"./extensions/board"}]}"#,
        )
        .unwrap();
        assert!(extensions.plugins.is_empty());
        assert_eq!(extensions.kind_of("board"), Some(Kind::Extension));
        assert_eq!(extensions.kind_of("absent"), None);
        assert_eq!(
            entry_subdirectory(&extensions, Kind::Extension, "board").unwrap(),
            "extensions/board"
        );
        assert!(
            entry_subdirectory(&extensions, Kind::Plugin, "board").is_err(),
            "an extension is not found as a plugin"
        );

        let plugins =
            parse_manifest(br#"{"name":"uze","plugins":[{"name":"flow","source":"./flow"}]}"#)
                .unwrap();
        assert!(plugins.extensions.is_empty());
        assert_eq!(plugins.kind_of("flow"), Some(Kind::Plugin));
    }

    #[test]
    fn resolves_relative_source_to_an_absolute_canonical_path() {
        let root = uze_testkit::temp::scratch("resolve");
        fs::create_dir_all(&root).unwrap();
        let dir = plugin_dir(&root, "plugins/uze");
        write_manifest(&root, r#"{"name":"uze","source":"./plugins/uze"}"#);
        let manifest = parse_manifest(&fs::read(root.join("marketplace.json")).unwrap()).unwrap();

        let resolved = resolve_entry_source(&manifest, Kind::Plugin, "uze", &root).unwrap();
        assert_eq!(resolved, dir.canonical().unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn two_distinct_plugins_resolve_independently_with_no_special_casing() {
        let root = uze_testkit::temp::scratch("two-plugins");
        fs::create_dir_all(&root).unwrap();
        let first = plugin_dir(&root, "plugins/uze");
        let second = plugin_dir(&root, "plugins/rust-guidelines");
        write_manifest(
            &root,
            r#"{"name":"uze","source":"./plugins/uze"},{"name":"rust-guidelines","source":"./plugins/rust-guidelines"}"#,
        );
        let manifest = parse_manifest(&fs::read(root.join("marketplace.json")).unwrap()).unwrap();

        assert_eq!(
            resolve_entry_source(&manifest, Kind::Plugin, "uze", &root).unwrap(),
            first.canonical().unwrap()
        );
        assert_eq!(
            resolve_entry_source(&manifest, Kind::Plugin, "rust-guidelines", &root).unwrap(),
            second.canonical().unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_extension_entry_is_named_by_an_id_an_extension_may_have() {
        for name in ["Board", "../board", "a--b", "", "2fa"] {
            let refused = parse_manifest(
                format!(r#"{{"name":"m","extensions":[{{"name":"{name}","source":"./x"}}]}}"#)
                    .as_bytes(),
            );
            assert!(
                matches!(&refused, Err(UzeError::InvalidExtensionId(id)) if id == name),
                "{name}: {refused:?}"
            );
        }
    }

    #[test]
    fn an_unknown_plugin_name_is_rejected() {
        let root = uze_testkit::temp::scratch("unknown");
        fs::create_dir_all(&root).unwrap();
        plugin_dir(&root, "plugins/uze");
        write_manifest(&root, r#"{"name":"uze","source":"./plugins/uze"}"#);
        let manifest = parse_manifest(&fs::read(root.join("marketplace.json")).unwrap()).unwrap();

        assert!(matches!(
            resolve_entry_source(&manifest, Kind::Plugin, "does-not-exist", &root),
            Err(UzeError::NotInCatalogue { .. })
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_source_directory_is_rejected() {
        let root = uze_testkit::temp::scratch("missing-source");
        fs::create_dir_all(&root).unwrap();
        write_manifest(&root, r#"{"name":"uze","source":"./plugins/uze"}"#);
        let manifest = parse_manifest(&fs::read(root.join("marketplace.json")).unwrap()).unwrap();

        assert!(matches!(
            resolve_entry_source(&manifest, Kind::Plugin, "uze", &root),
            Err(UzeError::MissingPath(_))
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_source_escaping_the_marketplace_root_is_rejected() {
        let root = uze_testkit::temp::scratch("escape");
        fs::create_dir_all(root.join("marketplace")).unwrap();
        plugin_dir(&root, "outside");
        write_manifest(
            &root.join("marketplace"),
            r#"{"name":"evil","source":"../outside"}"#,
        );
        let manifest =
            parse_manifest(&fs::read(root.join("marketplace").join("marketplace.json")).unwrap())
                .unwrap();

        assert!(matches!(
            resolve_entry_source(&manifest, Kind::Plugin, "evil", &root.join("marketplace")),
            Err(UzeError::UnsafePathReference { .. })
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_optional_subpath_is_the_root_when_absent_and_parsed_when_given() {
        let root = MarketplaceSubpath::of(None).unwrap();
        assert!(root.is_root());
        assert_eq!(root.to_string(), ".");
        let given = MarketplaceSubpath::of(Some(Path::new("./aikit"))).unwrap();
        assert!(!given.is_root());
        assert_eq!(given.to_string(), "aikit");
    }

    #[test]
    fn a_directory_inside_a_checkout_is_its_subpath_and_one_outside_is_refused() {
        let root = uze_testkit::temp::scratch("within-checkout");
        let checkout = root.join("checkout");
        fs::create_dir_all(checkout.join("aikit")).unwrap();
        fs::create_dir_all(root.join("outside")).unwrap();

        assert_eq!(
            MarketplaceSubpath::within_checkout(&checkout, &checkout.join("aikit"))
                .unwrap()
                .as_path(),
            Some(PathBuf::from("aikit"))
        );
        assert!(
            MarketplaceSubpath::within_checkout(&checkout, &checkout)
                .unwrap()
                .is_root()
        );
        assert!(matches!(
            MarketplaceSubpath::within_checkout(&checkout, &root.join("outside")),
            Err(UzeError::MarketplaceSubpathEscapes { .. })
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_linked_plugin_is_read_from_the_catalogue_its_working_tree_carries() {
        let root = uze_testkit::temp::scratch("linked-plugin-path");
        let checkout = root.join("checkout");
        fs::create_dir_all(checkout.join("aikit")).unwrap();
        write_manifest(
            &checkout.join("aikit"),
            r#"{"name":"flow","source":"./flow"},{"name":"whole","source":"."}"#,
        );
        let subpath = MarketplaceSubpath::parse(Path::new("aikit")).unwrap();

        assert_eq!(
            subpath
                .linked_entry_path(&checkout, Kind::Plugin, "flow")
                .unwrap(),
            "aikit/flow"
        );
        assert_eq!(
            subpath
                .linked_entry_dir(&checkout, Kind::Plugin, "flow")
                .unwrap(),
            checkout.join("aikit/flow")
        );
        assert_eq!(
            subpath
                .linked_entry_dir(&checkout, Kind::Plugin, "whole")
                .unwrap(),
            checkout.join("aikit")
        );

        let whole = root.join("whole");
        fs::create_dir_all(&whole).unwrap();
        write_manifest(&whole, r#"{"name":"whole","source":"."}"#);
        assert_eq!(
            MarketplaceSubpath::root()
                .linked_entry_dir(&whole, Kind::Plugin, "whole")
                .unwrap(),
            whole
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_checkout_is_vacant_when_absent_or_empty_and_not_otherwise() {
        let root = uze_testkit::temp::scratch("checkout-vacant");
        assert!(checkout_is_vacant(&root.join("absent")));
        fs::create_dir_all(root.join("empty")).unwrap();
        assert!(checkout_is_vacant(&root.join("empty")));
        fs::create_dir_all(root.join("held")).unwrap();
        fs::write(root.join("held/marketplace.json"), "{}").unwrap();
        assert!(!checkout_is_vacant(&root.join("held")));
        fs::write(root.join("file"), "x").unwrap();
        assert!(!checkout_is_vacant(&root.join("file")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_local_marketplace_is_its_repository_at_the_subpath_it_sits_in() {
        let root = uze_testkit::temp::scratch("repository-of");
        let market = root.join("market");
        fs::create_dir_all(market.join("aikit")).unwrap();
        write_manifest(&market.join("aikit"), r#"{"name":"flow","source":"."}"#);
        uze_testkit::git::commit_everything_in(&market);

        let repository = repository_of(&PackageSource::local(market.join("aikit"))).unwrap();
        assert_eq!(
            Path::new(&repository.fetch).canonical().unwrap(),
            market.canonical().unwrap()
        );
        assert_eq!(
            repository.identity, repository.fetch,
            "a checkout with no remote answers for itself"
        );
        assert_eq!(
            repository.subpath,
            MarketplaceSubpath::parse(Path::new("aikit")).unwrap()
        );

        uze_testkit::git::isolated_git_in(
            &market,
            &["remote", "add", "origin", "git@github.com:acme/market.git"],
        );
        assert_eq!(
            repository_of(&PackageSource::local(&market))
                .unwrap()
                .identity,
            "https://github.com/acme/market"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_directory_that_is_no_repository_or_has_no_commit_is_refused() {
        let root = uze_testkit::temp::scratch("repository-of-refused");
        let plain = root.join("plain");
        fs::create_dir_all(&plain).unwrap();
        let unborn = root.join("unborn");
        fs::create_dir_all(&unborn).unwrap();
        uze_testkit::git::isolated_git_in(&unborn, &["init", "--quiet"]);
        for refused in [&plain, &unborn] {
            assert!(
                matches!(
                    repository_of(&PackageSource::local(refused)),
                    Err(UzeError::MarketplaceNotARepository { .. })
                ),
                "{}",
                refused.display()
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_marketplace_with_no_working_copy_here_is_cloned() {
        let root = uze_testkit::temp::scratch("clone-checkout");
        let market = root.join("market");
        fs::create_dir_all(&market).unwrap();
        write_manifest(&market, r#"{"name":"flow","source":"."}"#);
        uze_testkit::git::commit_everything_in(&market);
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        let mut environment = uze_testkit::env::scope();
        environment.home(&home);

        let checkout = root.join("links/market");
        clone_checkout(&PackageSource::local(&market), &checkout).unwrap();
        assert!(checkout.join("marketplace.json").is_file());
        drop(environment);
        fs::remove_dir_all(root).unwrap();
    }
}
