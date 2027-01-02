//! What the CLI says about extensions, which only the workspace installs:
//! `uze status` reports each one's state, and a verb that takes a plugin
//! names where one is managed instead of failing to find it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use uze_testkit::process::{IsolatedHome, NotLaunchedByUze};

const BAND: &str = "gsd-band@studio";

/// A machine with the `gsd` fixture extensions' marketplace added, and a
/// project that is a Git repository of its own.
struct World {
    root: PathBuf,
    project: PathBuf,
}

impl World {
    /// `band` rewrites the `gsd-band` manifest before the marketplace is
    /// staged, as an author's next release would.
    fn new(label: &str, band: impl FnOnce(&str) -> String) -> Self {
        Self::rooted_at(uze_testkit::temp::scratch(label), band)
    }

    fn rooted_at(root: PathBuf, band: impl FnOnce(&str) -> String) -> Self {
        let market = root.join("market");
        uze_testkit::marketplace::stage_extensions(&market, "studio", &["gsd-band", "gsd-panel"]);
        let manifest = market.join("extensions/gsd-band/extension.kdl");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(&manifest, band(&text)).unwrap();
        uze_testkit::git::commit_everything_in(&market);
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        uze_testkit::git::isolated_git_in(&project, &["init", "-q"]);
        let world = Self { root, project };
        let added = world.uze(
            &world.root,
            &["market", "add", &market.display().to_string()],
        );
        assert!(added.status.success(), "{}", stderr(&added));
        world
    }

    fn uze(&self, cwd: &Path, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_uze"));
        command
            .current_dir(cwd)
            .env("UZE_HOME", self.root.join("uze"))
            .isolated_home(&self.root)
            .not_launched_by_uze()
            .env("PATH", uze_testkit::process::system_path())
            .args(args)
            .output()
            .unwrap()
    }

    /// Both extensions installed, as the workspace's Marketplace does it.
    fn installed(&self) {
        let home = uze_application::UzeHome::at(self.root.join("uze"));
        let app = uze_application::UzeApplication::new(home, Vec::new());
        for id in [BAND, "gsd-panel@studio"] {
            let identity = uze_application::ExtensionIdentity::parse(id).unwrap();
            app.extensions().install(&identity).unwrap();
        }
    }

    /// The band accepted and enabled everywhere, as the workspace's own
    /// Enable records it.
    fn band_enabled_everywhere(&self) {
        let record = serde_json::json!({
            "schema_version": 2,
            "extensions": { BAND: {
                "accepted_grants": ["read:checkout"],
                "accepted_digest": "sha256:earlier",
                "accepted_at": 1,
                "enabled_in": [],
                "enabled_everywhere": true,
            } }
        });
        let state = self.root.join("uze/state/extensions");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("consent.json"), record.to_string()).unwrap();
    }

    fn status_json(&self) -> serde_json::Value {
        let status = self.uze(&self.project, &["status", "--format", "json"]);
        assert!(status.status.success(), "{}", stderr(&status));
        serde_json::from_slice(&status.stdout).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn band_of(extensions: &serde_json::Value) -> serde_json::Value {
    extensions
        .as_array()
        .unwrap()
        .iter()
        .find(|extension| extension["id"] == "gsd-band")
        .cloned()
        .unwrap_or_else(|| panic!("no gsd-band in {extensions}"))
}

#[test]
fn status_reports_each_extension_and_its_state() {
    let world = World::new("cli-extensions-status", str::to_owned);
    world.installed();

    let band = band_of(&world.status_json()["extensions"]);
    assert_eq!(band["condition"], "needs-consent");
    assert_eq!(band["grants"], serde_json::json!(["read:checkout"]));

    let text = world.uze(&world.project, &["status"]);
    let text = stdout(&text);
    assert!(text.contains("Extensions"), "{text}");
    let row = text
        .lines()
        .find(|line| line.contains(BAND))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(row.contains("needs consent"), "{row}");
    assert!(row.contains("wants read:checkout"), "{row}");
    assert!(
        text.lines()
            .any(|line| line.contains("gsd-panel@studio") && line.contains("runs nothing")),
        "{text}"
    );

    let machine = world.uze(&world.project, &["status", "-m"]);
    let machine = stdout(&machine);
    assert!(
        machine
            .lines()
            .any(|line| line.contains(BAND) && line.contains("needs consent")),
        "{machine}"
    );
}

#[test]
fn a_held_extension_is_listed_as_held_naming_the_new_grant() {
    let world = World::new("cli-extensions-held", |manifest| {
        manifest.replace(
            "wants \"read:checkout\"",
            "wants \"read:checkout\" \"clipboard\"",
        )
    });
    world.installed();
    let record = serde_json::json!({
        "schema_version": 2,
        "extensions": {
            "gsd-band@studio": {
                "accepted_grants": ["read:checkout"],
                "accepted_digest": "sha256:earlier",
                "accepted_at": 1,
                "enabled_in": [],
            }
        }
    });
    std::fs::create_dir_all(world.root.join("uze/state/extensions")).unwrap();
    std::fs::write(
        world.root.join("uze/state/extensions/consent.json"),
        record.to_string(),
    )
    .unwrap();

    let band = band_of(&world.status_json()["extensions"]);
    assert_eq!(band["condition"], "held");
    assert_eq!(band["new_grants"], serde_json::json!(["clipboard"]));
    let text = stdout(&world.uze(&world.project, &["status"]));
    let row = text
        .lines()
        .find(|line| line.contains(BAND))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(row.contains("held"), "{row}");
    assert!(row.contains("its update wants clipboard"), "{row}");
}

/// Enabled everywhere, the reports say what of it needs a checkout, and in
/// a project that is no repository, why that part is absent there.
#[test]
fn the_reports_say_what_needs_a_checkout_and_why_it_is_absent_outside_one() {
    let outside = uze_testkit::temp::TempDir::outside_the_temporary_directory("cli-anywhere");
    let root = uze_platform::path::canonical(outside.path()).unwrap();
    let world = World::rooted_at(root.join("world"), str::to_owned);
    world.installed();
    world.band_enabled_everywhere();
    let notes = world.root.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("agents.yaml"), "marketplaces: {}\n").unwrap();

    let said = |cwd: &Path, args: &[&str]| {
        let output = world.uze(cwd, args);
        assert!(output.status.success(), "{}", stderr(&output));
        stdout(&output)
    };
    let text = said(&world.project, &["status"]);
    assert!(text.contains("enabled everywhere"), "{text}");
    assert!(text.contains("needs a checkout: read:checkout"), "{text}");
    assert!(
        !text.contains("absent here"),
        "a checkout has it all: {text}"
    );
    let text = said(&notes, &["status"]);
    assert!(text.contains("enabled everywhere"), "{text}");
    assert!(text.contains("needs a checkout: read:checkout"), "{text}");
    let why = format!(
        "absent here: {} is not inside a Git checkout",
        notes.display()
    );
    assert!(text.contains(&why), "{text}");
}

/// Every verb that takes a plugin says an extension is managed in the
/// workspace, as a mistake in the command, and changes nothing.
#[test]
fn a_plugin_verb_given_an_extension_names_the_workspace() {
    let world = World::new("cli-extensions-verbs", str::to_owned);
    for args in [
        &["add", BAND][..],
        &["add", "-m", BAND],
        &[BAND],
        &["update", BAND],
        &["update", "-m", BAND],
        &["remove", BAND],
        &["remove", "-m", BAND],
    ] {
        let refused = world.uze(&world.project, args);
        let said = stderr(&refused);
        assert_eq!(refused.status.code(), Some(2), "{args:?}: {said}");
        assert!(
            said.contains("gsd-band") && said.contains("extension") && said.contains("workspace"),
            "{args:?}: {said}"
        );
    }
    assert!(!world.project.join("agents.yaml").exists());
}

/// A project that declared one of uze's own extensions as a plugin, which
/// they once were, installs the rest and says where it stands now.
#[test]
fn a_declared_plugin_that_is_an_extension_now_is_skipped_and_said() {
    let world = World::new("cli-extensions-declared", str::to_owned);
    std::fs::write(
        world.project.join("agents.yaml"),
        format!(
            "marketplaces:\n  studio:\n    path: {}\n    plugins: [gsd-band]\n",
            world.root.join("market").display()
        ),
    )
    .unwrap();
    let installed = world.uze(&world.project, &["install"]);
    assert!(installed.status.success(), "{}", stderr(&installed));
    let said = format!("{}{}", stdout(&installed), stderr(&installed));
    assert!(said.contains("gsd-band"), "{said}");
    assert!(said.contains("recommends: [gsd-band@studio]"), "{said}");
}
