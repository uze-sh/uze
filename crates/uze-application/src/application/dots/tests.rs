//! Dots against repositories served over loopback HTTP: what making,
//! bringing and installing one leaves on the machine, and what a refusal
//! leaves untouched.

use std::{cell::RefCell, fs, path::Path};

use uze_core::{
    integration::IntegrationPort, naming::NoNameCollisionAuthority, trust::AlwaysTrust,
};
use uze_testkit::{
    forge::{Answer, GitHttpServer},
    git::{commit_everything_in, isolated_git_in},
    temp::TempDir,
};

use super::*;
use crate::application::SkipKind;

/// Repositories somebody shared, and machines that bring them.
struct World {
    base: TempDir,
    forge: GitHttpServer,
}

/// What a person answers, and what they were asked.
#[derive(Default)]
struct Person {
    folder: Option<PathBuf>,
    moved: Option<Moved>,
    second_clone: Option<PathBuf>,
    asked: RefCell<Vec<String>>,
}

impl ClonesAuthority for Person {
    fn folder(&self, project: &str) -> Option<PathBuf> {
        self.asked.borrow_mut().push(format!("folder {project}"));
        self.folder.clone()
    }

    fn moved(&self, project: &str, _was: &Path) -> Moved {
        self.asked.borrow_mut().push(format!("moved {project}"));
        self.moved.clone().unwrap_or(Moved::Unsaid)
    }

    fn second_clone(&self, project: &str, _clone: &Path, holder: &str) -> Option<PathBuf> {
        self.asked
            .borrow_mut()
            .push(format!("second {project} of {holder}"));
        self.second_clone.clone()
    }
}

fn nobody() -> Person {
    Person::default()
}

impl World {
    fn new(label: &str) -> Self {
        let base = TempDir::new(label);
        fs::create_dir_all(base.join("served")).unwrap();
        let forge = GitHttpServer::start(&base.join("served"), None, Answer::Git);
        let world = Self { base, forge };
        world.publish("back", &[("main.rs", "fn main() {}\n")]);
        world.publish("front", &[("index.html", "<p>\n")]);
        world.publish(
            "market",
            &[
                (
                    "marketplace.json",
                    r#"{"name": "acme", "plugins": [{"name": "flow", "source": "flow"}]}"#,
                ),
                ("flow/plugin.json", r#"{"name": "flow"}"#),
                (
                    "flow/skills/flow/SKILL.md",
                    "---\nname: flow\ndescription: The flow.\n---\nBody\n",
                ),
            ],
        );
        world
    }

    fn author(&self, name: &str) -> PathBuf {
        self.base.join("authors").join(name)
    }

    fn publish(&self, name: &str, files: &[(&str, &str)]) {
        let author = self.author(name);
        for (file, text) in files {
            let path = author.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        commit_everything_in(&author);
        let bare = self.base.join("served").join(format!("{name}.git"));
        let bare = bare.to_str().unwrap();
        if !Path::new(bare).exists() {
            isolated_git_in(&author, &["init", "--quiet", "--bare", "-b", "main", bare]);
        }
        isolated_git_in(&author, &["push", "--quiet", bare, "HEAD:main"]);
    }

    fn url(&self, name: &str) -> String {
        self.forge.url(&format!("{name}.git"))
    }

    fn declaring(&self, projects: &[&str]) -> String {
        let mut text = format!(
            "marketplaces:\n  acme:\n    git: {}\n    plugins: [flow]\nprojects:\n",
            self.url("market")
        );
        for project in projects {
            text.push_str(&format!("  {project}:\n    git: {}\n", self.url(project)));
        }
        text
    }

    fn machine(&self) -> UzeApplication {
        UzeApplication::new(UzeHome::at(self.base.join("home")), Vec::new())
    }

    /// A clone a person made by hand.
    fn cloned(&self, name: &str, into: &str) -> PathBuf {
        let at = self.base.join(into);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        isolated_git_in(
            self.base.path(),
            &["clone", "--quiet", &self.url(name), at.to_str().unwrap()],
        );
        at
    }

    fn outside(&self) -> PathBuf {
        let outside = self.base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        outside
    }

    fn bring(&self, app: &UzeApplication, person: &Person) -> DotsInstalled {
        app.dots()
            .add(
                &self.url("acme"),
                None,
                Some(&self.base.join("work")),
                person,
                &AlwaysTrust,
            )
            .unwrap()
    }
}

fn outcome<'a>(projects: &'a [ProjectPlaced], name: &str) -> &'a ProjectOutcome {
    &projects
        .iter()
        .find(|placed| placed.project == name)
        .unwrap()
        .outcome
}

fn dots_yaml(app: &UzeApplication, name: &str) -> String {
    fs::read_to_string(app.home.dots_dir().join(name).join("dots.yaml")).unwrap()
}

#[test]
fn a_dots_made_in_a_project_declares_it_and_leaves_it_where_it_is() {
    let world = World::new("dots-init");
    let app = world.machine();
    let clone = world.cloned("back", "src/back");

    let made = app.dots().init("acme", &clone).unwrap();

    assert_eq!(made.path, app.home.dots_dir().join("acme"));
    assert!(dots_yaml(&app, "acme").contains(&world.url("back")));
    assert_eq!(isolated_git_in(&clone, &["status", "--porcelain"]), "");
    assert_eq!(app.dots().about(&clone).unwrap().as_deref(), Some("acme"));
    assert_eq!(app.dots().here(&clone).unwrap(), None);
    assert_eq!(
        app.dots().here(&made.path).unwrap().as_deref(),
        Some("acme")
    );
}

#[test]
fn nothing_is_made_where_the_record_does_not_read() {
    let world = World::new("dots-record-unread");
    world.publish("acme", &[("dots.yaml", "projects:\n")]);
    let app = world.machine();
    let record = app.home.clones_path();
    fs::create_dir_all(record.parent().unwrap()).unwrap();
    fs::write(&record, "{").unwrap();

    assert!(app.dots().init("acme", &world.outside()).is_err());
    let (address, folder) = (world.url("acme"), world.base.join("work"));
    let added = app
        .dots()
        .add(&address, None, Some(&folder), &nobody(), &AlwaysTrust);
    assert!(added.is_err());

    assert_eq!(app.dots().names().unwrap(), Vec::<String>::new());
    assert_eq!(fs::read_to_string(&record).unwrap(), "{");
}

#[test]
fn a_project_with_no_remote_makes_no_dots() {
    let world = World::new("dots-init-remote");
    let app = world.machine();
    let alone = world.base.join("alone");
    fs::create_dir_all(&alone).unwrap();
    fs::write(alone.join("file"), "x").unwrap();
    commit_everything_in(&alone);

    assert!(app.dots().init("acme", &alone).is_err());
    assert_eq!(app.dots().names().unwrap(), Vec::<String>::new());
}

#[test]
fn a_clone_another_dots_holds_makes_no_second_dots() {
    let world = World::new("dots-init-held");
    let app = world.machine();
    let clone = world.cloned("back", "src/back");
    app.dots().init("acme", &clone).unwrap();

    let error = app.dots().init("billing", &clone).unwrap_err();

    assert!(error.to_string().contains("acme"), "{error}");
    assert_eq!(app.dots().names().unwrap(), ["acme"]);
}

#[test]
fn bringing_a_dots_installs_its_plugins_and_clones_its_projects_in_the_folder() {
    let world = World::new("dots-add");
    world.publish(
        "acme",
        &[("dots.yaml", &world.declaring(&["back", "front"]))],
    );
    let app = world.machine();
    let person = nobody();

    let brought = world.bring(&app, &person);

    assert!(!brought.is_incomplete(), "{brought:?}");
    assert_eq!(brought.plugins.plugins, ["flow"]);
    for project in ["back", "front"] {
        let at = world.base.join("work").join(project);
        assert!(at.join(".git").is_dir());
        assert!(
            matches!(outcome(&brought.projects, project), ProjectOutcome::Cloned { clone } if clone.ends_with(project))
        );
        assert_eq!(app.dots().about(&at).unwrap().as_deref(), Some("acme"));
    }
    assert!(person.asked.borrow().is_empty());
    let summary = app.dots().status("acme").unwrap();
    assert_eq!(summary.unshared, UnsharedWork::default());
}

#[test]
fn a_clone_in_the_folder_is_used_and_another_repository_there_is_left() {
    let world = World::new("dots-add-folder");
    world.publish(
        "acme",
        &[("dots.yaml", &world.declaring(&["back", "front"]))],
    );
    let app = world.machine();
    let mine = world.cloned("back", "work/back");
    fs::write(mine.join("draft"), "mine").unwrap();
    let other = world.cloned("back", "work/front");

    let brought = world.bring(&app, &nobody());

    assert!(matches!(
        outcome(&brought.projects, "back"),
        ProjectOutcome::Used { .. }
    ));
    assert_eq!(fs::read_to_string(mine.join("draft")).unwrap(), "mine");
    let ProjectOutcome::Missing { reason, .. } = outcome(&brought.projects, "front") else {
        panic!("{brought:?}");
    };
    assert!(reason.contains("left as it is"), "{reason}");
    assert!(other.join("main.rs").is_file());
    assert!(brought.is_incomplete());
}

#[test]
fn a_repository_that_is_no_dots_or_a_name_taken_leaves_nothing_behind() {
    let world = World::new("dots-add-refused");
    world.publish("acme", &[("README.md", "not one\n")]);
    let app = world.machine();
    let add = |name: Option<&str>| {
        app.dots().add(
            &world.url("acme"),
            name,
            Some(&world.base.join("work")),
            &nobody(),
            &AlwaysTrust,
        )
    };
    let left = || {
        fs::read_dir(app.home.dots_dir())
            .map(|entries| entries.count())
            .unwrap_or_default()
    };

    assert!(add(None).is_err());
    assert_eq!(left(), 0);
    assert!(!world.base.join("work").exists());

    app.dots().init("taken", &world.outside()).unwrap();
    let UzeError::Dots { next, .. } = add(Some("taken")).unwrap_err() else {
        panic!("another refusal");
    };
    assert_eq!(next.as_deref(), Some("uze dots add <git> --name <another>"));
    assert_eq!(left(), 1);
}

#[test]
fn an_empty_repository_becomes_a_dots() {
    let world = World::new("dots-add-empty");
    let bare = world.base.join("served").join("acme.git");
    isolated_git_in(
        world.base.path(),
        &[
            "init",
            "--quiet",
            "--bare",
            "-b",
            "main",
            bare.to_str().unwrap(),
        ],
    );
    let app = world.machine();

    let brought = world.bring(&app, &nobody());

    assert!(!brought.is_incomplete());
    assert!(brought.path.join("dots.yaml").is_file());
    assert!(app.dots().status("acme").unwrap().unshared.uncommitted);
}

#[test]
fn one_project_that_cannot_be_cloned_does_not_stop_the_rest() {
    let world = World::new("dots-install-partly");
    let text = format!(
        "{}  gone:\n    git: {}\n",
        world.declaring(&["back"]),
        world.url("gone")
    );
    world.publish("acme", &[("dots.yaml", &text)]);
    let app = world.machine();

    let brought = world.bring(&app, &nobody());

    assert!(matches!(
        outcome(&brought.projects, "back"),
        ProjectOutcome::Cloned { .. }
    ));
    let ProjectOutcome::Missing { reason, .. } = outcome(&brought.projects, "gone") else {
        panic!("{brought:?}");
    };
    assert!(reason.starts_with(&world.url("gone")), "{reason}");
    assert_eq!(reason.lines().count(), 1, "{reason}");
    assert!(!world.base.join("work").join("gone").exists());

    let again = app.dots().install("acme", &nobody(), &AlwaysTrust).unwrap();
    assert!(matches!(
        outcome(&again.projects, "back"),
        ProjectOutcome::Kept { .. }
    ));
    assert_eq!(again.plugins.already_installed, 1);
}

#[test]
fn a_plugin_that_cannot_be_had_does_not_stop_the_rest() {
    let world = World::new("dots-install-plugin");
    let text = format!(
        "marketplaces:\n  lost:\n    git: {}\n    plugins: [tide]\n{}",
        world.url("lost"),
        world.declaring(&["back"]).replace("marketplaces:\n", "")
    );
    world.publish("acme", &[("dots.yaml", &text)]);
    let app = world.machine();

    let brought = world.bring(&app, &nobody());

    assert_eq!(brought.plugins.plugins, ["flow"]);
    assert_eq!(brought.plugins.skipped.len(), 1);
    assert_eq!(brought.plugins.skipped[0].plugin, "tide");
    assert!(brought.is_incomplete());
}

/// Two clones in folders of their own share none, so where the third goes
/// is the person's to say.
#[test]
fn a_project_declared_later_goes_beside_the_others_or_where_the_person_says() {
    let world = World::new("dots-install-folder");
    world.publish("acme", &[("dots.yaml", &world.declaring(&["back"]))]);
    let app = world.machine();
    world.bring(&app, &nobody());
    fs::write(
        app.home.dots_dir().join("acme").join("dots.yaml"),
        world.declaring(&["back", "front"]),
    )
    .unwrap();

    let person = nobody();
    let installed = app.dots().install("acme", &person, &AlwaysTrust).unwrap();
    assert!(!installed.is_incomplete());
    assert!(world.base.join("work").join("front").is_dir());
    assert!(person.asked.borrow().is_empty());

    let apart = world.cloned("back", "elsewhere/back");
    app.dots().init("billing", &apart).unwrap();
    app.dots()
        .add_project("billing", "../src/third", &world.outside(), &nobody())
        .unwrap_err();
}

#[test]
fn a_clone_that_moved_is_asked_for_and_accepted_only_with_its_remote() {
    let world = World::new("dots-moved");
    world.publish("acme", &[("dots.yaml", &world.declaring(&["back"]))]);
    let app = world.machine();
    world.bring(&app, &nobody());
    let now = world.base.join("code");
    fs::rename(world.base.join("work").join("back"), &now).unwrap();

    let silent = app.dots().install("acme", &nobody(), &AlwaysTrust).unwrap();
    assert!(silent.is_incomplete());
    assert!(!world.base.join("work").join("back").exists());

    let wrong = Person {
        moved: Some(Moved::To(world.cloned("front", "other"))),
        ..nobody()
    };
    assert!(
        app.dots()
            .install("acme", &wrong, &AlwaysTrust)
            .unwrap()
            .is_incomplete()
    );

    let right = Person {
        moved: Some(Moved::To(now.clone())),
        ..nobody()
    };
    let found = app.dots().install("acme", &right, &AlwaysTrust).unwrap();
    assert!(matches!(
        outcome(&found.projects, "back"),
        ProjectOutcome::Used { .. }
    ));
    assert_eq!(app.dots().about(&now).unwrap().as_deref(), Some("acme"));
}

#[test]
fn a_clone_that_is_gone_is_cloned_again_where_it_was_by_its_address() {
    let world = World::new("dots-gone-address");
    world.publish("acme", &[("dots.yaml", &world.declaring(&["back"]))]);
    let app = world.machine();
    world.bring(&app, &nobody());
    let back = world.base.join("work").join("back");
    fs::remove_dir_all(&back).unwrap();

    let silent = app.dots().install("acme", &nobody(), &AlwaysTrust).unwrap();
    let ProjectOutcome::Missing { next, .. } = outcome(&silent.projects, "back") else {
        panic!("{silent:?}");
    };
    let address = world.url("back");
    assert_eq!(
        next.as_deref(),
        Some(format!("uze dots project add {address} --dots acme").as_str())
    );

    let before = dots_yaml(&app, "acme");
    let added = app
        .dots()
        .add_project("acme", &address, &world.outside(), &nobody())
        .unwrap();
    assert!(!added.declared);
    assert!(matches!(
        added.project.outcome,
        ProjectOutcome::Cloned { .. }
    ));
    assert!(back.join("main.rs").is_file());
    assert_eq!(dots_yaml(&app, "acme"), before);
}

#[test]
fn a_project_declared_and_cloned_already_is_said_to_be() {
    let world = World::new("dots-project-again");
    let app = world.machine();
    let clone = world.cloned("back", "src/back");
    app.dots().init("acme", &clone).unwrap();

    for what in [clone.to_str().unwrap(), &world.url("back")] {
        let added = app
            .dots()
            .add_project("acme", what, &world.outside(), &nobody())
            .unwrap();
        assert!(!added.declared);
        let kept = matches!(added.project.outcome, ProjectOutcome::Kept { .. });
        assert!(kept, "{what}: {added:?}");
    }
}

#[test]
fn what_cannot_be_declared_is_named_with_what_mends_it() {
    let world = World::new("dots-undeclarable");
    let app = world.machine();
    let clone = world.cloned("back", "src/back");
    isolated_git_in(&clone, &["remote", "set-url", "origin", "/srv/back.git"]);

    let Err(UzeError::Dots { reason, next }) = app.dots().init("acme", &clone) else {
        panic!("declared a place on this disk");
    };
    assert!(reason.contains("its remote `origin`"), "{reason}");
    assert_eq!(next.as_deref(), Some("git remote set-url origin <address>"));

    app.dots().init("acme", &world.outside()).unwrap();
    let absent = app
        .dots()
        .add_project("acme", "./absent", &world.outside(), &nobody())
        .unwrap_err()
        .to_string();
    assert!(absent.contains("absent is not there"), "{absent}");
}

#[test]
fn a_clone_another_dots_holds_is_cloned_again_only_where_the_person_says() {
    let world = World::new("dots-held");
    let app = world.machine();
    let held = world.cloned("back", "src/back");
    app.dots().init("acme", &held).unwrap();
    app.dots().init("billing", &world.outside()).unwrap();
    let add = |person: &Person| {
        app.dots()
            .add_project("billing", held.to_str().unwrap(), &world.outside(), person)
    };
    let before = dots_yaml(&app, "billing");

    let declined = nobody();
    let error = add(&declined).unwrap_err();
    assert!(error.to_string().contains("acme"), "{error}");
    assert_eq!(*declined.asked.borrow(), ["second back of acme"]);
    assert_eq!(dots_yaml(&app, "billing"), before);

    let accepted = Person {
        second_clone: Some(world.base.join("billing")),
        ..nobody()
    };
    add(&accepted).unwrap();
    let second = world.base.join("billing").join("back");
    assert_eq!(
        app.dots().about(&second).unwrap().as_deref(),
        Some("billing")
    );
    assert_eq!(app.dots().about(&held).unwrap().as_deref(), Some("acme"));
}

#[test]
fn a_project_whose_repository_cannot_be_cloned_is_not_declared() {
    let world = World::new("dots-project-lost");
    let app = world.machine();
    app.dots().init("acme", &world.outside()).unwrap();
    let before = dots_yaml(&app, "acme");
    let person = Person {
        folder: Some(world.base.join("work")),
        ..nobody()
    };

    app.dots()
        .add_project("acme", &world.url("lost"), &world.outside(), &person)
        .unwrap_err();
    assert_eq!(dots_yaml(&app, "acme"), before);

    app.dots()
        .add_project("acme", &world.url("front"), &world.outside(), &person)
        .unwrap();
    assert!(dots_yaml(&app, "acme").contains("front"));
    assert!(world.base.join("work").join("front").is_dir());
}

#[test]
fn projects_are_never_cloned_inside_a_dots() {
    let world = World::new("dots-inside");
    world.publish("acme", &[("dots.yaml", &world.declaring(&["back"]))]);
    let app = world.machine();
    let inside = app.home.dots_dir().join("acme").join("work");

    app.dots()
        .add(
            &world.url("acme"),
            None,
            Some(&inside),
            &nobody(),
            &AlwaysTrust,
        )
        .unwrap_err();
    assert!(!app.home.dots_dir().join("acme").exists());
}

#[test]
fn the_root_verbs_in_a_dots_change_its_file_and_keep_its_comments() {
    let world = World::new("dots-root-verbs");
    let app = world.machine();
    let root = app.dots().init("acme", &world.outside()).unwrap().path;
    fs::write(root.join("dots.yaml"), "# ours\nmarketplaces: {}\n").unwrap();
    uze_core::state::marketplace_add(
        &app.home,
        "acme",
        uze_core::PackageSource::Git {
            url: world.url("market"),
            reference: None,
            subdirectory: None,
        },
    )
    .unwrap();

    let added = app
        .project()
        .add(
            "flow",
            "acme",
            &root,
            &AlwaysTrust,
            &NoNameCollisionAuthority,
        )
        .unwrap();

    assert_eq!(added.dots.as_deref(), Some("acme"));
    let declared = dots_yaml(&app, "acme");
    assert!(declared.starts_with("# ours\n"), "{declared}");
    assert!(
        declared.contains("flow")
            && declared.contains(world.url("market").trim_end_matches(".git")),
        "{declared}"
    );
    assert!(!root.join("agents.yaml").exists());

    app.project().remove("flow", &root).unwrap();
    assert!(!dots_yaml(&app, "acme").contains("flow"));
    assert!(matches!(
        app.project().remove("flow", &root).unwrap(),
        RemoveProjectPluginReport::NotDeclared { .. }
    ));
}

#[test]
fn a_marketplace_only_this_machine_has_is_not_declared_in_a_dots() {
    let world = World::new("dots-local-market");
    let app = world.machine();
    let root = app.dots().init("acme", &world.outside()).unwrap().path;
    uze_core::state::marketplace_add(
        &app.home,
        "acme",
        uze_core::PackageSource::Local {
            path: world.author("market"),
        },
    )
    .unwrap();
    let before = dots_yaml(&app, "acme");

    let error = app
        .project()
        .add(
            "flow",
            "acme",
            &root,
            &AlwaysTrust,
            &NoNameCollisionAuthority,
        )
        .unwrap_err();

    assert!(matches!(error, UzeError::Dots { .. }), "{error}");
    assert_eq!(dots_yaml(&app, "acme"), before);
}

/// A plain `git pull` runs nothing of UZE's, and the next command or launch
/// in the project is what notices.
#[test]
fn a_project_a_pull_took_out_leaves_the_dots_at_the_next_command_there() {
    let world = World::new("dots-follow");
    world.publish(
        "acme",
        &[("dots.yaml", &world.declaring(&["back", "front"]))],
    );
    let app = world.machine();
    world.bring(&app, &nobody());
    let front = world.base.join("work").join("front");
    let file = app.home.dots_dir().join("acme").join("dots.yaml");

    fs::write(&file, "projects: [").unwrap();
    follow(&app.home, &front);
    let status = app.dots().of_project(&front).unwrap();
    assert_eq!(status.project, "front");
    assert!(status.problem.unwrap().contains("dots.yaml"));

    fs::write(&file, world.declaring(&["back"])).unwrap();
    follow(&app.home, &front);
    assert_eq!(app.dots().about(&front).unwrap(), None);

    fs::write(&file, world.declaring(&["back", "front"])).unwrap();
    follow(&app.home, &app.home.dots_dir().join("acme"));
    assert_eq!(app.dots().about(&front).unwrap().as_deref(), Some("acme"));
}

fn every_harness(world: &World) -> Vec<Box<dyn IntegrationPort>> {
    let home = UzeHome::at(world.base.join("home"));
    uze_integrations::registry::IntegrationRegistry::builtin(&home)
        .unwrap()
        .into_inner()
}

/// A file of the first thing `integration` says its harness loads.
fn a_file_loaded_by(integration: &dyn IntegrationPort) -> String {
    let loaded = integration.configuration_in_a_directory()[0];
    if Path::new(loaded).extension().is_some() {
        loaded.to_owned()
    } else {
        format!("{loaded}/a/settings")
    }
}

#[test]
fn what_a_dots_carries_for_a_harness_is_listed_when_it_is_brought() {
    let world = World::new("dots-carried");
    let integrations = every_harness(&world);
    let files: Vec<(String, &str)> = integrations
        .iter()
        .map(|one| (a_file_loaded_by(one.as_ref()), one.display_name()))
        .collect();
    let yaml = world.declaring(&["back"]);
    let mut published: Vec<(&str, &str)> = vec![("dots.yaml", &yaml), ("README.md", "ours")];
    published.extend(files.iter().map(|(file, _)| (file.as_str(), "{}")));
    world.publish("acme", &published);
    let app = UzeApplication::new(UzeHome::at(world.base.join("home")), integrations);

    let carried = world.bring(&app, &nobody()).carried.unwrap();

    for (file, harness) in &files {
        let found = carried.iter().find(|carried| carried.file == *file);
        assert!(
            found.is_some_and(|found| found.harnesses.contains(harness)),
            "{file} for {harness}: {carried:?}"
        );
    }
    assert!(!carried.iter().any(|carried| carried.file == "README.md"));
}

#[test]
fn a_yes_holds_for_the_files_as_they_were_and_only_in_the_dots() {
    let world = World::new("dots-agree");
    let integrations = every_harness(&world);
    let integrations: Vec<&dyn IntegrationPort> = integrations.iter().map(AsRef::as_ref).collect();
    let carried = a_file_loaded_by(integrations[0]);
    let app = world.machine();
    let clone = world.cloned("back", "src/back");
    let root = app.dots().init("acme", &clone).unwrap().path;
    let awaiting =
        |directory: &Path| CarriedFiles::awaiting(&app.home, &integrations, directory).unwrap();
    let write = |root: &Path, text: &str| {
        let file = root.join(&carried);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    assert!(awaiting(&root).is_none());

    write(&root, "one");
    write(&clone, "the project's own");
    assert!(awaiting(&clone).is_none());
    let found = awaiting(&root).unwrap();
    assert_eq!(found.dots(), "acme");
    assert_eq!(found.files[0].file, carried);
    found.agree(&app.home).unwrap();
    assert!(awaiting(&root).is_none());

    write(&root, "two");
    assert!(awaiting(&root).is_some());
}

/// A dots whose marketplace lists `flow` no more and offers `board` as an
/// extension, both of them under its `plugins:`.
fn with_an_extension_and_a_plugin_gone(label: &str) -> (World, UzeApplication) {
    let world = World::new(label);
    let declared = world
        .declaring(&[])
        .replace("[flow]", "[flow, board, review]");
    world.publish(
        "market",
        &[
            (
                "marketplace.json",
                r#"{"name": "acme", "plugins": [{"name": "review", "source": "review"}],
                    "extensions": [{"name": "board", "source": "board"}]}"#,
            ),
            ("review/plugin.json", r#"{"name": "review"}"#),
            (
                "review/skills/review/SKILL.md",
                "---\nname: review\ndescription: The review.\n---\nBody\n",
            ),
        ],
    );
    world.publish("acme", &[("dots.yaml", &declared)]);
    let app = world.machine();
    (world, app)
}

/// What a project's install says of each, a dots' says too: the extension is
/// named and nothing is missing for it, the plugin gone fails the command,
/// and the rest is installed.
#[test]
fn a_dots_goes_on_past_an_extension_and_a_plugin_its_marketplace_lists_no_more() {
    let (world, app) = with_an_extension_and_a_plugin_gone("dots-not-plugins");

    let brought = world.bring(&app, &nobody());

    assert_eq!(brought.plugins.plugins, ["review"]);
    let skipped = |name: &str| {
        let one = brought
            .plugins
            .skipped
            .iter()
            .find(|one| one.plugin == name);
        one.unwrap_or_else(|| panic!("{brought:?}"))
    };
    assert_eq!(skipped("board").kind, SkipKind::NotAPlugin);
    assert_eq!(skipped("flow").kind, SkipKind::NotInCatalogue);
    assert_eq!(brought.plugins.lacking(), 1);
    assert!(brought.is_incomplete());
    assert!(matches!(
        brought.plugins.not_in_catalogue(),
        Some(UzeError::NotInCatalogue { name, .. }) if name == "flow"
    ));

    let summary = app.dots().status("acme").unwrap();
    let missing: Vec<&str> = summary
        .plugins
        .iter()
        .filter(|plugin| plugin.is_missing())
        .map(|plugin| plugin.plugin.as_str())
        .collect();
    assert_eq!(missing, ["flow"], "{summary:?}");

    let updated = app
        .project()
        .update(&brought.path, None, false, &AlwaysTrust)
        .unwrap();
    assert!(updated.not_in_catalogue().is_some(), "{updated:?}");
}

#[test]
fn an_extension_is_neither_added_to_a_dots_nor_taken_out_of_one() {
    let (world, app) = with_an_extension_and_a_plugin_gone("dots-refuses-extension");
    let dots = world.bring(&app, &nobody()).path;
    let file = dots.join("dots.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("[flow, board, review]", "[]")).unwrap();
    let before = fs::read_to_string(&file).unwrap();

    let added = app.project().add(
        "board",
        "acme",
        &dots,
        &AlwaysTrust,
        &NoNameCollisionAuthority,
    );
    let removed = app.project().remove("board", &dots);

    for refused in [added.map(drop), removed.map(drop)] {
        assert!(
            matches!(refused, Err(UzeError::IsAnExtension { .. })),
            "{refused:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before,
        "nothing was declared"
    );
}
