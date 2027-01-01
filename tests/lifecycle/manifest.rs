//! The authored manifest, exercised as a person meets it: a project that has declared nothing, a project set up by an
//! explicit command, and a manifest somebody has since edited by hand.
//!
//! These go through `UzeApplication` rather than `uze_core` directly,
//! because the guarantee being tested is a product one — what the files on
//! disk look like after a command — not the shape of a struct.

use std::fs;

use uze_application::UzeApplication;
use uze_core::{UzeHome, manifest, trust::AlwaysTrust};
use uze_workspace::worktree::CompletionBehavior;

/// A real repository, because a manifest declaring links is validated
/// against what the repository ignores — a bare directory would pass tests
/// the product would fail.
fn project(label: &str) -> (UzeApplication, uze_testkit::git::Repository) {
    let repository = uze_testkit::git::Repository::new(label);
    repository.commit_file("README.md", "# p\n");
    let home = uze_testkit::temp::scratch(&format!("{label}-home"));
    (
        UzeApplication::new(UzeHome::at(home), Vec::new()),
        repository,
    )
}

#[test]
fn a_project_that_has_declared_nothing_is_left_untouched_by_reading_it() {
    let (application, repository) = project("manifest-read-only");
    let root = repository.root().to_path_buf();
    let before: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();

    application.context().inspect(&root).unwrap();
    application.project().plan(&root).unwrap();

    let after: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(
        before.len(),
        after.len(),
        "inspecting a project must not create anything: {after:?}"
    );
    assert!(!manifest::manifest_path_for(&root).exists());
}

#[test]
fn install_sets_the_project_up_and_declares_nothing_for_it() {
    let (application, repository) = project("manifest-install-creates");
    let root = repository.root().to_path_buf();

    application.project().install(&root, &AlwaysTrust).unwrap();

    let written = fs::read_to_string(manifest::manifest_path_for(&root)).unwrap();
    assert!(
        written.contains("# marketplaces:"),
        "the package manager's vocabulary is written out, commented: {written}"
    );
    assert!(
        !written.contains("workspace"),
        "and nothing of the workspace's: {written}"
    );
    assert_eq!(
        uze_workspace::declaration::policy(&root).unwrap(),
        uze_workspace::worktree::WorktreePolicy::default(),
        "showing the options must not declare any of them"
    );
}

#[test]
fn install_run_twice_leaves_the_manifest_byte_identical() {
    let (application, repository) = project("manifest-install-idempotent");
    let root = repository.root().to_path_buf();
    application.project().install(&root, &AlwaysTrust).unwrap();
    let first = fs::read_to_string(manifest::manifest_path_for(&root)).unwrap();

    application.project().install(&root, &AlwaysTrust).unwrap();
    let second = fs::read_to_string(manifest::manifest_path_for(&root)).unwrap();

    assert_eq!(first, second);
}

/// The other act that declares something: the workspace client changing the
/// policy. A project that skipped `uze install` and opened the client
/// straight away has no manifest, and the first declaration is what creates
/// one — the file arrives by intent, still, just not `install`'s.
#[test]
fn declaring_the_policy_from_the_client_creates_the_manifest_and_states_it_first() {
    let (application, repository) = project("manifest-policy-click");
    let root = repository.root().to_path_buf();
    assert!(
        !manifest::manifest_path_for(&root).exists(),
        "the fixture must start with nothing declared"
    );

    let consequence = application
        .workspace()
        .completion_change_consequence(&root)
        .expect("a git repository has a policy to declare");
    assert!(
        consequence.creates_manifest,
        "the caller must be able to say a tracked file is about to appear"
    );
    assert_eq!(consequence.manifest, manifest::manifest_path_for(&root));

    assert!(
        application
            .workspace()
            .set_completion(&root, Some(CompletionBehavior::Push))
            .unwrap()
    );
    assert_eq!(
        uze_workspace::declaration::policy(&root)
            .unwrap()
            .completion,
        Some(CompletionBehavior::Push)
    );
    assert!(
        !application
            .workspace()
            .completion_change_consequence(&root)
            .unwrap()
            .creates_manifest,
        "the file exists now; a second change edits it"
    );
}

#[test]
fn install_never_rewrites_a_manifest_somebody_authored() {
    let (application, repository) = project("manifest-install-preserves");
    let root = repository.root().to_path_buf();
    let authored = "# ours\nworkspace:\n  delivery: push   # decided in the RFC\n";
    fs::write(manifest::manifest_path_for(&root), authored).unwrap();

    application.project().install(&root, &AlwaysTrust).unwrap();

    assert_eq!(
        fs::read_to_string(manifest::manifest_path_for(&root)).unwrap(),
        authored
    );
}

#[test]
fn a_typo_in_the_manifest_is_named_rather_than_ignored() {
    let (application, repository) = project("manifest-typo");
    let root = repository.root().to_path_buf();
    fs::write(
        manifest::manifest_path_for(&root),
        "workspace:\n  delivry: pr\n",
    )
    .unwrap();

    // The section is the workspace's, so the workspace names the typo; the
    // package manager reads the file without failing over it.
    let error = uze_workspace::declaration::declared(&root)
        .expect_err("a misspelled field must not be silently dropped");
    assert!(error.to_string().contains("delivry"), "{error}");
    application
        .context()
        .inspect(&root)
        .expect("a workspace section never fails a package command");
}

/// Scope: exactly one declaration per repository, in the checkout the
/// worktrees are born from. These hold by construction today — the policy
/// is read from `primary_checkout` — which is precisely why they are worth
/// pinning: nothing stops a future caller passing a worktree's own path.
mod policy_scope {
    use super::*;

    #[test]
    fn an_isolated_checkout_inherits_the_primary_and_cannot_override_it() {
        let (application, repository) = project("policy-scope-inherit");
        let root = repository.root().to_path_buf();
        fs::write(
            manifest::manifest_path_for(&root),
            "workspace:\n  delivery: push\n",
        )
        .unwrap();

        let checkout = root.join(".worktrees/agent-x");
        repository.git(&[
            "worktree",
            "add",
            "-b",
            "agent/x",
            &checkout.display().to_string(),
            "HEAD",
        ]);
        // A manifest inside the checkout must not be the one that counts.
        fs::write(
            manifest::manifest_path_for(&checkout),
            "workspace:\n  delivery: merge\n",
        )
        .unwrap();

        let policy = application.workspace().delivery_policy(&checkout).unwrap();
        assert_eq!(
            policy.completion,
            Some("push"),
            "the primary checkout owns the policy; a worktree inherits it"
        );
    }

    /// The reason no machine-scoped default may resolve an undeclared
    /// policy: two developers must project the same `AGENTS.md`.
    #[test]
    fn an_undeclared_policy_resolves_the_same_for_two_different_homes() {
        let repository = uze_testkit::git::Repository::new("policy-scope-machines");
        repository.commit_file("README.md", "# p\n");
        let root = repository.root().to_path_buf();
        fs::write(manifest::manifest_path_for(&root), "workspace: {}\n").unwrap();

        let policies: Vec<Option<&str>> = ["home-a", "home-b"]
            .into_iter()
            .map(|label| {
                let application =
                    UzeApplication::new(UzeHome::at(uze_testkit::temp::scratch(label)), Vec::new());
                application
                    .workspace()
                    .delivery_policy(&root)
                    .unwrap()
                    .completion
            })
            .collect();

        assert_eq!(policies[0], policies[1]);
        assert_eq!(
            policies[0], None,
            "the built-in default — no delivery — not a machine's taste"
        );
    }
}

/// A marketplace repository beside `under`, driven through *its* Git
/// guard.
///
/// Deliberately not a second `uze_testkit::git::Repository`: that takes a
/// process-wide env lock which is not reentrant, so two of them on one
/// thread deadlock. `git_in` runs Git somewhere else under the guard the
/// caller already holds, which is what this needs.
fn marketplace_beside(
    under: &uze_testkit::git::Repository,
    at: &std::path::Path,
    body: &str,
) -> String {
    fs::create_dir_all(at.join("plugins/flow/skills/one")).unwrap();
    fs::write(
        at.join("plugins/flow/plugin.json"),
        r#"{"name":"flow","description":"d"}"#,
    )
    .unwrap();
    write_skill(at, body);
    fs::write(
        at.join("marketplace.json"),
        r#"{"name":"mkt","plugins":[{"name":"flow","source":"./plugins/flow"}]}"#,
    )
    .unwrap();
    under.git_in(at, &["init", "--quiet", "-b", "main", "."]);
    under.git_in(at, &["config", "user.name", "Test"]);
    under.git_in(at, &["config", "user.email", "t@example.invalid"]);
    under.git_in(at, &["add", "-A"]);
    under.git_in(at, &["commit", "-m", "first"]);
    under.git_in(at, &["rev-parse", "HEAD"]).trim().to_owned()
}

fn write_skill(at: &std::path::Path, body: &str) {
    fs::write(
        at.join("plugins/flow/skills/one/SKILL.md"),
        format!("---\nname: one\ndescription: d\n---\n\n{body}\n"),
    )
    .unwrap();
}

fn move_marketplace(
    under: &uze_testkit::git::Repository,
    at: &std::path::Path,
    body: &str,
) -> String {
    write_skill(at, body);
    under.git_in(at, &["add", "-A"]);
    under.git_in(at, &["commit", "-m", "second"]);
    under.git_in(at, &["rev-parse", "HEAD"]).trim().to_owned()
}

/// A refused update writes nothing: naming a plugin this project does not
/// declare is a mistake to report, and the one it does declare stays put.
#[test]
fn updating_a_plugin_this_project_does_not_declare_writes_nothing() {
    let (application, repository) = project("update-unknown");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "a first");

    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    application
        .project()
        .add(
            "flow",
            "mkt",
            &root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();
    let declared = fs::read_to_string(root.join("agents.yaml")).unwrap();
    move_marketplace(&repository, &market, "a second");

    let refused = application
        .project()
        .update(&root, Some("not-declared"), false, &AlwaysTrust);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        fs::read_to_string(root.join("agents.yaml")).unwrap(),
        declared
    );
    assert!(stored_skill(&application).contains("a first"));
}

/// The author's loop: a marketplace linked to a checkout follows the
/// working tree, and nothing of it reaches the project's files.
#[test]
fn a_linked_marketplace_follows_the_checkout_and_the_project_declares_its_source() {
    let (application, repository) = project("linked-project");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "first body");

    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    application
        .project()
        .add(
            "flow",
            "mkt",
            &root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();
    let declared = fs::read_to_string(root.join("agents.yaml")).unwrap();

    application.marketplace().link("mkt", &market).unwrap();

    // An edit with no commit behind it.
    write_skill(&market, "edited, never committed");
    let report = application
        .project()
        .update(&root, None, false, &AlwaysTrust)
        .unwrap();

    // The Store — what every harness reads — carries the edit.
    let stored = application
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .find(|plugin| plugin.id == "flow@mkt")
        .expect("the plugin is installed")
        .store_path
        .join("skills/one/SKILL.md");
    assert!(
        fs::read_to_string(&stored)
            .unwrap()
            .contains("edited, never committed"),
        "a linked marketplace follows the working tree"
    );

    assert_eq!(
        fs::read_to_string(root.join("agents.yaml")).unwrap(),
        declared,
        "the project goes on declaring what a collaborator can reach"
    );
    assert!(
        matches!(
            report.outcomes.as_slice(),
            [uze_application::application::UpdateOutcome::FollowedLink { .. }]
        ),
        "the ingest a project update made is reported, not held silently: {report:?}"
    );

    // UZE performed no Git on the operator's checkout: their edit is still
    // uncommitted, and their branch is untouched.
    let status = repository.git_in(&market, &["status", "--porcelain"]);
    assert!(
        status.contains("SKILL.md"),
        "the edit is still the operator's to commit: {status:?}"
    );
}

/// A linked marketplace resolves to the same checkout path however its
/// files change, so a machine update that compared where the bytes came
/// from called an edit "already current" while the Store took it in.
#[test]
fn a_machine_update_of_a_linked_edit_reports_the_package_updated() {
    use uze_application::application::UpdateOutcome;
    let (application, repository) = project("linked-machine-update");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "first body");
    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    application.marketplace().link("mkt", &market).unwrap();
    application
        .marketplace()
        .install_plugin("flow@mkt", &AlwaysTrust)
        .unwrap();

    let unchanged = application
        .project()
        .update(&root, Some("flow@mkt"), true, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(
            unchanged.outcomes.as_slice(),
            [UpdateOutcome::AlreadyCurrent { .. }]
        ),
        "nothing was edited: {unchanged:?}"
    );

    write_skill(&market, "edited, never committed");
    let edited = application
        .project()
        .update(&root, Some("flow@mkt"), true, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(
            edited.outcomes.as_slice(),
            [UpdateOutcome::FollowedLink { linked_source: checkout, .. }]
                if uze_platform::path::canonical(checkout).ok() == uze_platform::path::canonical(&market).ok()
        ),
        "the Store took the edit in from the working tree, and says so: {edited:?}"
    );
}

/// A project whose `flow@mkt` was installed at `pinned` from a marketplace
/// beside it, then linked to that marketplace's checkout, edited there with
/// no commit, followed by an update, and unlinked: the Store holds the edit.
struct Unlinked {
    application: UzeApplication,
    home: UzeHome,
    root: std::path::PathBuf,
    market: std::path::PathBuf,
    pinned: String,
}

fn unlinked_after_an_edit(label: &str) -> Unlinked {
    let repository = uze_testkit::git::Repository::new(label);
    repository.commit_file("README.md", "# p\n");
    let home = UzeHome::at(uze_testkit::temp::scratch(&format!("{label}-home")));
    let application = UzeApplication::new(home.clone(), Vec::new());
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    let pinned = marketplace_beside(&repository, &market, "pinned body");
    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    application
        .project()
        .add(
            "flow",
            "mkt",
            &root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();
    application.marketplace().link("mkt", &market).unwrap();
    write_skill(&market, "edited, never committed");
    application
        .project()
        .update(&root, None, false, &AlwaysTrust)
        .unwrap();
    assert!(stored_skill(&application).contains("edited, never committed"));
    assert!(application.marketplace().unlink("mkt").unwrap());
    // Unlinking leaves the bytes alone until something asks for them.
    assert!(stored_skill(&application).contains("edited, never committed"));
    Unlinked {
        application,
        home,
        root,
        market,
        pinned,
    }
}

fn stored_skill(application: &UzeApplication) -> String {
    let stored = application
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .find(|plugin| plugin.id == "flow@mkt")
        .expect("the plugin is installed")
        .store_path
        .join("skills/one/SKILL.md");
    fs::read_to_string(stored).unwrap()
}

fn pins_before_link(home: &UzeHome) -> std::collections::BTreeMap<String, String> {
    uze_core::state::marketplace_get(home, "mkt")
        .unwrap()
        .unwrap()
        .pinned_before_link
}

/// After `uze market unlink`, the next resolution puts back the commit the
/// plugin was pinned to before the link, from the marketplace's cached
/// clone, offline.
#[test]
fn the_update_after_an_unlink_puts_back_the_pinned_commit_from_the_cached_clone() {
    use uze_application::application::UpdateOutcome;
    let unlinked = unlinked_after_an_edit("unlink-restores");
    assert_eq!(
        pins_before_link(&unlinked.home).get("flow"),
        Some(&unlinked.pinned),
        "the link kept the commit the plugin was pinned to"
    );
    // No network: the marketplace's source is gone.
    fs::rename(
        &unlinked.market,
        unlinked.market.with_file_name("market-away"),
    )
    .unwrap();

    let report = unlinked
        .application
        .project()
        .update(&unlinked.root, None, false, &AlwaysTrust)
        .unwrap();

    assert!(
        matches!(
            report.outcomes.as_slice(),
            [UpdateOutcome::Moved { revision, .. }] if *revision == unlinked.pinned
        ),
        "{report:?}"
    );
    assert!(
        stored_skill(&unlinked.application).contains("pinned body"),
        "the Store holds the pinned commit's bytes again"
    );
    let installed = unlinked.application.plugins().list().unwrap();
    let flow = installed
        .iter()
        .find(|plugin| plugin.id == "flow@mkt")
        .unwrap();
    assert_eq!(
        flow.commit.as_deref(),
        Some(unlinked.pinned.as_str()),
        "the provenance is the pinned commit again"
    );
    assert!(
        pins_before_link(&unlinked.home).is_empty(),
        "a restored pin is forgotten"
    );
}

/// The same with the pinned commit out of the cached clone and no network:
/// it is said to need the network, and what the checkout delivered stays —
/// until the network is back.
#[test]
fn an_unlinked_plugin_whose_pin_is_not_cached_needs_the_network_and_keeps_its_bytes() {
    use uze_application::application::UpdateOutcome;
    let unlinked = unlinked_after_an_edit("unlink-offline");
    let away = unlinked.market.with_file_name("market-away");
    fs::rename(&unlinked.market, &away).unwrap();
    fs::remove_dir_all(unlinked.home.marketplace_cache_dir()).unwrap();

    let report = unlinked
        .application
        .project()
        .update(&unlinked.root, None, false, &AlwaysTrust)
        .unwrap();

    assert!(
        matches!(
            report.outcomes.as_slice(),
            [UpdateOutcome::Held { reason, .. }] if reason.contains("needs the network")
        ),
        "{report:?}"
    );
    assert!(stored_skill(&unlinked.application).contains("edited, never committed"));
    assert_eq!(
        pins_before_link(&unlinked.home).get("flow"),
        Some(&unlinked.pinned),
        "the pin waits for the network"
    );

    // The network is back: the install puts the pinned commit back.
    fs::rename(&away, &unlinked.market).unwrap();
    unlinked
        .application
        .project()
        .install(&unlinked.root, &AlwaysTrust)
        .unwrap();
    assert!(stored_skill(&unlinked.application).contains("pinned body"));
    assert!(pins_before_link(&unlinked.home).is_empty());
}

/// Machine maintenance, which `doctor` and the workspace run, is a
/// resolution too: it puts the pinned commit back without asking anyone.
#[test]
fn maintenance_after_an_unlink_puts_back_the_pinned_commit() {
    let unlinked = unlinked_after_an_edit("unlink-maintain");

    let report = unlinked.application.health().maintain();

    assert!(
        report
            .outcomes
            .iter()
            .any(|outcome| outcome.to_string().contains("pinned to before the link")),
        "{report:?}"
    );
    assert!(stored_skill(&unlinked.application).contains("pinned body"));
}

/// Maintenance never contacts the network (ADR-037): a pinned commit the
/// cached clone lacks is reported as needing the network, with no fetch,
/// though the marketplace is reachable; `update` is what fetches it.
#[test]
fn maintenance_fetches_no_pinned_commit_the_cached_clone_lacks() {
    let unlinked = unlinked_after_an_edit("unlink-maintain-offline");
    fs::remove_dir_all(unlinked.home.marketplace_cache_dir()).unwrap();

    let report = unlinked.application.health().maintain();

    assert!(
        report.outcomes.iter().any(|outcome| matches!(
            outcome,
            uze_application::application::MaintenanceOutcome::NeedsNetwork { .. }
        )),
        "{report:?}"
    );
    assert!(
        !unlinked.home.marketplace_cache_dir().exists(),
        "maintenance cloned the marketplace"
    );
    assert!(stored_skill(&unlinked.application).contains("edited, never committed"));
    assert_eq!(
        pins_before_link(&unlinked.home).get("flow"),
        Some(&unlinked.pinned),
        "the pin waits for a command that may fetch"
    );
}

/// Linking refuses a checkout holding some other repository: a link says
/// "read this marketplace here", and a directory holding a different
/// project is not that marketplace wherever it sits.
#[test]
fn linking_to_a_foreign_checkout_is_refused() {
    let (application, repository) = project("linked-foreign");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "a");
    let stranger = root.parent().unwrap().join("stranger");
    marketplace_beside(&repository, &stranger, "b");

    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();

    let refused = application.marketplace().link("mkt", &stranger);

    assert!(refused.is_err(), "{refused:?}");
}

/// On a machine with no working copy yet, linking is how one comes to be:
/// the marketplace's source is cloned where the link points, and the link
/// then reads that clone like any other.
#[test]
fn linking_to_an_absent_checkout_clones_the_marketplace_there() {
    let (application, repository) = project("linked-absent");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "a");
    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    let absent = root.parent().unwrap().join("new-machine").join("market");
    let empty = root.parent().unwrap().join("made-by-hand");
    fs::create_dir_all(&empty).unwrap();

    for checkout in [&absent, &empty] {
        let cloned = application.marketplace().link("mkt", checkout).unwrap();

        assert!(cloned, "{} had nothing to read", checkout.display());
        assert!(
            checkout
                .join(uze_core::anchor::MARKETPLACE_MANIFEST_NAME)
                .is_file(),
            "the clone holds the marketplace"
        );
        assert_eq!(
            repository.git_in(checkout, &["rev-parse", "HEAD"]),
            repository.git_in(&market, &["rev-parse", "HEAD"]),
        );
    }
}

/// A contributor cloning a project whose author declared a marketplace only
/// they have gets the rest of the environment, and is told what is missing
/// — rather than nothing at all.
#[test]
fn an_unreachable_marketplace_is_skipped_and_named_and_the_rest_installs() {
    let (application, repository) = project("unreachable-market");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "reachable");

    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    application
        .project()
        .add(
            "flow",
            "mkt",
            &root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    // A second marketplace the author has and nobody else does.
    let manifest = root.join("agents.yaml");
    let declared = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        format!(
            "{declared}  theirs:\n    path: /nonexistent/theirs\n    plugins:\n      - other\n"
        ),
    )
    .unwrap();

    let report = application.project().install(&root, &AlwaysTrust).unwrap();

    match report {
        uze_application::application::InstallReport::Installed(done) => {
            let uze_application::application::InstalledProject { skipped, .. } = *done;
            assert_eq!(skipped.len(), 1, "{skipped:?}");
            assert_eq!(skipped[0].plugin, "other");
            assert!(
                skipped[0].reason.contains("/nonexistent/theirs"),
                "the skip names what this machine does not have: {}",
                skipped[0].reason
            );
        }
        other => panic!("the reachable half must still install: {other:?}"),
    }

    // The reachable plugin is installed and delivered.
    assert!(
        application
            .plugins()
            .list()
            .unwrap()
            .iter()
            .any(|plugin| plugin.id == "flow@mkt"),
        "the reachable marketplace's plugin is installed"
    );
}

/// A marketplace read from a checkout on this machine is followed there: a
/// commit never pushed exists on no remote, and an update that resolved the
/// repository's identity instead would fail or stand still.
#[test]
fn update_resolves_what_the_manifest_declares_not_what_the_package_requested() {
    let (application, repository) = project("update-declared-ref");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "first body");

    application
        .marketplace()
        .add(&market.to_string_lossy())
        .unwrap();
    application
        .project()
        .add(
            "flow",
            "mkt",
            &root,
            &AlwaysTrust,
            &uze_application::NoNameCollisionAuthority,
        )
        .unwrap();

    let moved_to = move_marketplace(&repository, &market, "second body");

    let report = application
        .project()
        .update(&root, None, false, &AlwaysTrust)
        .unwrap();

    assert!(
        matches!(
            report.outcomes.as_slice(),
            [uze_application::application::UpdateOutcome::Moved { revision, .. }]
                if revision.contains(&moved_to)
        ),
        "{report:?}"
    );
    assert!(stored_skill(&application).contains("second body"));
}

/// Two plugins of one marketplace are resolved from one fetch, and each
/// answers for itself whether it moved.
#[test]
fn update_reports_every_plugin_of_one_marketplace_that_moved() {
    let (application, repository) = project("update-two-plugins");
    let root = repository.root().to_path_buf();
    let market = root.parent().unwrap().join("market");
    marketplace_beside(&repository, &market, "first body");
    fs::create_dir_all(market.join("plugins/tide/skills/two")).unwrap();
    fs::write(
        market.join("plugins/tide/plugin.json"),
        r#"{"name":"tide","description":"d"}"#,
    )
    .unwrap();
    let write_tide = |body: &str| {
        fs::write(
            market.join("plugins/tide/skills/two/SKILL.md"),
            format!("---\nname: two\ndescription: d\n---\n\n{body}\n"),
        )
        .unwrap();
    };
    write_tide("first body");
    fs::write(
        market.join("marketplace.json"),
        r#"{"name":"mkt","plugins":[{"name":"flow","source":"./plugins/flow"},{"name":"tide","source":"./plugins/tide"}]}"#,
    )
    .unwrap();
    repository.git_in(&market, &["add", "-A"]);
    repository.git_in(&market, &["commit", "-m", "tide"]);

    application
        .marketplace()
        .add(&format!("file://{}", market.display()))
        .unwrap();
    for plugin in ["flow", "tide"] {
        application
            .project()
            .add(
                plugin,
                "mkt",
                &root,
                &AlwaysTrust,
                &uze_application::NoNameCollisionAuthority,
            )
            .unwrap();
    }

    write_tide("second body");
    move_marketplace(&repository, &market, "second body");

    let report = application
        .project()
        .update(&root, None, false, &AlwaysTrust)
        .unwrap();

    assert!(
        report.outcomes.iter().all(|outcome| matches!(
            outcome,
            uze_application::application::UpdateOutcome::Moved { .. }
        )),
        "{report:?}"
    );
    assert_eq!(report.outcomes.len(), 2, "{report:?}");
}

/// [`project`], keeping the machine's home to read its Store from.
fn built_in_project(label: &str) -> (UzeApplication, uze_testkit::git::Repository, UzeHome) {
    let repository = uze_testkit::git::Repository::new(label);
    repository.commit_file("README.md", "# p\n");
    let home = UzeHome::at(uze_testkit::temp::scratch(&format!("{label}-home")));
    (
        UzeApplication::new(home.clone(), Vec::new()),
        repository,
        home,
    )
}

/// The Store's copy of `name@uze`, if it holds one.
fn stored_built_in(home: &UzeHome, name: &str) -> Option<uze_core::store::StoredPackage> {
    uze_core::UzeStore::new(home.clone())
        .packages()
        .unwrap()
        .into_iter()
        .find(|package| package.id.as_str() == format!("{name}@uze"))
}

fn plugins_installed(report: &uze_application::application::InstallReport) -> Vec<String> {
    match report {
        uze_application::application::InstallReport::Installed(done) => done.plugins.clone(),
        _ => Vec::new(),
    }
}

#[test]
fn adding_a_built_in_plugin_declares_it_with_no_source() {
    let (application, repository) = project("built-in-add");
    let root = repository.root().to_path_buf();

    let report = application
        .project()
        .add(
            "workspace",
            manifest::BUILT_IN_MARKETPLACE,
            &root,
            &AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
        )
        .unwrap();

    assert!(report.declared);
    let declared = manifest::load(&root).unwrap().unwrap();
    let uze = &declared.marketplaces[manifest::BUILT_IN_MARKETPLACE];
    assert_eq!(uze.plugins, ["workspace"]);
    assert!(uze.git.is_none() && uze.path.is_none(), "{uze:?}");
}

#[test]
fn adding_the_bundled_plugin_declares_nothing() {
    let (application, repository) = project("built-in-bundled");
    let root = repository.root().to_path_buf();

    application
        .project()
        .add(
            "uze",
            manifest::BUILT_IN_MARKETPLACE,
            &root,
            &AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
        )
        .unwrap();

    assert!(!manifest::manifest_path_for(&root).exists());
}

/// A clone carrying only the manifest installs the built-in plugin from
/// the binary, and a second install moves nothing.
#[test]
fn a_built_in_plugin_installs_from_the_manifest_alone() {
    let (application, repository, home) = built_in_project("built-in-clone");
    let root = repository.root().to_path_buf();
    fs::write(
        manifest::manifest_path_for(&root),
        "marketplaces:\n  uze:\n    plugins: [workspace]\n",
    )
    .unwrap();

    let first = application.project().install(&root, &AlwaysTrust).unwrap();
    assert_eq!(plugins_installed(&first), ["workspace"]);
    assert!(stored_built_in(&home, "workspace").is_some());

    let again = application.project().install(&root, &AlwaysTrust).unwrap();
    assert!(
        matches!(
            again,
            uze_application::application::InstallReport::NoChanges
        ),
        "{again:?}"
    );
}

/// The binary is a built-in plugin's only source, so bytes another uze build
/// left on the machine are replaced by both commands, and the project keeps
/// no record of which build that was.
#[test]
fn a_built_in_plugin_follows_the_binary_it_runs() {
    use uze_application::application::{InstallReport, UpdateOutcome};
    let (application, repository, home) = built_in_project("built-in-follows");
    let root = repository.root().to_path_buf();
    fs::write(
        manifest::manifest_path_for(&root),
        "marketplaces:\n  uze:\n    plugins: [workspace]\n",
    )
    .unwrap();
    application.project().install(&root, &AlwaysTrust).unwrap();
    let leave_another_builds_bytes = || {
        let stored = stored_built_in(&home, "workspace").unwrap();
        fs::write(stored.root.join("README.md"), "another build's readme\n").unwrap();
    };
    let holds_this_binarys = || {
        let stored = stored_built_in(&home, "workspace").unwrap();
        !fs::read_to_string(stored.root.join("README.md"))
            .unwrap()
            .contains("another build")
    };

    leave_another_builds_bytes();
    let report = application.project().install(&root, &AlwaysTrust).unwrap();
    assert!(
        matches!(&report, InstallReport::Installed(done)
            if done.plugins.is_empty() && done.updated == ["workspace"]),
        "{report:?}"
    );
    assert!(holds_this_binarys());

    leave_another_builds_bytes();
    let report = application
        .project()
        .update(&root, Some("workspace"), false, &AlwaysTrust)
        .unwrap();
    assert!(
        matches!(report.outcomes.as_slice(), [UpdateOutcome::Moved { .. }]),
        "{report:?}"
    );
    assert!(holds_this_binarys());
}
