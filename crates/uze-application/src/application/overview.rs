//! Overview workspace summary — the smallest semantic read model that
//! answers "what kind of UZE workspace am I in, and is it ready to work",
//! composed entirely from existing core/application primitives:
//!
//! - workspace detection (`uze_core::anchor`) for root + kind
//! - the plugins `agents.yaml` declares (`Project::declared_plugins`) for the consumer side
//! - `marketplace.json` parsing (`acquisition::marketplace`) for the marketplace side
//! - Store package ids (`installed_packages`) for installed vs required
//! - `Context::inspect` for the context/portability half
//!
//! This is deliberately a *projection*: files (agents.yaml, marketplace.json,
//! `.agents/`, paths, counts-by-inspection) are evidence used *here* to
//! compute states, but the states are the product. The TUI renders these
//! enums verbatim; it never re-derives a `Ready` from a file.
//!
//! No Store writes, no acquisition, no network, no vendor CLI: every
//! field is computable from the cwd + the current Store index in
//! milliseconds (full per-receipt vendor inspection stays on the Doctor
//! report, where it is served by the inspection cache — see ADR 018).

use std::path::{Path, PathBuf};

use serde::Serialize;

use uze_core::{
    Result,
    acquisition::marketplace::{self, Kind},
    anchor::{self, AnchorKind},
};

use super::{services::Project, *};

/// Everything the management screens show, read in one pass: the machine
/// (plugins, health, marketplaces) and the project the session
/// was opened in (workspace, context, prompt history). One read model so
/// the TUI composes nothing of its own, and so the whole of what a
/// refresh costs is one call a budget test can time.
#[derive(Debug)]
pub struct MachineSnapshot {
    pub plugins: Vec<PluginSummary>,
    pub doctor: DoctorReport,
    pub marketplaces: Vec<MarketplaceSummary>,
    pub marketplace_plugins: Vec<MarketplacePluginSummary>,
    /// The root the workspace-scoped halves were read at — the detected
    /// workspace's, so a session opened in a subdirectory reads its own
    /// project's context, not a cwd-scoped miss.
    pub root: PathBuf,
    pub workspace: Option<OverviewWorkspaceSummary>,
    pub context_status: Option<ProjectContextStatus>,
}

impl UzeApplication {
    /// The management screens' read model, for a session opened at
    /// `context_root`. The workspace and context halves are best-effort:
    /// a snapshot is always producible, and one screen's miss must not
    /// empty the others.
    pub fn machine_snapshot(&self, context_root: &Path) -> Result<MachineSnapshot> {
        let _span = tracing::info_span!("snapshot.machine").entered();
        // Full health on every refresh: the inspection cache makes the
        // per-receipt vendor probing milliseconds in steady state, so every
        // screen sees real attachment state (never a masked "unknown").
        let doctor = self.health().report();
        // The plugin list is the one doctor already read, and like doctor's
        // it skips a package it cannot read rather than emptying every
        // screen over it.
        let plugins = doctor.plugins.clone();
        let marketplaces = self.marketplace().list()?;
        let marketplace_plugins = self.marketplace().plugins()?;
        let resolved = anchor::resolve_anchor(context_root).ok();
        let root = resolved
            .as_ref()
            .map(|resolved| resolved.root.clone())
            .unwrap_or_else(|| context_root.to_path_buf());
        let context_status = self.context().inspect(&root).ok();
        let workspace = resolved.map(|resolved| {
            self.project().summary_of(
                context_root,
                resolved,
                context_status.as_ref().map(|status| &status.portability),
            )
        });
        Ok(MachineSnapshot {
            plugins,
            doctor,
            marketplaces,
            marketplace_plugins,
            root,
            workspace,
            context_status,
        })
    }
}

impl Project<'_> {
    /// What kind of UZE workspace `cwd` is inside, and the semantic state
    /// of its project/marketplace halves. Total for workspace-shaped
    /// inputs: a malformed `agents.yaml` or `marketplace.json` is reported as a
    /// state (`Invalid`/`InvalidManifest`), never an error — the Overview
    /// exists to show exactly that, not to refuse to run because of it.
    /// The only `Err` is an unresolvable cwd.
    #[tracing::instrument(name = "workspace.summary", skip_all, fields(cwd = %cwd.display()), err)]
    pub fn summary(&self, cwd: &Path) -> Result<OverviewWorkspaceSummary> {
        let resolved = anchor::resolve_anchor(cwd)?;
        let context = self.0.context().inspect(&resolved.root).ok();
        Ok(self.summary_of(
            cwd,
            resolved,
            context.as_ref().map(|status| &status.portability),
        ))
    }

    /// [`summary`](Self::summary), for a caller that already resolved the
    /// workspace and inspected its context.
    fn summary_of(
        &self,
        cwd: &Path,
        resolved: anchor::ResolvedAnchor,
        portability: Option<&Portability>,
    ) -> OverviewWorkspaceSummary {
        let root = resolved.root;
        let declares_project = matches!(resolved.kind, AnchorKind::Consumer | AnchorKind::Hybrid);
        let is_marketplace = matches!(resolved.kind, AnchorKind::Marketplace | AnchorKind::Hybrid);
        OverviewWorkspaceSummary {
            cwd: cwd.to_path_buf(),
            kind: resolved.kind,
            agents_directory_present: root
                .join(uze_core::project_context::AGENTS_DIRECTORY_NAME)
                .is_dir(),
            project: self.project_overview(&root, declares_project, portability),
            marketplace: is_marketplace.then(|| Self::marketplace_overview(&root)),
            root,
        }
    }

    /// The project half — always present, so a directory without
    /// `agents.yaml` still answers "not configured" instead of nothing.
    fn project_overview(
        &self,
        root: &Path,
        declares_project: bool,
        portability: Option<&Portability>,
    ) -> ProjectOverview {
        let plugins = if declares_project {
            self.declared_plugins(root)
        } else {
            DeclaredPlugins::Absent
        };
        let (environment, declared, missing) = match plugins {
            DeclaredPlugins::Present { plugins } if !plugins.is_empty() => {
                let declared = plugins.len();
                let missing: Vec<String> = plugins
                    .into_iter()
                    .filter(DeclaredPluginHealth::is_missing)
                    .map(|plugin| plugin.plugin)
                    .collect();
                let environment = if missing.is_empty() {
                    ProjectEnvironmentState::Ready
                } else {
                    ProjectEnvironmentState::InstallRequired
                };
                (environment, declared, missing)
            }
            // A manifest may declare the workspace's half alone.
            DeclaredPlugins::Present { .. } | DeclaredPlugins::Absent => {
                (ProjectEnvironmentState::NotConfigured, 0, Vec::new())
            }
            // A manifest that does not parse is a real, reported state —
            // never silently "ready" or "not configured".
            DeclaredPlugins::Malformed { .. } => (ProjectEnvironmentState::Invalid, 0, Vec::new()),
        };
        let agents_md = root
            .join(uze_core::project_context::AGENTS_MD_FILE_NAME)
            .is_file();
        // What `agents.yaml` asks for that this machine has not caught up to.
        // The client shows it and offers the action; it never applies it —
        // opening the client must write nothing into a repository somebody
        // is only looking at, and a helpful write is still a write.
        let drift = self
            .0
            .project()
            .plan(root)
            .map(|plan| EnvironmentDrift::from(&plan))
            .unwrap_or_default();
        let environment = if environment == ProjectEnvironmentState::Ready && !drift.is_clear() {
            ProjectEnvironmentState::InstallRequired
        } else {
            environment
        };
        ProjectOverview {
            environment,
            drift,
            context: derive_context(agents_md, portability),
            declared_plugins: declared,
            installed_plugins: declared - missing.len(),
            missing_plugins: missing,
        }
    }

    fn marketplace_overview(root: &Path) -> OverviewMarketplace {
        match super::marketplace_catalogue::read_in_place(root) {
            Ok(super::marketplace_catalogue::Catalogue { manifest, .. }) => {
                let package_count = manifest.plugins.len();
                let invalid_packages = manifest
                    .plugins
                    .iter()
                    .filter(|entry| {
                        marketplace::resolve_entry_source(
                            &manifest,
                            Kind::Plugin,
                            &entry.name,
                            root,
                        )
                        .is_err()
                    })
                    .count();
                OverviewMarketplace {
                    name: Some(manifest.name),
                    package_count,
                    invalid_packages,
                    state: MarketplaceState::Valid,
                }
            }
            Err(_) => OverviewMarketplace {
                name: None,
                package_count: 0,
                invalid_packages: 0,
                state: MarketplaceState::InvalidManifest,
            },
        }
    }
}

/// The Overview's workspace-aware lower section: root, kind, and the
/// semantic project/marketplace projections (whichever the kind implies).
#[derive(Clone, Debug, Serialize)]
pub struct OverviewWorkspaceSummary {
    pub cwd: PathBuf,
    /// Nearest ancestor (or cwd) carrying an anchor; equals `cwd` when no
    /// anchor exists anywhere on the path.
    pub root: PathBuf,
    pub kind: AnchorKind,
    /// Whether the project carries a `.agents/` directory. This is an
    /// observation for contextual clients; the Application owns the file
    /// inspection so presentation never probes project files directly.
    pub agents_directory_present: bool,
    /// Always present — a directory without `agents.yaml` is a legitimate
    /// "not configured" project, not an absence of information.
    pub project: ProjectOverview,
    /// Present for `Marketplace`/`Hybrid` kinds.
    pub marketplace: Option<OverviewMarketplace>,
}

/// The user-facing state of the project half — derived here, rendered
/// verbatim by the TUI. `Ready` means: `agents.yaml` declares plugins,
/// and every one of them is installed in the Store. It deliberately
/// does NOT claim attachment/reconciliation state — that is only provable
/// through per-receipt vendor inspection (the Doctor screen's job).
#[derive(Clone, Debug, Serialize)]
pub struct ProjectOverview {
    pub environment: ProjectEnvironmentState,
    /// Where this machine differs from what the manifest declares.
    pub drift: EnvironmentDrift,
    pub context: ContextState,
    /// Plugins declared by `agents.yaml` (0 when it does not parse).
    pub declared_plugins: usize,
    /// Declared plugins present in the Store.
    pub installed_plugins: usize,
    /// Declared plugins NOT present in the Store. Empty for `Ready`.
    pub missing_plugins: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectEnvironmentState {
    /// The project declares no plugin.
    NotConfigured,
    /// `agents.yaml` exists but cannot be read.
    Invalid,
    /// Declared plugins are not all installed.
    InstallRequired,
    /// Every declared plugin is installed.
    Ready,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContextState {
    /// No `AGENTS.md` and no vendor-only context.
    None,
    /// `AGENTS.md` present and the context is portable across harnesses.
    Ready,
    /// Context exists but is not portable everywhere — a bridge gap, or
    /// vendor-specific files carrying content with no shared `AGENTS.md`.
    Issue,
}

/// The user-facing state of the marketplace half.
#[derive(Clone, Debug, Serialize)]
pub struct OverviewMarketplace {
    /// The marketplace's own declared name, when the manifest parses.
    pub name: Option<String>,
    /// Packages declared by `marketplace.json`.
    pub package_count: usize,
    /// Declared packages whose source directory is missing or escapes the
    /// root — a manifest can be valid JSON while pointing at nothing.
    pub invalid_packages: usize,
    pub state: MarketplaceState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MarketplaceState {
    /// Manifest parses and validates (unique names, right shape).
    Valid,
    /// Manifest is missing, malformed, or structurally invalid.
    InvalidManifest,
}

/// The `ContextState` truth table, pure and testable: `AGENTS.md` presence
/// plus the portability verdict `Context::inspect` produced (or `None` when
/// inspection was unavailable). `Issue` means "context exists but is not
/// portable everywhere" — a bridge gap behind a present `AGENTS.md`, or
/// vendor-specific files carrying content with no shared `AGENTS.md`.
fn derive_context(agents_md: bool, portability: Option<&Portability>) -> ContextState {
    match (agents_md, portability) {
        (true, Some(Portability::Portable)) => ContextState::Ready,
        (true, Some(_)) => ContextState::Issue,
        (true, None) => {
            // Inspection unavailable: the one fact we can still verify is
            // the file itself. "Present", not "portable everywhere".
            ContextState::Ready
        }
        (false, Some(Portability::VendorLocked { .. })) => ContextState::Issue,
        (false, _) => ContextState::None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use uze_core::path::Canonical as _;

    use uze_core::{PackageSource, UzeHome, trust::AlwaysTrust};

    use super::*;

    fn write_plugin(root: &Path, plugin_name: &str) {
        let dir = root.join(plugin_name);
        fs::create_dir_all(dir.join("skills/uze-test")).unwrap();
        fs::write(
            dir.join("plugin.json"),
            format!(r#"{{"name": "{plugin_name}"}}"#),
        )
        .unwrap();
        fs::write(dir.join("skills/uze-test/SKILL.md"), "# Test skill\n").unwrap();
    }

    fn write_manifest(root: &Path, marketplace_name: &str, plugins: &[&str]) {
        fs::create_dir_all(root).unwrap();
        let entries: Vec<String> = plugins
            .iter()
            .map(|name| format!(r#"{{"name": "{name}", "source": "{name}"}}"#))
            .collect();
        fs::write(
            root.join(anchor::MARKETPLACE_MANIFEST_NAME),
            format!(
                r#"{{"name": "{marketplace_name}", "plugins": [{}]}}"#,
                entries.join(",")
            ),
        )
        .unwrap();
    }

    /// Declares `plugins` of `marketplace` in `root`'s `agents.yaml`, with no
    /// `workspace:` block: these fixtures are about the plugin half.
    fn declare(root: &Path, plugins: &[&str], marketplace: &str) {
        let taken: String = plugins
            .iter()
            .map(|plugin| format!("      - {plugin}\n"))
            .collect();
        let text = if taken.is_empty() {
            String::new()
        } else {
            format!(
                "marketplaces:\n  {marketplace}:\n    path: ../{marketplace}\n    plugins:\n{taken}"
            )
        };
        fs::write(root.join(uze_core::manifest::MANIFEST_FILE_NAME), text).unwrap();
    }

    struct Fixture {
        app: UzeApplication,
        _drop_root: PathBuf,
    }

    impl Fixture {
        fn new(label: &str) -> Self {
            let base = uze_testkit::temp::scratch(label);
            let home = base.join("home");
            let app = UzeApplication::new(UzeHome::at(&home), Vec::new());
            Self {
                app,
                _drop_root: base,
            }
        }

        /// Installs as though acquired through marketplace `marketplace` —
        /// what a real `Project::add` install does — so the Store's
        /// package id agrees with what `declare` declared, matching
        /// production behavior instead of the always-`local` shortcut
        /// `Plugins::add` takes for a bare `uze add <path>`.
        fn install_from(&self, source: &Path, marketplace: &str) {
            let materialized = self
                .app
                .plugins()
                .acquire(&PackageSource::Local {
                    path: source.to_path_buf(),
                })
                .unwrap();
            self.app
                .plugins()
                .install_materialized(
                    materialized,
                    marketplace,
                    None,
                    &AlwaysTrust,
                    &uze_core::naming::NoNameCollisionAuthority,
                    uze_core::trust::SourceOrigin::Operator,
                )
                .unwrap();
        }

        fn project(&self, cwd: &Path) -> ProjectOverview {
            self.app.project().summary(cwd).unwrap().project
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self._drop_root);
        }
    }

    // --- Environment semantics ---------------------------------------------

    #[test]
    fn random_directory_is_not_configured_and_no_error() {
        let fx = Fixture::new("none");
        let dir = fx._drop_root.join("random");
        fs::create_dir_all(&dir).unwrap();
        let project = fx.project(&dir);
        assert_eq!(project.environment, ProjectEnvironmentState::NotConfigured);
        assert_eq!(project.context, ContextState::None);
        assert_eq!(project.declared_plugins, 0);
        assert_eq!(project.installed_plugins, 0);
        assert!(project.missing_plugins.is_empty());
    }

    #[test]
    fn agents_md_alone_has_context_but_no_environment() {
        let fx = Fixture::new("agents-md-only");
        let dir = fx._drop_root.join("docs");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("AGENTS.md"), "# hi\n").unwrap();
        let project = fx.project(&dir);
        assert_eq!(project.environment, ProjectEnvironmentState::NotConfigured);
        assert_eq!(project.context, ContextState::Ready);
    }

    #[test]
    fn everything_declared_and_installed_is_ready() {
        let fx = Fixture::new("ready");
        let root = fx._drop_root.join("project");
        let market = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        write_manifest(&market, "test", &["flow", "std"]);
        write_plugin(&market, "flow");
        write_plugin(&market, "std");
        declare(&root, &["flow", "std"], "test");
        fx.install_from(&market.join("flow"), "test");
        fx.install_from(&market.join("std"), "test");

        let project = fx.project(&root);
        assert_eq!(project.environment, ProjectEnvironmentState::Ready);
        assert_eq!(
            (project.declared_plugins, project.installed_plugins),
            (2, 2)
        );
        assert!(project.missing_plugins.is_empty());
    }

    #[test]
    fn nothing_installed_requires_install() {
        let fx = Fixture::new("nothing-installed");
        let root = fx._drop_root.join("project");
        let market = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        write_manifest(&market, "test", &["flow", "std"]);
        write_plugin(&market, "flow");
        write_plugin(&market, "std");
        declare(&root, &["flow", "std"], "test");

        let project = fx.project(&root);
        assert_eq!(
            project.environment,
            ProjectEnvironmentState::InstallRequired
        );
        assert_eq!(project.installed_plugins, 0);
        assert_eq!(project.missing_plugins.len(), 2);
    }

    #[test]
    fn a_partial_install_requires_install_and_reports_which() {
        let fx = Fixture::new("partial");
        let root = fx._drop_root.join("project");
        let market = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        write_manifest(&market, "test", &["flow", "std"]);
        write_plugin(&market, "flow");
        write_plugin(&market, "std");
        declare(&root, &["flow", "std"], "test");
        fx.install_from(&market.join("flow"), "test");

        let project = fx.project(&root);
        assert_eq!(
            project.environment,
            ProjectEnvironmentState::InstallRequired
        );
        assert_eq!(
            (project.declared_plugins, project.installed_plugins),
            (2, 1)
        );
        assert_eq!(project.missing_plugins, vec!["std".to_owned()]);
    }

    #[test]
    fn a_malformed_declaration_is_invalid_never_ready() {
        let fx = Fixture::new("malformed");
        let root = fx._drop_root.join("project");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(uze_core::manifest::MANIFEST_FILE_NAME),
            "marketplaces: [broken",
        )
        .unwrap();

        let project = fx.project(&root);
        assert_eq!(project.environment, ProjectEnvironmentState::Invalid);
        assert_eq!(project.installed_plugins, 0);
    }

    #[test]
    fn a_manifest_that_declares_no_plugin_is_not_configured() {
        let fx = Fixture::new("declares-nothing");
        let root = fx._drop_root.join("project");
        fs::create_dir_all(&root).unwrap();
        declare(&root, &[], "test");

        let project = fx.project(&root);
        assert_eq!(project.environment, ProjectEnvironmentState::NotConfigured);
        assert_eq!(project.declared_plugins, 0);
    }

    #[test]
    fn ready_is_never_emitted_when_a_declared_plugin_is_missing() {
        let fx = Fixture::new("never-ready");
        let root = fx._drop_root.join("project");
        let market = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        write_manifest(&market, "test", &["flow", "std"]);
        write_plugin(&market, "flow");
        write_plugin(&market, "std");

        for installed in [0usize, 1] {
            // Rebuild a fresh fixture per scenario: the Store accumulates.
            let root = fx._drop_root.join(format!("project-{installed}"));
            fs::create_dir_all(&root).unwrap();
            declare(&root, &["flow", "std"], "test");
            if installed > 0 {
                fx.install_from(&market.join("flow"), "test");
            }
            let project = fx.project(&root);
            assert_eq!(
                project.environment,
                ProjectEnvironmentState::InstallRequired,
                "declared-but-missing must never read as Ready (installed={installed})"
            );
        }
    }

    #[test]
    fn context_truth_table_is_exact() {
        use Portability::{NoContext, Portable, VendorLocked};
        // (agents_md, portability) → ContextState, covering every reachable
        // combination plus the inspection-unavailable case.
        assert_eq!(derive_context(false, None), ContextState::None);
        assert_eq!(derive_context(true, None), ContextState::Ready);
        assert_eq!(derive_context(false, Some(&NoContext)), ContextState::None);
        assert_eq!(derive_context(false, Some(&Portable)), ContextState::None);
        assert_eq!(
            derive_context(false, Some(&VendorLocked { files: vec![] })),
            ContextState::Issue
        );
        assert_eq!(derive_context(true, Some(&NoContext)), ContextState::Issue);
        assert_eq!(derive_context(true, Some(&Portable)), ContextState::Ready);
        assert_eq!(
            derive_context(true, Some(&VendorLocked { files: vec![] })),
            ContextState::Issue
        );
    }

    #[test]
    fn context_is_ready_with_agents_md_and_none_without_it() {
        let fx = Fixture::new("context-presence");
        let root = fx._drop_root.join("project");
        fs::create_dir_all(&root).unwrap();
        declare(&root, &[], "test");

        assert_eq!(fx.project(&root).context, ContextState::None);
        fs::write(root.join("AGENTS.md"), "# hi\n").unwrap();
        assert_eq!(fx.project(&root).context, ContextState::Ready);
    }

    // --- Marketplace semantics ---------------------------------------------

    #[test]
    fn marketplace_valid_lists_name_and_package_count() {
        let fx = Fixture::new("market-valid");
        let root = fx._drop_root.join("market");
        fs::create_dir_all(root.join("plugins")).unwrap();
        write_manifest(&root, "acme", &["flow", "std"]);
        write_plugin(&root, "flow");
        write_plugin(&root, "std");

        let summary = fx.app.project().summary(&root).unwrap();
        assert_eq!(summary.kind, AnchorKind::Marketplace);
        let market = summary.marketplace.as_ref().unwrap();
        assert_eq!(market.state, MarketplaceState::Valid);
        assert_eq!(market.name.as_deref(), Some("acme"));
        assert_eq!(market.package_count, 2);
        assert_eq!(market.invalid_packages, 0);
    }

    #[test]
    fn marketplace_invalid_manifest_is_reported_not_errored() {
        let fx = Fixture::new("market-invalid");
        let root = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(anchor::MARKETPLACE_MANIFEST_NAME), "not json").unwrap();

        let summary = fx.app.project().summary(&root).unwrap();
        assert_eq!(summary.kind, AnchorKind::Marketplace);
        let market = summary.marketplace.as_ref().unwrap();
        assert_eq!(market.state, MarketplaceState::InvalidManifest);
        assert_eq!(market.name, None);
    }

    #[test]
    fn marketplace_counts_packages_with_missing_sources() {
        let fx = Fixture::new("market-missing");
        let root = fx._drop_root.join("market");
        fs::create_dir_all(&root).unwrap();
        // "review" is declared but its directory never created.
        write_manifest(&root, "acme", &["flow", "review"]);
        write_plugin(&root, "flow");

        let market = fx
            .app
            .project()
            .summary(&root)
            .unwrap()
            .marketplace
            .unwrap();
        assert_eq!(market.state, MarketplaceState::Valid);
        assert_eq!(market.package_count, 2);
        assert_eq!(market.invalid_packages, 1);
    }

    // --- Kind composition ---------------------------------------------------

    #[test]
    fn hybrid_reports_both_halves() {
        let fx = Fixture::new("hybrid");
        let root = fx._drop_root.join("hybrid");
        fs::create_dir_all(&root).unwrap();
        declare(&root, &["flow", "std"], "test");
        write_manifest(&root, "acme", &["flow", "std"]);
        write_plugin(&root, "flow");
        write_plugin(&root, "std");

        let summary = fx.app.project().summary(&root).unwrap();
        assert_eq!(summary.kind, AnchorKind::Hybrid);
        assert!(summary.project.environment != ProjectEnvironmentState::Ready);
        assert_eq!(
            summary.project.environment,
            ProjectEnvironmentState::InstallRequired
        );
        assert!(summary.marketplace.is_some());
    }

    #[test]
    fn nested_workspace_resolves_nearest() {
        let fx = Fixture::new("nested");
        let outer = fx._drop_root.join("marketplace");
        let inner = outer.join("plugins/consumer");
        fs::create_dir_all(inner.join("src")).unwrap();
        write_manifest(&outer, "acme", &[]);
        declare(&inner, &["flow"], "test");

        let summary = fx.app.project().summary(&inner.join("src")).unwrap();
        assert_eq!(summary.kind, AnchorKind::Consumer);
        assert_eq!(summary.root, inner.canonical().unwrap());
        assert_eq!(
            summary.project.environment,
            ProjectEnvironmentState::InstallRequired
        );
        assert!(summary.marketplace.is_none());
    }
}
