//! A marketplace's `ref:` is the pin (ADR-063): the plugin installed for it
//! stays at what it names through every road that moves a plugin on this
//! machine, until a declaration names another.

use std::{fs, path::PathBuf};

use uze_application::{
    UzeApplication,
    application::{
        Difference, FreshnessState, HeldDifferently, InstallReport, InstalledProject, UpdateOutcome,
    },
};
use uze_core::{UzeHome, trust::AlwaysTrust};
use uze_testkit::git::Repository;

/// A marketplace whose `v1` tag and `next` branch sit at its first commit,
/// a machine, and a project declaring the marketplace at one ref.
struct Declared {
    market: Repository,
    project: PathBuf,
    home: PathBuf,
}

impl Declared {
    fn at(label: &str, reference: impl Fn(&Repository) -> String) -> Self {
        let market = Repository::new(label);
        fs::write(
            market.root().join("marketplace.json"),
            r#"{"name": "ai", "plugins": [{"name": "flow", "source": "flow"}]}"#,
        )
        .unwrap();
        publish(&market, "first");
        market.git(&["tag", "v1"]);
        market.git(&["branch", "next"]);
        let world = Self {
            home: uze_testkit::temp::scratch(&format!("{label}-home")),
            project: uze_testkit::temp::scratch(&format!("{label}-project")),
            market,
        };
        world.declare(&reference(&world.market));
        world
    }

    fn declare(&self, reference: &str) {
        fs::write(
            self.project.join("agents.yaml"),
            format!(
                "marketplaces:\n  ai:\n    git: file://{}\n    ref: {reference}\n    plugins:\n      - flow\n",
                self.market.root().display()
            ),
        )
        .unwrap();
    }

    /// A process of its own, so nothing one command read answers for the
    /// next.
    fn app(&self) -> UzeApplication {
        UzeApplication::new(UzeHome::at(&self.home), Vec::new())
    }

    fn install(&self) -> InstallReport {
        self.app()
            .project()
            .install(&self.project, &AlwaysTrust)
            .unwrap()
    }

    /// What `uze status` names.
    fn held_differently(&self) -> Vec<HeldDifferently> {
        self.app()
            .health()
            .status(&self.project)
            .unwrap()
            .drift
            .held_differently
    }

    fn update(&self, machine: bool) -> Vec<UpdateOutcome> {
        self.app()
            .project()
            .update(&self.project, None, machine, &AlwaysTrust)
            .unwrap()
            .outcomes
    }

    fn body(&self) -> String {
        let plugins = self.app().plugins().list().unwrap();
        let flow = plugins
            .iter()
            .find(|plugin| plugin.id == "flow@ai")
            .expect("flow is installed");
        fs::read_to_string(flow.store_path.join("skills/flow/SKILL.md")).unwrap()
    }

    fn freshness(&self) -> FreshnessState {
        self.app()
            .plugins()
            .list()
            .unwrap()
            .into_iter()
            .find(|plugin| plugin.id == "flow@ai")
            .expect("flow is installed")
            .freshness
            .state
    }
}

fn publish(market: &Repository, body: &str) {
    fs::create_dir_all(market.root().join("flow/skills/flow")).unwrap();
    fs::write(
        market.root().join("flow/plugin.json"),
        r#"{"name": "flow"}"#,
    )
    .unwrap();
    fs::write(market.root().join("flow/skills/flow/SKILL.md"), body).unwrap();
    market.git(&["add", "-A"]);
    market.git(&["commit", "-q", "-m", body]);
}

#[test]
fn a_tag_and_a_commit_hold_a_plugin_through_every_update_of_this_machine() {
    type Reference = fn(&Repository) -> String;
    let held: [(&str, Reference); 2] = [
        ("held-at-a-tag", |_| "v1".to_owned()),
        ("held-at-a-commit", |market| market.head()),
    ];
    for (label, reference) in held {
        let world = Declared::at(label, reference);
        world.install();
        assert_eq!(world.freshness(), FreshnessState::UpToDate, "{label}");
        publish(&world.market, "second");

        for machine in [false, true] {
            let outcomes = world.update(machine);
            assert!(
                matches!(outcomes[..], [UpdateOutcome::AlreadyCurrent { .. }]),
                "{label}: {outcomes:?}"
            );
        }
        let pending = world.app().plugins().catch_up();
        assert!(pending.is_empty(), "{label}: {pending:?}");
        assert_eq!(world.body(), "first", "{label}");
        assert_eq!(world.freshness(), FreshnessState::UpToDate, "{label}");
    }
}

#[test]
fn a_branch_is_followed_by_this_machine_and_the_default_branch_is_not() {
    let world = Declared::at("followed-branch", |_| "next".to_owned());
    world.install();
    publish(&world.market, "second, on the default branch");
    world.update(true);
    assert_eq!(world.body(), "first");

    world.market.git(&["switch", "-q", "next"]);
    publish(&world.market, "second, on next");
    world
        .app()
        .marketplace()
        .add(&format!("file://{}", world.market.root().display()))
        .unwrap();
    assert!(
        matches!(world.freshness(), FreshnessState::Behind { .. }),
        "{:?}",
        world.freshness()
    );

    let applied = world.app().plugins().auto_update();
    assert!(
        matches!(&applied[..], [outcome] if outcome.applied),
        "{applied:?}"
    );
    assert_eq!(world.body(), "second, on next");
    assert_eq!(world.freshness(), FreshnessState::UpToDate);
}

#[test]
fn a_declared_ref_outlives_a_link_to_a_checkout() {
    let world = Declared::at("held-through-a-link", |_| "v1".to_owned());
    world.install();
    publish(&world.market, "second");
    world
        .app()
        .marketplace()
        .link("ai", world.market.root())
        .unwrap();
    world.update(true);
    assert_eq!(world.body(), "second", "the checkout is what is delivered");

    world.app().marketplace().unlink("ai").unwrap();
    world.update(true);
    assert_eq!(world.body(), "first", "the commit before the link is back");
    world.update(true);
    assert_eq!(world.body(), "first", "and the tag still holds it");
}

/// The machine holds one version of a plugin for every project, so a project
/// declaring it at another ref is told, by `install` and by `status`, and
/// the plugin stays until the person moves it.
#[test]
fn a_plugin_kept_at_another_ref_is_named_and_left_until_it_is_updated() {
    let world = Declared::at("held-differently-ref", |_| "v1".to_owned());
    world.install();
    publish(&world.market, "second");
    world.market.git(&["tag", "v2"]);
    world.declare("v2");
    let expected = [HeldDifferently {
        plugin: "flow".to_owned(),
        marketplace: "ai".to_owned(),
        difference: Difference::Ref {
            held: Some("v1".to_owned()),
            declared: Some("v2".to_owned()),
        },
    }];

    // Named with the marketplace out of reach: nothing is fetched to tell.
    let away = world.market.root().with_file_name("market-away");
    fs::rename(world.market.root(), &away).unwrap();
    assert_eq!(world.held_differently(), expected);
    match world.install() {
        InstallReport::Installed(done) => {
            let InstalledProject {
                plugins,
                held_differently,
                ..
            } = *done;
            assert!(plugins.is_empty());
            assert_eq!(held_differently, expected);
        }
        other => panic!("the difference is said: {other:?}"),
    }
    assert_eq!(world.body(), "first");

    fs::rename(&away, world.market.root()).unwrap();
    world.update(false);
    assert_eq!(world.body(), "second");
    assert!(world.held_differently().is_empty());
}

#[test]
fn a_plugin_held_from_another_source_is_named_with_both() {
    let world = Declared::at("held-differently-source", |_| "v1".to_owned());
    world.install();
    fs::write(
        world.project.join("agents.yaml"),
        "marketplaces:\n  ai:\n    git: https://example.invalid/fork.git\n    plugins:\n      - flow\n",
    )
    .unwrap();

    let held = world.held_differently();

    match &held[..] {
        [
            HeldDifferently {
                difference: Difference::Source { held, declared },
                ..
            },
        ] => {
            assert!(
                held.contains(&*world.market.root().to_string_lossy()),
                "{held}"
            );
            assert!(declared.contains("example.invalid/fork"), "{declared}");
        }
        other => panic!("expected one difference of source, got {other:?}"),
    }
    world.install();
    assert_eq!(world.body(), "first");
}

/// Adding to a project that declares the marketplace at a ref installs what
/// that ref names, and adding what the machine already holds moves nothing.
#[test]
fn an_add_takes_the_projects_ref_and_never_moves_what_is_installed() {
    let world = Declared::at("add-at-a-ref", |_| "v1".to_owned());
    publish(&world.market, "second");
    world
        .app()
        .marketplace()
        .add(&format!("file://{}", world.market.root().display()))
        .unwrap();
    let add = || {
        world
            .app()
            .project()
            .add(
                "flow",
                "ai",
                &world.project,
                &AlwaysTrust,
                &uze_application::NoNameCollisionAuthority,
            )
            .unwrap();
    };

    add();
    assert_eq!(world.body(), "first");

    world.declare("main");
    add();
    assert_eq!(world.body(), "first");
}
