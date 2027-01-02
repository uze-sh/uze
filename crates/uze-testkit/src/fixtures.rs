//! Canonical fixture resolution.
//!
//! All persistent test inputs live under `tests/_fixtures/` in four kinds
//! (see `tests/_fixtures/README.md`):
//!
//! - `canonical/` — valid UZE-authored package/project inputs, small and
//!   stable; the same directory the product itself would accept.
//! - `foreign/` — vendor-native formats (`.claude-plugin/`, `.codex-plugin/`,
//!   …) that integrations must translate, never treat as canonical.
//! - `scenarios/` — deliberate broken/edge states (malformed lock,
//!   malformed marketplace, …).
//! - `golden/` — the single evolving "North Star" environment used only by
//!   the acceptance suite's [`crate::scenario`]-free golden health test.
//!
//! Tests should never build paths with `env!("CARGO_MANIFEST_DIR")`
//! directly: that resolves to whichever crate compiles the test, and the
//! same fixture must be reachable from every crate.

use std::path::{Path, PathBuf};

use crate::workspace_root;

/// Copies the tree at `source` into `destination`, creating it — how a
/// test stages a fixture somewhere it is free to change.
pub fn copy_tree(source: &Path, destination: &Path) {
    std::fs::create_dir_all(destination)
        .unwrap_or_else(|error| panic!("create {}: {error}", destination.display()));
    let entries = std::fs::read_dir(source)
        .unwrap_or_else(|error| panic!("read {}: {error}", source.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("read {}: {error}", source.display()));
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            std::fs::copy(&from, &to)
                .unwrap_or_else(|error| panic!("copy {from:?} -> {to:?}: {error}"));
        }
    }
}

/// `tests/_fixtures/`.
///
/// Resolved through `$UZE_TESTKIT_FIXTURES_ROOT` when set (the Lab image
/// copies the canonical tree to a runtime path; compile-time paths do not
/// exist in the container), otherwise by walking up from this crate's
/// manifest directory.
pub fn root() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("UZE_TESTKIT_FIXTURES_ROOT") {
        let root = PathBuf::from(override_dir);
        assert!(
            root.is_dir(),
            "UZE_TESTKIT_FIXTURES_ROOT is set but is not a directory: {}",
            root.display()
        );
        return root;
    }
    workspace_root().join("tests/_fixtures")
}

/// `tests/_fixtures/canonical/<name>`.
pub fn canonical(name: impl AsRef<Path>) -> PathBuf {
    root().join("canonical").join(name)
}

/// The extension `id` in `tests/_fixtures/canonical/extensions/`.
pub fn extension(id: impl AsRef<Path>) -> PathBuf {
    canonical("extensions").join(id)
}

/// `tests/_fixtures/foreign/<vendor>/<name>`.
pub fn foreign(vendor: impl AsRef<Path>, name: impl AsRef<Path>) -> PathBuf {
    root().join("foreign").join(vendor).join(name)
}

/// `tests/_fixtures/scenarios/<name>`.
pub fn scenario(name: impl AsRef<Path>) -> PathBuf {
    root().join("scenarios").join(name)
}

/// `tests/_fixtures/golden/`.
pub fn golden() -> PathBuf {
    root().join("golden")
}

/// The repository's own official plugin (`plugins/uze`) — a canonical
/// package UZE ships and dogfoods, never copied into `tests/_fixtures`.
pub fn official_plugin() -> PathBuf {
    workspace_root().join("plugins/uze")
}

/// One case of the shared `.agents/rules.json` table
/// (`tests/_fixtures/rules/manifest/<name>/`): a checkout's rule files and
/// manifest, and the rule identities every reader of the manifest must
/// answer with, in order. The Rust rule model and the generated engine
/// both read it, so neither can drift from the other alone.
pub struct RulesManifestCase {
    pub name: String,
    /// Relative to the checkout root, sorted.
    pub expected: Vec<String>,
    source: PathBuf,
}

/// The file beside each case's tree that lists what it must answer.
const RULES_MANIFEST_EXPECTED: &str = "expected";

impl RulesManifestCase {
    /// Lays the case out under `root`, the checkout root as its readers
    /// will see it: `{root}` in the manifest becomes that path, escaped as
    /// a JSON string's content, so a case can hold an absolute entry.
    pub fn stage(&self, root: &Path) {
        copy_tree(&self.source, root);
        std::fs::remove_file(root.join(RULES_MANIFEST_EXPECTED))
            .expect("the case lists its answer");
        let manifest = root.join(".agents/rules.json");
        let text = std::fs::read_to_string(&manifest).expect("every case has a manifest");
        let spelled =
            serde_json::to_string(&root.display().to_string()).expect("a path serializes");
        let inside_quotes = &spelled[1..spelled.len() - 1];
        std::fs::write(&manifest, text.replace("{root}", inside_quotes))
            .expect("the manifest is written");
    }
}

/// Every case of the shared `.agents/rules.json` table, by name.
pub fn rules_manifest_cases() -> Vec<RulesManifestCase> {
    let directory = root().join("rules/manifest");
    let mut cases: Vec<RulesManifestCase> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .flatten()
        .map(|entry| {
            let source = entry.path();
            let expected = std::fs::read_to_string(source.join(RULES_MANIFEST_EXPECTED))
                .unwrap_or_else(|error| panic!("{}: {error}", source.display()))
                .lines()
                .map(str::to_owned)
                .collect();
            RulesManifestCase {
                name: entry.file_name().to_string_lossy().into_owned(),
                expected,
                source,
            }
        })
        .collect();
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    cases
}

/// One case of the shared table of what a checkout is handed beside its own
/// rules (`tests/_fixtures/rules/handed/<name>/`): a world of checkouts,
/// dots and installed plugins, the clones record over them, and the
/// always-on rules an agent there is given, in order. The rules engine and
/// the Rust reader are both held to it.
pub struct HandedRulesCase {
    pub name: String,
    expected: String,
    /// The directory of the world the agent works in.
    inside: String,
    source: PathBuf,
}

/// A case laid out on disk.
pub struct HandedRulesWorld {
    /// The checkout the agent works in, a repository of its own.
    pub checkout: PathBuf,
    /// Where the record is, in the cases that have one.
    pub record: PathBuf,
    /// The checkout's own by their identity, the others by absolute path.
    pub expected: Vec<String>,
}

impl HandedRulesCase {
    /// Lays the case out under `world`, which has to be a canonical path:
    /// `{world}` in the record and in the answer becomes it.
    pub fn stage(&self, world: &Path) -> HandedRulesWorld {
        copy_tree(&self.source.join("world"), world);
        let record = world.join("clones.json");
        let here = world.display().to_string();
        if let Ok(text) = std::fs::read_to_string(&record) {
            // As JSON spells it: a path of Windows has backslashes.
            let quoted = serde_json::Value::from(here.as_str()).to_string();
            let text = text.replace("{world}", quoted.trim_matches('"'));
            std::fs::write(&record, text).expect("the record is written");
        }
        let checkout = world.join(&self.inside);
        crate::git::isolated_git_in(&checkout, &["init", "-q"]);
        HandedRulesWorld {
            checkout,
            record,
            expected: self
                .expected
                .lines()
                .map(|line| line.replace("{world}", &here))
                .collect(),
        }
    }
}

/// Every case of the shared table of handed rules, by name.
pub fn handed_rules_cases() -> Vec<HandedRulesCase> {
    let directory = root().join("rules/handed");
    let mut cases: Vec<HandedRulesCase> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .flatten()
        .map(|entry| {
            let source = entry.path();
            HandedRulesCase {
                name: entry.file_name().to_string_lossy().into_owned(),
                expected: std::fs::read_to_string(source.join("expected"))
                    .unwrap_or_else(|error| panic!("{}: {error}", source.display())),
                inside: std::fs::read_to_string(source.join("inside"))
                    .map_or_else(|_| "work".to_owned(), |text| text.trim().to_owned()),
                source,
            }
        })
        .collect();
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    cases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_root_honors_the_runtime_override() {
        let override_dir = std::env::temp_dir().join(format!(
            "uze-testkit-fixtures-override-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&override_dir).unwrap();
        let mut scope = crate::env::scope();
        scope.set("UZE_TESTKIT_FIXTURES_ROOT", &override_dir);
        assert_eq!(root(), override_dir);
        assert_eq!(canonical("x"), override_dir.join("canonical/x"));
        drop(scope);
        // Without the override the workspace walk is authoritative again.
        assert!(root().ends_with("tests/_fixtures"));
        let _ = std::fs::remove_dir_all(&override_dir);
    }
}
