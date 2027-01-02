//! What a checkout is handed from outside it, as the product records it: a
//! dots' rules and its plugins' in that dots' projects, and the person's own
//! plugins' everywhere else.

use std::{
    fs,
    path::{Path, PathBuf},
};

use uze_application::{
    NoNameCollisionAuthority, UzeApplication,
    application::{
        ClonesAuthority, HandedStopped, LeftOutBecause, Moved, UpdatePluginReport, launch_rules,
    },
};
use uze_core::{UzeHome, path::canonical, trust::AlwaysTrust};
use uze_testkit::{
    forge::{Answer, GitHttpServer},
    git::{commit_everything_in, isolated_git_in},
    temp::TempDir,
};

const UI: &str = "---\ntrigger: glob\nglobs: **/ui/**\n---\nUse the tokens.\n";
const LANGUAGE: &str = "---\ntrigger: always_on\n---\nWrite in English.\n";

/// Nobody is asked: every folder is named.
struct Nobody;

impl ClonesAuthority for Nobody {
    fn folder(&self, _project: &str) -> Option<PathBuf> {
        None
    }

    fn moved(&self, _project: &str, _was: &Path) -> Moved {
        Moved::Unsaid
    }

    fn second_clone(&self, _project: &str, _clone: &Path, _holder: &str) -> Option<PathBuf> {
        None
    }
}

struct World {
    scratch: TempDir,
    forge: GitHttpServer,
    home: UzeHome,
    app: UzeApplication,
}

impl World {
    /// A machine that registered a marketplace whose plugins, `web` and
    /// `mine`, each ship one rule.
    fn new(label: &str) -> Self {
        let scratch = TempDir::new(label);
        for folder in ["anywhere", "served"] {
            fs::create_dir_all(scratch.join(folder)).unwrap();
        }
        let forge = GitHttpServer::start(&scratch.join("served"), None, Answer::Git);
        let home = UzeHome::at(scratch.join("uze"));
        let world = Self {
            app: UzeApplication::new(home.clone(), Vec::new()),
            home,
            forge,
            scratch,
        };
        world.publish(
            "market",
            &[
                (
                    "marketplace.json",
                    r#"{"name": "acme", "plugins": [{"name": "web", "source": "web"}, {"name": "mine", "source": "mine"}]}"#,
                ),
                ("web/plugin.json", r#"{"name": "web"}"#),
                ("web/rules/ui.md", UI),
                ("mine/plugin.json", r#"{"name": "mine"}"#),
                ("mine/rules/ui.md", UI),
            ],
        );
        uze_core::state::marketplace_add(
            &world.home,
            "acme",
            uze_core::PackageSource::Git {
                url: world.url("market"),
                reference: None,
                subdirectory: None,
            },
        )
        .unwrap();
        world
    }

    fn url(&self, name: &str) -> String {
        self.forge.url(&format!("{name}.git"))
    }

    fn publish(&self, name: &str, files: &[(&str, &str)]) {
        let author = self.scratch.join("authors").join(name);
        for (file, text) in files {
            let path = author.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        commit_everything_in(&author);
        let bare = self.scratch.join("served").join(format!("{name}.git"));
        let bare = bare.to_str().unwrap();
        if !Path::new(bare).exists() {
            isolated_git_in(&author, &["init", "--quiet", "--bare", "-b", "main", bare]);
        }
        isolated_git_in(&author, &["push", "--quiet", bare, "HEAD:main"]);
    }

    fn project(&self, name: &str) -> PathBuf {
        let root = self.scratch.join(name);
        fs::create_dir_all(&root).unwrap();
        isolated_git_in(&root, &["init", "-q"]);
        canonical(&root).unwrap()
    }

    /// `uze add`, run in `project`.
    fn person_adds(&self, plugin: &str, project: &Path) {
        self.person_adds_from("acme", plugin, project);
    }

    fn person_adds_from(&self, marketplace: &str, plugin: &str, project: &Path) {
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
                "marketplaces:\n  acme:\n    git: {}\n    plugins: [{plugin}]\n",
                self.url("market")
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

    /// Brings the dots `payments`, which declares `web` and the project
    /// `back` and has one rule of its own; its directory and its clone.
    fn dots(&self) -> (PathBuf, PathBuf) {
        self.publish("back", &[("main.rs", "fn main() {}\n")]);
        let declared = format!(
            "marketplaces:\n  acme:\n    git: {}\n    plugins: [web]\nprojects:\n  back:\n    git: {}\n",
            self.url("market"),
            self.url("back")
        );
        self.publish(
            "payments",
            &[
                ("dots.yaml", &declared),
                (".agents/rules/language.md", LANGUAGE),
            ],
        );
        let brought = self
            .app
            .dots()
            .add(
                &self.url("payments"),
                None,
                Some(&self.scratch.join("work")),
                &Nobody,
                &AlwaysTrust,
            )
            .unwrap();
        (
            canonical(&brought.path).unwrap(),
            canonical(&self.scratch.join("work/back")).unwrap(),
        )
    }

    fn left_out(&self, directory: &Path) -> Vec<(String, LeftOutBecause)> {
        let report = self.app.project().rules(directory).unwrap();
        report
            .handed
            .left_out
            .into_iter()
            .map(|left| (left.plugin, left.because))
            .collect()
    }

    fn handed(&self, directory: &Path) -> Vec<String> {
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
    assert_eq!(
        world.left_out(&notes),
        [("web@acme".to_owned(), LeftOutBecause::NobodyAddedIt)]
    );
    let declares = world.scratch.join("declares");
    assert!(world.left_out(&declares).is_empty(), "it holds the copies");

    world.person_adds("web", &world.scratch.join("anywhere"));
    assert_eq!(world.handed(&notes), ["web@acme"], "named after the fact");
    assert!(world.left_out(&notes).is_empty());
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
    let notes = world.project("notes");
    world.person_adds("mine", &notes);
    let (dots, back) = world.dots();

    assert_eq!(world.handed(&back), ["payments", "web@acme"]);
    assert_eq!(world.handed(&dots), ["web@acme"]);
    for inside in [&back, &dots] {
        assert_eq!(
            world.left_out(inside),
            [("mine@acme".to_owned(), LeftOutBecause::NotOfTheDots)]
        );
    }
    let elsewhere = world.project("elsewhere");
    assert_eq!(world.handed(&elsewhere), ["mine@acme"]);
    assert_eq!(
        world.left_out(&elsewhere),
        [("web@acme".to_owned(), LeftOutBecause::NobodyAddedIt)]
    );
    assert!(!back.join(".agents").exists(), "nothing is written there");

    let launch = launch_rules(&world.home, &back).expect("rules to carry");
    assert!(launch.by_glob);
    let carried: Vec<_> = launch.carried.iter().map(|rule| &rule.file).collect();
    assert_eq!(carried, [&dots.join(".agents/rules/language.md")]);

    world.person_adds("web", &elsewhere);
    assert_eq!(world.handed(&back), ["payments", "web@acme"], "once");
}

/// An agent already running asks at its next tool call, not at a launch.
#[test]
fn a_plugin_added_to_a_dots_reaches_its_projects_at_once() {
    let world = World::new("handed-dots-add");
    let (dots, back) = world.dots();

    world.person_adds("mine", &dots);
    assert_eq!(world.handed(&back), ["payments", "mine@acme", "web@acme"]);
    let notes = world.project("notes");
    assert!(
        world.handed(&notes).is_empty(),
        "added to the dots, it is not the person's"
    );

    world.app.project().remove("mine", &dots).unwrap();
    assert_eq!(world.handed(&back), ["payments", "web@acme"]);
}

#[test]
fn an_update_keeps_who_asked_and_a_removal_forgets_it() {
    let world = World::new("handed-update");
    let notes = world.project("notes");
    world.person_adds("web", &world.scratch.join("anywhere"));
    world.publish(
        "market",
        &[("web/rules/ui.md", &UI.replace("tokens", "new tokens"))],
    );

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
    let report = world.app.project().rules(&notes).unwrap();
    assert!(report.handed.from.is_empty());
    assert_eq!(report.handed.stopped, Some(HandedStopped::UnreadableRecord));
    assert!(report.is_about_any(), "and it is said");
    assert_eq!(launch_rules(&world.home, &notes), None);
    assert_eq!(
        fs::read_to_string(world.home.clones_path()).unwrap(),
        "{\"schema_version\": 99}"
    );
}

/// No command makes such a record, so it is written here.
#[test]
fn a_clone_held_twice_is_told_by_whom_and_offered_no_plugin() {
    let world = World::new("handed-twice");
    let (_, back) = world.dots();
    let path = world.home.clones_path();
    let mut record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let mut second = record["dots"]["payments"].clone();
    second["path"] = serde_json::json!(world.project("billing"));
    record["dots"]["billing"] = second;
    fs::write(&path, record.to_string()).unwrap();

    let handed = world.app.project().rules(&back).unwrap().handed;
    assert!(handed.from.is_empty() && handed.left_out.is_empty());
    assert_eq!(
        handed.stopped,
        Some(HandedStopped::HeldBy(vec![
            "`back` of `billing`".to_owned(),
            "`back` of `payments`".to_owned(),
        ]))
    );
}
