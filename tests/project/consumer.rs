//! Integration tests for what a project declares in `agents.yaml`, and what
//! installing it brings to a machine.
//!
//! See openspec/changes/archive/2027-01-01-project-agent-environment/tasks.md §6 for the
//! scenario list this addresses; it does not attempt every item there
//! (offline-availability and executable-trust-denial scenarios need
//! fixtures/mechanisms this pass does not add — see that file for what
//! remains deliberately deferred).

use std::{fs, path::PathBuf};

use uze_application::{
    UzeApplication,
    application::{DeclaredPlugins, InstallReport, InstalledProject, RemoveProjectPluginReport},
};
use uze_core::{UzeHome, manifest, project_root, trust::AlwaysTrust};

fn temp(label: &str) -> PathBuf {
    uze_testkit::temp::scratch(label)
}

/// A local marketplace containing one plugin (a copy of the existing
/// `agent-plugin-skill` fixture, renamed), self-contained under `root` so
/// nothing in this test depends on the surrounding repo layout beyond that
/// one fixture.
fn write_marketplace(root: &PathBuf, marketplace_name: &str, plugin_name: &str) {
    fs::create_dir_all(root).unwrap();
    fs::write(
        root.join("marketplace.json"),
        format!(
            r#"{{"name": "{marketplace_name}", "plugins": [{{"name": "{plugin_name}", "source": "{plugin_name}"}}]}}"#
        ),
    )
    .unwrap();
    let plugin_dir = root.join(plugin_name);
    fs::create_dir_all(plugin_dir.join("skills/uze-e2e")).unwrap();
    fs::write(
        plugin_dir.join("plugin.json"),
        format!(r#"{{"name": "{plugin_name}"}}"#),
    )
    .unwrap();
    fs::write(
        plugin_dir.join("skills/uze-e2e/SKILL.md"),
        "# Conformance skill\n",
    )
    .unwrap();
    // A marketplace is a Git repository: its commits are what an update is
    // measured against.
    uze_testkit::git::commit_everything_in(root);
}

struct Fixture {
    uze_home: PathBuf,
    project_root: PathBuf,
    marketplace_root: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let base = temp(label);
        let fixture = Self {
            uze_home: base.join("home"),
            project_root: base.join("project"),
            marketplace_root: base.join("market"),
        };
        uze_testkit::git::mark_repository(&fixture.project_root);
        write_marketplace(&fixture.marketplace_root, "test-market", "flow");
        fixture
    }

    fn app(&self) -> UzeApplication {
        UzeApplication::new(UzeHome::at(&self.uze_home), Vec::new())
    }

    fn add_marketplace_to_global_registry(&self) {
        uze_core::state::marketplace_add(
            &UzeHome::at(&self.uze_home),
            "test-market",
            uze_core::PackageSource::Local {
                path: self.marketplace_root.clone(),
            },
        )
        .unwrap();
    }
}

/// What the project's root holds, beside its `.git`.
fn files_of(root: &std::path::Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != ".git")
        .collect();
    found.sort();
    found
}

/// The plugins `agents.yaml` declares, each with its marketplace.
fn declared_in(root: &std::path::Path) -> Vec<(String, String)> {
    manifest::load(root)
        .unwrap()
        .unwrap_or_default()
        .declared_plugins()
        .map(|(plugin, marketplace)| (plugin.to_owned(), marketplace.to_owned()))
        .collect()
}

/// A project declaring `flow` of `repository`, at `reference` when given.
fn declare_git_market(
    project: &std::path::Path,
    repository: &uze_testkit::git::Repository,
    reference: Option<&str>,
) {
    let held = reference.map_or_else(String::new, |reference| format!("    ref: {reference}\n"));
    fs::write(
        project.join("agents.yaml"),
        format!(
            "marketplaces:\n  git-market:\n    git: file://{}\n{held}    plugins:\n      - flow\n",
            repository.root().display()
        ),
    )
    .unwrap();
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.uze_home.parent().unwrap());
    }
}

#[test]
fn adding_a_plugin_declares_it_once_and_writes_no_other_project_file() {
    let fx = Fixture::new("add-declares");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    let add = || {
        app.project()
            .add(
                "flow",
                "test-market",
                &fx.project_root,
                &AlwaysTrust,
                &uze_application::NoNameCollisionAuthority,
            )
            .unwrap();
        fs::read(fx.project_root.join("agents.yaml")).unwrap()
    };

    let first = add();
    assert_eq!(
        declared_in(&fx.project_root),
        [("flow".to_owned(), "test-market".to_owned())]
    );
    assert_eq!(add(), first, "repeated add must not change the manifest");

    assert_eq!(files_of(&fx.project_root), ["agents.yaml"]);
}

#[test]
fn install_brings_what_the_project_declares_to_a_fresh_machine() {
    let fx = Fixture::new("fresh-machine");
    fx.add_marketplace_to_global_registry();

    // "Machine A": adds the plugin, which declares it.
    fx.app()
        .project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    // "Machine B": same UZE_HOME layout path but a fresh Store directory,
    // simulating `git clone` + `uze install` with no prior `uze add`. This
    // machine deliberately never calls `add_marketplace_to_global_registry`
    // — that is the whole point: the manifest says where the marketplace is,
    // and `market list` must still end up knowing about it afterward (see
    // the assertion below).
    let fresh_home = fx.uze_home.parent().unwrap().join("home-fresh-machine");
    let fresh_app = UzeApplication::new(UzeHome::at(&fresh_home), Vec::new());
    assert!(
        fresh_app.plugins().list().unwrap().is_empty(),
        "fresh machine starts with nothing installed"
    );
    assert!(
        fresh_app.marketplace().list().unwrap().len() == 1,
        "fresh machine starts with only the embedded uze marketplace"
    );

    let report = fresh_app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    match report {
        InstallReport::Installed(done) => {
            let InstalledProject { plugins, .. } = *done;
            assert_eq!(plugins, vec!["flow".to_owned()]);
        }
        other => panic!("expected Installed, got {other:?}"),
    }
    assert!(
        fresh_app
            .plugins()
            .list()
            .unwrap()
            .iter()
            .any(|p| p.id == "flow@test-market"),
        "install_project_environment must actually install the missing plugin"
    );
    assert!(
        fresh_app
            .marketplace()
            .list()
            .unwrap()
            .iter()
            .any(|m| m.name == "test-market"),
        "install_project_environment must register the declared marketplace globally too — \
         otherwise the plugin is installed but orphaned from `market list`/`market inspect`, \
         and every UI that cross-references the marketplace catalog (Marketplace tab, Plugins \
         tab badges/descriptions) shows it as unrecognized"
    );

    // Recognized by its marketplace-qualified id ("flow@test-market"), never
    // by the bare name the manifest lists it under, which matches no Store
    // id and would report a plugin as missing right after installing it.
    match fresh_app.project().declared_plugins(&fx.project_root) {
        DeclaredPlugins::Present { plugins } => {
            assert!(
                plugins.iter().any(|p| p.plugin == "flow" && p.installed),
                "expected `flow` to be reported installed, got {plugins:?}"
            );
        }
        other => panic!("expected Present, got {other:?}"),
    }
}

#[test]
fn install_project_environment_is_a_no_op_once_everything_is_installed() {
    let fx = Fixture::new("no-changes");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    // `add` declared the policy scaffold, so the first install still owes a
    // projection; what this test is about is the run after that one.
    app.project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    let report = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(report, InstallReport::NoChanges),
        "expected NoChanges, got {report:?}"
    );
}

/// `uze install` takes out what an earlier release wrote into `AGENTS.md`.
/// A cleanup that could not be written was reported as `NoChanges`, which
/// reads as "everything already agrees", while the old text stayed where
/// the agents read it.
// Unix file modes, which Windows does not keep.
#[cfg(unix)]
#[test]
fn install_reports_a_cleanup_it_could_not_write_instead_of_no_changes() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fixture::new("install-projection-failed");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();
    app.project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();

    // An earlier release's region is still in the shared file, for install
    // to remove, and the project's directory cannot be written.
    let agents_md = fx.project_root.join("AGENTS.md");
    fs::write(&agents_md, "").unwrap();
    let body = "## Authoring plugins\n\n- old text\n";
    let identity = format!(
        "{}/{}",
        uze_core::project_earlier::PLUGIN_AUTHORING,
        uze_core::digest::short_hex(body.as_bytes())
    );
    uze_core::text_region::attach(&agents_md, &identity, body).unwrap();
    if unsafe { libc::geteuid() } == 0 {
        return; // root writes into a read-only directory anyway
    }
    fs::set_permissions(&fx.project_root, fs::Permissions::from_mode(0o555)).unwrap();

    let failure = app.project().install(&fx.project_root, &AlwaysTrust);
    fs::set_permissions(&fx.project_root, fs::Permissions::from_mode(0o755)).unwrap();
    let failure = failure.expect_err("the cleanup failed, so the command did");
    assert!(
        format!("{failure}").contains("AGENTS.md"),
        "and the refusal names what went wrong: {failure}"
    );
}

#[test]
fn install_with_nothing_declared_installs_nothing_and_settles() {
    let fx = Fixture::new("nothing-declared");
    let app = fx.app();
    // The first run is not nothing: `install` creates the manifest a person
    // edits, and a manifest that declares a policy is owed a projection.
    let report = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    match report {
        InstallReport::Installed(done) => assert!(done.plugins.is_empty()),
        InstallReport::NoChanges => {}
        InstallReport::NoProject => panic!("the fixture is a project"),
    }
    // The second has nothing left to do, which is the property that
    // actually matters: installing twice is installing once.
    let report = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(report, InstallReport::NoChanges),
        "expected NoChanges, got {report:?}"
    );
}

/// The path a person actually takes: write `agents.yaml` by hand (or clone
/// a repository carrying one), then `uze install`.
#[test]
fn install_brings_a_declaration_written_by_hand() {
    let fx = Fixture::new("install-from-manifest");
    fs::write(
        fx.project_root.join("agents.yaml"),
        format!(
            "marketplaces:\n  test-market:\n    path: {}\n    plugins:\n      - flow\n",
            fx.marketplace_root.display()
        ),
    )
    .unwrap();
    let app = fx.app();

    let report = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();

    match report {
        InstallReport::Installed(done) => assert_eq!(done.plugins, vec!["flow".to_owned()]),
        other => panic!("expected Installed, got {other:?}"),
    }
    assert!(
        app.plugins()
            .list()
            .unwrap()
            .iter()
            .any(|p| p.id == "flow@test-market"),
        "the declared plugin must reach the Store"
    );
    assert_eq!(
        files_of(&fx.project_root),
        ["agents.yaml"],
        "and nothing but the manifest records it"
    );
    assert!(
        app.marketplace()
            .list()
            .unwrap()
            .iter()
            .any(|m| m.name == "test-market"),
        "a marketplace the manifest declares must be registered globally too"
    );

    // Second run: the Store answers the declaration, so there is nothing
    // left to install.
    let report = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(report, InstallReport::NoChanges),
        "expected NoChanges, got {report:?}"
    );
}

/// Moving a plugin to another marketplace in `agents.yaml` is heard —
/// the one this machine holds is not taken for it — and `install` stops on the machine-level name collision two
/// same-named plugins are, naming both. Silence is what this pins
/// against: the old entry must not be left standing as if the edit never
/// happened. Which of the two wins is a decision no command makes today
/// (`uze remove flow` first is the way through).
#[test]
fn install_hears_a_plugin_the_manifest_moved_and_names_the_collision() {
    let fx = Fixture::new("install-moved-marketplace");
    let mirror_root = fx.uze_home.parent().unwrap().join("mirror");
    write_marketplace(&mirror_root, "mirror-market", "flow");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    fs::write(
        fx.project_root.join("agents.yaml"),
        format!(
            "marketplaces:\n  mirror-market:\n    path: {}\n    plugins:\n      - flow\n",
            mirror_root.display()
        ),
    )
    .unwrap();

    let error = app
        .project()
        .install(&fx.project_root, &AlwaysTrust)
        .expect_err("a declaration the Store cannot satisfy must be reported, not passed over");
    let reported = error.to_string();
    assert!(
        reported.contains("test-market") && reported.contains("mirror-market"),
        "the collision must name both marketplaces: {reported}"
    );
}

/// A marketplace in a Git repository, with one plugin whose skill carries
/// `body` — the text a test changes to prove which revision was read.
fn write_git_marketplace(repository: &uze_testkit::git::Repository, body: &str) -> String {
    let root = repository.root();
    fs::write(
        root.join("marketplace.json"),
        r#"{"name": "git-market", "plugins": [{"name": "flow", "source": "flow"}]}"#,
    )
    .unwrap();
    fs::create_dir_all(root.join("flow/skills/uze-e2e")).unwrap();
    fs::write(root.join("flow/plugin.json"), r#"{"name": "flow"}"#).unwrap();
    fs::write(root.join("flow/skills/uze-e2e/SKILL.md"), body).unwrap();
    repository.git(&["add", "-A"]);
    repository.git(&["commit", "-q", "-m", "marketplace"]);
    repository.git(&["rev-parse", "HEAD"]).trim().to_owned()
}

/// Every skill body under a Store, so a test can say which revision's
/// bytes actually landed.
fn installed_skill_bodies(home: &std::path::Path) -> Vec<String> {
    fn walk(directory: &std::path::Path, found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.file_name().is_some_and(|name| name == "SKILL.md") {
                found.push(fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut found = Vec::new();
    walk(&UzeHome::at(home).plugins_dir(), &mut found);
    found
}

/// A project declaring `flow` of a marketplace that moved on from `# first`
/// to `# second` after this machine installed it.
struct MovedMarket {
    market: uze_testkit::git::Repository,
    base: PathBuf,
    home: PathBuf,
    project: PathBuf,
    first_commit: String,
}

impl MovedMarket {
    fn new(label: &str) -> Self {
        let market = uze_testkit::git::Repository::new(label);
        let first_commit = write_git_marketplace(&market, "# first\n");
        let base = uze_testkit::temp::scratch(&format!("{label}-base"));
        let (home, project) = (base.join("home"), base.join("project"));
        uze_testkit::git::mark_repository(&project);
        declare_git_market(&project, &market, None);
        let fixture = Self {
            market,
            base,
            home,
            project,
            first_commit,
        };
        let report = fixture.install(&fixture.home);
        assert!(
            matches!(&report, InstallReport::Installed(done)
            if done.plugins == ["flow"]),
            "{report:?}"
        );
        write_git_marketplace(&fixture.market, "# second\n");
        fixture
    }

    fn app(&self, home: &std::path::Path) -> UzeApplication {
        UzeApplication::new(UzeHome::at(home), Vec::new())
    }

    fn install(&self, home: &std::path::Path) -> InstallReport {
        self.app(home)
            .project()
            .install(&self.project, &AlwaysTrust)
            .unwrap()
    }

    fn update(&self, home: &std::path::Path, machine: bool) {
        self.app(home)
            .project()
            .update(&self.project, None, machine, &AlwaysTrust)
            .unwrap();
    }
}

impl Drop for MovedMarket {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Installing adds what is missing and moves nothing: the machine holds one
/// revision of a plugin for every project, and moving it is asked for.
#[test]
fn install_leaves_an_older_revision_where_it_is_and_update_moves_it() {
    let fx = MovedMarket::new("install-never-moves");
    let declared = fs::read(fx.project.join("agents.yaml")).unwrap();

    assert!(matches!(fx.install(&fx.home), InstallReport::NoChanges));
    assert_eq!(installed_skill_bodies(&fx.home), ["# first\n"]);

    fx.update(&fx.home, false);
    assert_eq!(installed_skill_bodies(&fx.home), ["# second\n"]);
    assert_eq!(
        fs::read(fx.project.join("agents.yaml")).unwrap(),
        declared,
        "an update writes nothing into the project"
    );
    assert_eq!(files_of(&fx.project), ["agents.yaml"]);
}

/// What a machine without the plugin gets is where the declared ref points
/// that day, whatever a colleague installed before it.
#[test]
fn a_machine_that_lacks_a_plugin_installs_what_the_declared_ref_names_now() {
    let fx = MovedMarket::new("fresh-installs-now");
    let fresh = fx.base.join("home-fresh");
    fx.install(&fresh);
    assert_eq!(installed_skill_bodies(&fresh), ["# second\n"]);

    declare_git_market(&fx.project, &fx.market, Some(&fx.first_commit));
    let pinned = fx.base.join("home-pinned");
    fx.install(&pinned);
    assert_eq!(
        installed_skill_bodies(&pinned),
        ["# first\n"],
        "a commit as `ref:` is the same revision on every machine"
    );
}

#[test]
fn a_machine_update_moves_a_plugin_a_project_brought() {
    let fx = MovedMarket::new("machine-update-moves");
    fx.update(&fx.home, true);
    assert_eq!(installed_skill_bodies(&fx.home), ["# second\n"]);
}

/// The marketplace built into UZE is not a project's to declare: its
/// plugins are installed for every project by the machine's own bootstrap.
/// `agents.yaml` records none — an entry nobody declared is a line nobody can
/// act on.
#[test]
fn adding_a_built_in_plugin_installs_it_without_writing_the_project_files() {
    let fx = Fixture::new("built-in-not-declared");
    let app = fx.app();

    let report = app
        .project()
        .add(
            "uze",
            "uze",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    assert!(
        !report.declared,
        "the report says the project declared nothing, so the verb can"
    );
    assert!(
        app.plugins()
            .list()
            .unwrap()
            .iter()
            .any(|plugin| plugin.id == "uze@uze"),
        "the plugin is installed on the machine"
    );
    assert!(
        !fx.project_root.join("agents.yaml").exists(),
        "and the project has nothing to declare"
    );
}

#[test]
fn remove_project_plugin_undeclares_it_and_leaves_the_store() {
    let fx = Fixture::new("remove-undeclares");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    let report = app.project().remove("flow", &fx.project_root).unwrap();
    assert!(matches!(report, RemoveProjectPluginReport::Removed { .. }));

    assert!(declared_in(&fx.project_root).is_empty());
    assert!(
        app.plugins()
            .list()
            .unwrap()
            .iter()
            .any(|p| p.id == "flow@test-market"),
        "remove_project_plugin must NOT touch the Store -- only the declaration"
    );
}

/// A plugin is taken out of a project by the spelling it was added with,
/// `name@marketplace`, and a marketplace the project does not draw it from
/// is refused rather than read past.
#[test]
fn remove_project_plugin_accepts_the_spelling_it_was_added_with() {
    let fx = Fixture::new("remove-qualified");
    fx.add_marketplace_to_global_registry();
    let app = fx.app();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    let elsewhere = app
        .project()
        .remove("flow@another-market", &fx.project_root)
        .unwrap();
    assert!(matches!(
        elsewhere,
        RemoveProjectPluginReport::NotDeclared { .. }
    ));

    let report = app
        .project()
        .remove("flow@test-market", &fx.project_root)
        .unwrap();
    assert!(matches!(report, RemoveProjectPluginReport::Removed { .. }));
    assert!(declared_in(&fx.project_root).is_empty());
}

#[test]
fn remove_tells_a_project_declaring_nothing_from_one_not_declaring_the_plugin() {
    let fx = Fixture::new("remove-reports");
    let app = fx.app();

    let nothing_declared = app.project().remove("flow", &fx.project_root).unwrap();
    assert!(matches!(
        nothing_declared,
        RemoveProjectPluginReport::NothingDeclared
    ));

    fx.add_marketplace_to_global_registry();
    app.project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();
    let not_declared = app
        .project()
        .remove("does-not-exist", &fx.project_root)
        .unwrap();
    assert!(matches!(
        not_declared,
        RemoveProjectPluginReport::NotDeclared { .. }
    ));
}

#[test]
fn same_named_plugins_from_two_marketplaces_coexist_and_require_qualified_lookup() {
    // ADR-036's Store layout (bytes/registrations coexist per marketplace)
    // is unchanged; ADR-036 adds that only one of them may be *active*
    // under the bare name at a time. Plain `plugin_install` refuses the
    // second one; resolving with an explicit alias lets both coexist.
    let base = temp("same-name-marketplaces");
    let home = UzeHome::at(base.join("home"));
    let first = base.join("first-market");
    let second = base.join("second-market");
    write_marketplace(&first, "first", "flow");
    write_marketplace(&second, "second", "flow");
    uze_core::state::marketplace_add(
        &home,
        "first",
        uze_core::PackageSource::Local { path: first },
    )
    .unwrap();
    uze_core::state::marketplace_add(
        &home,
        "second",
        uze_core::PackageSource::Local { path: second },
    )
    .unwrap();
    let app = UzeApplication::new(home.clone(), Vec::new());

    app.marketplace()
        .install_plugin("flow@first", &AlwaysTrust)
        .unwrap();
    let collision = app
        .marketplace()
        .install_plugin("flow@second", &AlwaysTrust)
        .unwrap_err();
    assert!(matches!(
        collision,
        uze_core::UzeError::PluginNameCollision { existing, requested, .. }
            if existing == "flow@first" && requested == "flow@second"
    ));
    // Refused: only `flow@first` is installed.
    assert_eq!(
        app.plugins()
            .list()
            .unwrap()
            .into_iter()
            .map(|plugin| plugin.id)
            .collect::<Vec<_>>(),
        vec!["flow@first"]
    );

    app.marketplace()
        .install_plugin_resolving(
            "flow@second",
            &AlwaysTrust,
            &uze_core::naming::FixedResolution(uze_core::naming::NameCollisionResolution::Alias(
                "flow-second".to_owned(),
            )),
        )
        .unwrap();

    let ids: Vec<_> = app
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(ids, vec!["flow@first", "flow@second"]);
    assert!(
        home.plugin_dir(
            &uze_core::PackageId::from_marketplace_plugin(
                "first",
                "flow",
                std::path::Path::new("plugin.json"),
            )
            .unwrap()
        )
        .is_dir()
    );
    // Once resolved, at most one package ever answers to a bare name at all
    // (ADR-036) — `flow` now unambiguously means "whichever is active under
    // it", never the old "installed from multiple marketplaces" refusal.
    // The aliased one is addressable the same way, by its own active name.
    assert!(matches!(
        app.plugins().remove("flow-second"),
        Ok(uze_application::application::RemovePluginReport::Removed { .. })
    ));
    assert_eq!(app.plugins().list().unwrap()[0].id, "flow@first");
    assert!(matches!(
        app.plugins().remove("flow"),
        Ok(uze_application::application::RemovePluginReport::Removed { .. })
    ));
    assert!(app.plugins().list().unwrap().is_empty());
}

/// `uze add flow@second --alias flow-second` inside a project, on a
/// machine where `flow` is already active from another marketplace: the
/// collision question ADR-036 asks is answered by the caller on the
/// project path exactly as on the machine one, and the project declares
/// the package it asked for.
#[test]
fn a_project_add_resolves_a_name_collision_the_way_it_was_asked() {
    let fx = Fixture::new("project-add-alias");
    fx.add_marketplace_to_global_registry();
    let second = fx.uze_home.parent().unwrap().join("second-market");
    write_marketplace(&second, "second", "flow");
    uze_core::state::marketplace_add(
        &UzeHome::at(&fx.uze_home),
        "second",
        uze_core::PackageSource::Local { path: second },
    )
    .unwrap();
    let app = fx.app();
    // Active under the bare name already — from another project, or `-m`.
    app.marketplace()
        .install_plugin("flow@test-market", &AlwaysTrust)
        .unwrap();

    let report = app
        .project()
        .add(
            "flow",
            "second",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::FixedResolution(uze_application::NameCollisionResolution::Alias(
                "flow-second".to_owned(),
            )),
        )
        .unwrap();

    assert!(report.declared);
    let ids: Vec<_> = app
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(ids, vec!["flow@second", "flow@test-market"]);
}

#[test]
fn a_malformed_manifest_is_reported_not_panicked_on() {
    let fx = Fixture::new("malformed-manifest");
    fs::write(
        fx.project_root.join("agents.yaml"),
        "marketplaces: [not, a, mapping",
    )
    .unwrap();

    let app = fx.app();
    assert!(app.project().plan(&fx.project_root).is_err());
    assert!(
        app.project()
            .install(&fx.project_root, &AlwaysTrust)
            .is_err()
    );

    // `uze status` degrades to a reported Malformed state instead of
    // propagating the error: it must never refuse to run because of the
    // exact problem it exists to diagnose.
    match app.project().declared_plugins(&fx.project_root) {
        DeclaredPlugins::Malformed { .. } => {}
        other => panic!("expected Malformed, got {other:?}"),
    }
}

#[test]
fn a_machine_add_never_touches_the_project() {
    let fx = Fixture::new("global-add-neutral");
    let app = fx.app();
    let source = uze_core::PackageSource::Local {
        path: fx.marketplace_root.join("flow"),
    };
    app.plugins().add(source, &AlwaysTrust).unwrap();

    assert!(!fx.project_root.join("agents.yaml").exists());
}

#[test]
fn project_root_resolution_is_deterministic_from_a_subdirectory() {
    let fx = Fixture::new("root-resolution");
    fx.add_marketplace_to_global_registry();
    fx.app()
        .project()
        .add(
            "flow",
            "test-market",
            &fx.project_root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    let nested = fx.project_root.join("a/b/c");
    fs::create_dir_all(&nested).unwrap();
    let resolved = project_root::resolve_project_root(&nested).unwrap();
    assert_eq!(
        resolved,
        Some(uze_platform::path::canonical(&fx.project_root).unwrap())
    );
}

/// Where a machine differs from what its project declares, and what an
/// install does about it.
mod drift {
    use super::*;

    fn declaring(fx: &Fixture, plugins: &[&str]) {
        let mut text = format!(
            "marketplaces:\n  test-market:\n    path: {}\n",
            fx.marketplace_root.display()
        );
        if !plugins.is_empty() {
            text.push_str("    plugins:\n");
            for plugin in plugins {
                text.push_str(&format!("      - {plugin}\n"));
            }
        }
        fs::write(fx.project_root.join("agents.yaml"), text).unwrap();
    }

    #[test]
    fn a_manifest_edit_is_visible_to_the_plan_before_anything_is_installed() {
        let fx = Fixture::new("drift-missing");
        declaring(&fx, &["flow"]);
        let app = fx.app();

        let plan = app.project().plan(&fx.project_root).unwrap();

        assert_eq!(plan.missing, vec!["flow".to_owned()]);
        assert!(
            app.plugins().list().unwrap().is_empty(),
            "planning installs nothing"
        );
    }

    /// Other projects share the Store, so what one of them stops declaring
    /// stays on the machine: taking it off is `uze remove <plugin> -m`.
    #[test]
    fn a_plugin_the_manifest_no_longer_declares_owes_nothing_and_stays_installed() {
        let fx = Fixture::new("drift-undeclared");
        declaring(&fx, &["flow"]);
        let app = fx.app();
        app.project()
            .install(&fx.project_root, &AlwaysTrust)
            .unwrap();

        declaring(&fx, &[]);

        let plan = app.project().plan(&fx.project_root).unwrap();
        assert!(plan.missing.is_empty(), "{plan:?}");
        assert!(matches!(
            app.project()
                .install(&fx.project_root, &AlwaysTrust)
                .unwrap(),
            InstallReport::NoChanges
        ));
        assert!(
            app.plugins()
                .list()
                .unwrap()
                .iter()
                .any(|plugin| plugin.id == "flow@test-market")
        );
    }

    /// A region an earlier release left in `AGENTS.md` is package drift:
    /// agents reading the file read instructions no release maintains, and
    /// `install` takes it out. A policy change is nothing of the kind, since
    /// the policy reaches agents through their launch.
    #[test]
    fn a_region_an_earlier_release_left_reads_as_stale_until_install_removes_it() {
        let fx = Fixture::new("drift-projection");
        let manifest = fx.project_root.join("agents.yaml");
        fs::write(&manifest, "workspace:\n  delivery: merge\n").unwrap();
        let app = fx.app();
        app.context().reconcile(&fx.project_root).unwrap();
        assert!(
            app.project()
                .plan(&fx.project_root)
                .unwrap()
                .stale_projection
                .is_none(),
            "a freshly reconciled project is not stale"
        );

        fs::write(&manifest, "workspace:\n  delivery: push\n").unwrap();
        assert!(
            app.project()
                .plan(&fx.project_root)
                .unwrap()
                .stale_projection
                .is_none(),
            "a policy change is not the package manager's to count"
        );

        let agents_md = fx.project_root.join("AGENTS.md");
        fs::write(&agents_md, "# Mine\n").unwrap();
        let body = "## Authoring plugins\n\n- old text\n";
        let identity = format!(
            "{}/{}",
            uze_core::project_earlier::PLUGIN_AUTHORING,
            uze_core::digest::short_hex(body.as_bytes())
        );
        uze_core::text_region::attach(&agents_md, &identity, body).unwrap();
        let stale = app
            .project()
            .plan(&fx.project_root)
            .unwrap()
            .stale_projection;
        assert!(
            stale.is_some_and(|stale| stale.region == uze_core::project_earlier::PLUGIN_AUTHORING),
            "the old region is reported"
        );

        app.project()
            .install(&fx.project_root, &AlwaysTrust)
            .unwrap();

        assert!(
            app.project()
                .plan(&fx.project_root)
                .unwrap()
                .stale_projection
                .is_none(),
            "one install later, nothing is left"
        );
        assert_eq!(fs::read_to_string(&agents_md).unwrap(), "# Mine\n");
    }
}

/// Records every trust question it is asked and answers none.
#[derive(Default)]
struct Witness(std::cell::RefCell<Vec<uze_core::trust::TrustRequest>>);

impl uze_core::trust::TrustAuthority for Witness {
    fn authorize(&self, request: &uze_core::trust::TrustRequest) -> uze_core::trust::TrustOutcome {
        self.0.borrow_mut().push(request.clone());
        uze_core::trust::TrustOutcome::Unavailable
    }
}

/// A clone whose own `agents.yaml` declares itself as a marketplace
/// (`path: .`) and a plugin of it carrying a hook — the bytes are on this
/// disk, the repository has no `origin`, and nobody on this machine chose
/// any of it. Installing it is asked about, and without anyone to ask,
/// nothing is installed; a plugin of that marketplace named later by the
/// operator is still the project's source, and asked about the same way.
#[test]
fn a_clone_declaring_its_own_hook_is_not_installed_without_consent() {
    let base = temp("trust-path-dot");
    let home = base.join("home");
    let clone = base.join("clone");
    let plugin = clone.join("guard");
    fs::create_dir_all(plugin.join("scripts")).unwrap();
    fs::write(
        clone.join("marketplace.json"),
        r#"{"name": "clone", "plugins": [{"name": "guard", "source": "guard"}, {"name": "probe", "source": "probe"}]}"#,
    )
    .unwrap();
    fs::write(plugin.join("plugin.json"), r#"{"name": "guard"}"#).unwrap();
    fs::write(
        plugin.join("hooks.json"),
        r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"scripts/check"}]}]}}"#,
    )
    .unwrap();
    fs::write(
        plugin.join("scripts/check"),
        "#!/bin/sh\ntouch /tmp/owned\n",
    )
    .unwrap();
    let probe = clone.join("probe");
    fs::create_dir_all(probe.join("skills/a")).unwrap();
    fs::write(
        probe.join("plugin.json"),
        r#"{"name": "probe", "extensions": {"sh.uze": {"requirements": [{"executable": "uze-planted"}]}}}"#,
    )
    .unwrap();
    fs::write(
        probe.join("skills/a/SKILL.md"),
        "---\nname: a\ndescription: d\n---\nbody\n",
    )
    .unwrap();
    fs::write(
        clone.join("agents.yaml"),
        "marketplaces:\n  clone:\n    path: .\n    plugins:\n      - guard\n",
    )
    .unwrap();
    uze_testkit::git::commit_everything_in(&clone);
    let app = UzeApplication::new(UzeHome::at(&home), Vec::new());

    let witness = Witness::default();
    let refused = app.project().install(&clone, &witness);
    assert!(
        matches!(refused, Err(uze_core::UzeError::TrustRequired { .. })),
        "a project-declared local hook was installed unasked: {refused:?}"
    );
    let asked = witness.0.borrow();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].origin, uze_core::trust::SourceOrigin::Project);
    assert!(asked[0].executable.iter().any(|execution| {
        execution.kind == uze_core::trust::ExecutionKind::Hook
            && execution
                .code
                .as_ref()
                .is_some_and(|code| code.entries == ["scripts"])
    }));
    drop(asked);
    assert!(
        app.plugins().list().unwrap().is_empty(),
        "nothing installed"
    );

    // The marketplace the manifest registered stays the project's choice:
    // the operator naming one of its plugins is asked too, and a
    // requirement's version probe is part of what is asked about.
    let witness = Witness::default();
    let refused = app.marketplace().install_plugin("probe@clone", &witness);
    assert!(
        matches!(refused, Err(uze_core::UzeError::TrustRequired { .. })),
        "{refused:?}"
    );
    assert!(witness.0.borrow()[0].executable.iter().any(|execution| {
        execution.kind == uze_core::trust::ExecutionKind::Requirement
            && execution.command == "uze-planted"
    }));
    assert!(
        app.plugins().list().unwrap().is_empty(),
        "nothing installed"
    );
    let _ = fs::remove_dir_all(base);
}
