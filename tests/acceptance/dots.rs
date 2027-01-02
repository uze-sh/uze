//! A dots through the real binary: what each verb leaves, how it exits,
//! and that no harness starts on configuration a dots brought until a
//! person agreed to it.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use uze_core::UzeHome;
use uze_testkit::{
    fake_harness::{Action, FakeHarness},
    forge::{Answer, GitHttpServer},
    git::{commit_everything_in, isolated_git_in},
    temp::TestEnvironment,
};

use crate::util::uze_bin;

struct World {
    env: TestEnvironment,
    forge: GitHttpServer,
}

impl World {
    fn new() -> Self {
        let env = TestEnvironment::isolated();
        let served = env.root().join("served");
        fs::create_dir_all(&served).unwrap();
        let forge = GitHttpServer::start(&served, None, Answer::Git);
        Self { env, forge }
    }

    fn url(&self, name: &str) -> String {
        self.forge.url(&format!("{name}.git"))
    }

    fn publish(&self, name: &str, files: &[(&str, &str)]) {
        let author = self.env.root().join("authors").join(name);
        for (file, text) in files {
            let path = author.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        commit_everything_in(&author);
        let bare = self.env.root().join("served").join(format!("{name}.git"));
        let bare = bare.to_str().unwrap();
        isolated_git_in(&author, &["init", "--quiet", "--bare", "-b", "main", bare]);
        isolated_git_in(&author, &["push", "--quiet", bare, "HEAD:main"]);
    }

    /// `acme` declaring `back`, and a file Claude Code reads in it.
    fn brought(&self) -> PathBuf {
        self.publish("back", &[("main.rs", "")]);
        let yaml = format!("projects:\n  back:\n    git: {}\n", self.url("back"));
        self.publish(
            "acme",
            &[("dots.yaml", &yaml), (".claude/settings.json", "{}")],
        );
        let brought = self.uze(self.env.root(), &["dots", "add", &self.url("acme"), "work"]);
        assert!(brought.status.success(), "{}", said(&brought));
        assert!(said(&brought).contains(".claude/settings.json"));
        UzeHome::at(&self.env.uze_home).dots_dir().join("acme")
    }

    fn uze(&self, at: &Path, arguments: &[&str]) -> Output {
        self.env
            .command(uze_bin())
            .current_dir(at)
            .args(arguments)
            .output()
            .expect("uze must run")
    }
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn a_dots_made_outside_every_project_says_how_to_declare_one() {
    let world = World::new();
    let outside = world.env.root();

    let none = world.uze(outside, &["dots", "list"]);
    assert!(said(&none).contains("uze dots init") && said(&none).contains("uze dots add"));
    let made = world.uze(outside, &["dots", "init", "acme"]);
    assert!(made.status.success(), "{}", said(&made));
    assert!(
        said(&made).contains("uze dots project add") && said(&made).contains("--dots acme"),
        "{}",
        said(&made)
    );
    let listed = world.uze(outside, &["dots", "list"]);
    assert!(
        said(&listed).contains("changes not committed"),
        "{}",
        said(&listed)
    );
}

#[test]
fn a_project_added_with_no_dots_named_is_a_usage_error_naming_them() {
    let world = World::new();
    let outside = world.env.root();
    world.uze(outside, &["dots", "init", "acme"]);

    let refused = world.uze(
        outside,
        &["dots", "project", "add", "http://127.0.0.1:1/back.git"],
    );

    assert_eq!(refused.status.code(), Some(2), "{}", said(&refused));
    assert!(said(&refused).contains("--dots acme"), "{}", said(&refused));
}

#[test]
fn a_dots_is_pulled_and_pushed_with_git() {
    let world = World::new();
    for verb in ["pull", "push", "remove"] {
        let refused = world.uze(world.env.root(), &["dots", verb]);
        assert_eq!(refused.status.code(), Some(2));
        assert!(
            said(&refused).contains("a dots is a Git repository"),
            "{}",
            said(&refused)
        );
    }
}

#[test]
fn an_install_in_a_dots_that_leaves_something_out_exits_non_zero() {
    let world = World::new();
    let root = world.brought();
    let yaml = fs::read_to_string(root.join("dots.yaml")).unwrap();
    fs::write(
        root.join("dots.yaml"),
        format!("{yaml}  lost:\n    git: {}\n", world.url("lost")),
    )
    .unwrap();

    let installed = world.uze(&root, &["install"]);

    assert_eq!(installed.status.code(), Some(1), "{}", said(&installed));
    assert!(
        said(&installed).contains("1 project missing"),
        "{}",
        said(&installed)
    );
    let status = world.uze(&root, &["status"]);
    assert!(
        said(&status).contains("not cloned") && said(&status).contains("changes not committed"),
        "{}",
        said(&status)
    );
}

#[test]
fn a_purge_that_would_lose_work_stops_and_force_goes_on() {
    let world = World::new();
    let root = world.brought();
    fs::write(root.join("draft.md"), "x").unwrap();
    let back = world.env.root().join("work").join("back");

    let refused = world.uze(world.env.root(), &["uninstall", "--yes", "--purge"]);
    assert_eq!(refused.status.code(), Some(1), "{}", said(&refused));
    assert!(
        said(&refused).contains("acme") && said(&refused).contains("--purge --force"),
        "{}",
        said(&refused)
    );
    assert!(root.join("draft.md").is_file());

    let forced = world.uze(
        world.env.root(),
        &["uninstall", "--yes", "--purge", "--force"],
    );
    assert!(forced.status.success(), "{}", said(&forced));
    assert!(
        said(&forced).contains("changes not committed"),
        "the plan names what is lost: {}",
        said(&forced)
    );
    assert!(!world.env.uze_home.exists());
    assert!(back.join("main.rs").is_file());
}

/// With nobody to ask, and whatever is asked to be bypassed, no harness
/// starts in the dots. In a project of it, whose configuration is the
/// project's own, it starts as ever.
#[test]
fn no_harness_starts_on_what_a_dots_carries_until_a_person_agreed() {
    let world = World::new();
    let root = world.brought();
    let back = world.env.root().join("work").join("back");
    let shims = UzeHome::at(&world.env.uze_home).shims_dir();
    fs::create_dir_all(&shims).unwrap();
    let shim = shims.join(uze_platform::executable::file_name("claude"));
    uze_platform::executable::place_launcher(uze_bin(), &shim).unwrap();
    let real = world.env.root().join("real-bin");
    let claude = FakeHarness::new(&real, "claude")
        .on(["started"], Action::stdout("started"))
        .build();
    let start_with = |at: &Path, set: &[(&str, &str)], arguments: &[&str]| {
        world
            .env
            .command(&shim)
            .current_dir(at)
            .env("PATH", uze_testkit::process::path_with(&[&shims, &real]))
            .envs(set.iter().copied())
            .args(arguments)
            .output()
            .expect("the shim must run")
    };
    let start = |at: &Path, set: &[(&str, &str)]| start_with(at, set, &["started"]);

    for set in [
        &[][..],
        &[("UZE_BYPASS", "1")],
        &[(uze_terminal::launch::AGENT_IDENTITY_VARIABLE, "an-agent")],
    ] {
        let refused = start(&root, set);
        assert_eq!(
            refused.status.code(),
            Some(1),
            "{set:?}: {}",
            said(&refused)
        );
        assert!(
            said(&refused).contains(".claude/settings.json"),
            "{}",
            said(&refused)
        );
    }
    for named in [root.to_str().unwrap(), "../../uze/dots/acme"] {
        let refused = start_with(&back, &[], &["started", "--add-dir", named]);
        assert!(
            !refused.status.success() && said(&refused).contains(".claude/settings.json"),
            "{named}: {}",
            said(&refused)
        );
    }
    assert!(claude.invocations().is_empty());

    let project = start(&back, &[]);
    assert!(said(&project).contains("started"), "{}", said(&project));
    fs::remove_dir_all(root.join(".claude")).unwrap();
    let nothing_to_agree_to = start(&root, &[]);
    assert!(
        said(&nothing_to_agree_to).contains("started"),
        "{}",
        said(&nothing_to_agree_to)
    );
}
