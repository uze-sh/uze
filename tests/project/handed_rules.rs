//! What a checkout is handed from outside it, as the product records it: a
//! dots' rules and its plugins' in that dots' projects, and the
//! person's own plugins' everywhere else. The dots here is made by hand.

use std::{fs, path::PathBuf};

use uze_application::{
    NoNameCollisionAuthority, UzeApplication,
    application::{UpdatePluginReport, launch_rules},
};
use uze_core::{UzeHome, digest::sha256, trust::AlwaysTrust};
use uze_testkit::{
    git::{commit_everything_in, isolated_git_in},
    temp::TempDir,
};

const UI: &str = "---\ntrigger: glob\nglobs: **/ui/**\n---\nUse the tokens.\n";
const LANGUAGE: &str = "---\ntrigger: always_on\n---\nWrite in English.\n";

struct World {
    scratch: TempDir,
    home: UzeHome,
    app: UzeApplication,
}

impl World {
    /// A machine that registered a marketplace whose plugins, `web` and
    /// `mine`, each ship one rule.
    fn new(label: &str) -> Self {
        let scratch = TempDir::new(label);
        let market = scratch.join("market");
        fs::create_dir_all(scratch.join("anywhere")).unwrap();
        for plugin in ["web", "mine"] {
            fs::create_dir_all(market.join(plugin).join("rules")).unwrap();
            fs::write(
                market.join(plugin).join("plugin.json"),
                format!(r#"{{"name": "{plugin}"}}"#),
            )
            .unwrap();
            fs::write(market.join(plugin).join("rules/ui.md"), UI).unwrap();
        }
        fs::write(
            market.join("marketplace.json"),
            r#"{"name": "acme", "plugins": [{"name": "web", "source": "web"}, {"name": "mine", "source": "mine"}]}"#,
        )
        .unwrap();
        commit_everything_in(&market);
        let home = UzeHome::at(scratch.join("uze"));
        uze_core::state::marketplace_add(
            &home,
            "acme",
            uze_core::PackageSource::Local { path: market },
        )
        .unwrap();
        Self {
            app: UzeApplication::new(home.clone(), Vec::new()),
            home,
            scratch,
        }
    }

    fn project(&self, name: &str) -> PathBuf {
        let root = self.scratch.join(name);
        fs::create_dir_all(&root).unwrap();
        isolated_git_in(&root, &["init", "-q"]);
        fs::canonicalize(root).unwrap()
    }

    /// `uze add`, run in `project`.
    fn person_adds(&self, plugin: &str, project: &std::path::Path) {
        self.person_adds_from("acme", plugin, project);
    }

    fn person_adds_from(&self, marketplace: &str, plugin: &str, project: &std::path::Path) {
        self.app
            .project()
            .add(
                plugin,
                marketplace,
                project,
                &AlwaysTrust,
                &NoNameCollisionAuthority,
            )
            .unwrap();
    }

    /// `uze install`, in a project that declares `plugin`: nobody named it.
    fn a_project_brings(&self, plugin: &str) {
        let project = self.project("declares");
        fs::write(
            project.join("agents.yaml"),
            format!(
                "marketplaces:\n  acme:\n    path: {}\n    plugins: [{plugin}]\n",
                self.scratch.join("market").display()
            ),
        )
        .unwrap();
        self.app.project().install(&project, &AlwaysTrust).unwrap();
        assert!(
            self.app
                .plugins()
                .inspect(&format!("{plugin}@acme"))
                .is_ok()
        );
    }

    /// The dots `payments`, declaring `web`, with one rule of its own and
    /// `project` as its clone.
    fn dots_over(&self, project: &std::path::Path) -> PathBuf {
        let root = self.home.dots_dir().join("payments");
        fs::create_dir_all(root.join(".agents/rules")).unwrap();
        isolated_git_in(&root, &["init", "-q"]);
        fs::write(root.join(".agents/rules/language.md"), LANGUAGE).unwrap();
        let declared = "marketplaces:\n  acme:\n    git: https://git.example.com/acme/plugins.git\n    plugins: [web]\nprojects:\n  back:\n    git: https://git.example.com/acme/back.git\n";
        fs::write(root.join("dots.yaml"), declared).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let record = serde_json::json!({
            "schema_version": 1,
            "dots": { "payments": {
                "path": root,
                "read": sha256(declared.as_bytes()),
                "projects": { "back": project },
            }},
        });
        fs::create_dir_all(self.home.clones_path().parent().unwrap()).unwrap();
        fs::write(self.home.clones_path(), record.to_string()).unwrap();
        root
    }

    fn handed(&self, directory: &std::path::Path) -> Vec<String> {
        let report = self.app.project().rules(directory).unwrap();
        report
            .handed
            .from
            .into_iter()
            .map(|from| from.name)
            .collect()
    }
}

#[test]
fn a_persons_plugin_reaches_every_checkout_of_no_dots() {
    let world = World::new("handed-person");
    let (blog, notes) = (world.project("blog"), world.project("notes"));
    world.person_adds("web", &blog);
    assert_eq!(world.handed(&notes), ["web@acme"]);

    // Where the project declares it, its copies are what is handed over.
    let report = world.app.project().rules(&blog).unwrap();
    assert!(report.handed.from.is_empty());
    assert_eq!(report.handed.copied, ["web@acme"]);

    let outside = world.scratch.join("no-repository");
    fs::create_dir_all(&outside).unwrap();
    assert!(world.handed(&outside).is_empty());
}

#[test]
fn a_plugin_nobody_named_reaches_no_lone_checkout() {
    let world = World::new("handed-nobody");
    let notes = world.project("notes");
    world.a_project_brings("web");
    assert!(world.handed(&notes).is_empty());
    world.person_adds("web", &world.scratch.join("anywhere"));
    assert_eq!(world.handed(&notes), ["web@acme"], "named after the fact");
}

/// A plugin of the marketplace built into uze takes a road of its own.
#[test]
fn a_built_in_plugin_is_the_persons_once_they_add_it() {
    let world = World::new("handed-built-in");
    let (blog, notes) = (world.project("blog"), world.project("notes"));
    fs::write(
        blog.join("agents.yaml"),
        "marketplaces:\n  uze:\n    plugins: [pingpong]\n",
    )
    .unwrap();
    world.app.project().install(&blog, &AlwaysTrust).unwrap();
    assert!(world.handed(&notes).is_empty());
    world.person_adds_from("uze", "pingpong", &blog);
    assert_eq!(world.handed(&notes), ["pingpong@uze"]);
}

#[test]
fn a_dots_projects_get_its_rules_and_none_of_the_persons() {
    let world = World::new("handed-dots");
    let (back, notes) = (world.project("back"), world.project("notes"));
    let dots = world.dots_over(&back);
    world.a_project_brings("web");
    world.person_adds("mine", &notes);

    assert_eq!(world.handed(&back), ["payments", "web@acme"]);
    assert_eq!(world.handed(&dots), ["web@acme"]);
    let elsewhere = world.project("elsewhere");
    assert_eq!(world.handed(&elsewhere), ["mine@acme"]);
    assert!(!back.join(".agents").exists(), "nothing is written there");

    let launch = launch_rules(&world.home, &back).expect("rules to carry");
    assert!(launch.by_glob);
    let carried: Vec<_> = launch.carried.iter().map(|rule| &rule.file).collect();
    assert_eq!(carried, [&dots.join(".agents/rules/language.md")]);

    world.person_adds("web", &elsewhere);
    assert_eq!(world.handed(&back), ["payments", "web@acme"], "once");
}

#[test]
fn an_update_keeps_who_asked_and_a_removal_forgets_it() {
    let world = World::new("handed-update");
    let notes = world.project("notes");
    world.person_adds("web", &world.scratch.join("anywhere"));
    let rule = world.scratch.join("market/web/rules/ui.md");
    fs::write(&rule, UI.replace("tokens", "new tokens")).unwrap();
    commit_everything_in(&world.scratch.join("market"));

    // A new invocation, which asks the marketplace again.
    let app = UzeApplication::new(world.home.clone(), Vec::new());
    let updated = app.plugins().update("web", &AlwaysTrust).unwrap();
    assert!(matches!(updated, UpdatePluginReport::Updated { .. }));
    let report = app.project().rules(&notes).unwrap();
    let handed = &report.handed.from[0].rules[0].path;
    assert!(fs::read_to_string(handed).unwrap().contains("new tokens"));

    app.plugins().remove("web").unwrap();
    assert!(world.handed(&notes).is_empty());
    world.a_project_brings("web");
    assert!(world.handed(&notes).is_empty());
}

#[test]
fn a_record_that_does_not_read_costs_an_install_nothing() {
    let world = World::new("handed-unreadable");
    let notes = world.project("notes");
    fs::create_dir_all(world.home.clones_path().parent().unwrap()).unwrap();
    fs::write(world.home.clones_path(), "{\"schema_version\": 99}").unwrap();
    world.person_adds("web", &world.scratch.join("anywhere"));
    assert!(world.handed(&notes).is_empty());
    assert_eq!(launch_rules(&world.home, &notes), None);
    assert_eq!(
        fs::read_to_string(world.home.clones_path()).unwrap(),
        "{\"schema_version\": 99}"
    );
}
