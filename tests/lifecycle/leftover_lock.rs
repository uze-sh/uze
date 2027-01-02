//! The lock earlier releases generated beside `agents.yaml`: nothing reads
//! it, `install` and `status` say so in the main working tree, and its bytes
//! are the person's to delete.

use std::{fs, path::Path};

use uze_application::{UzeApplication, application::InstallReport};
use uze_core::{UzeHome, project_earlier::LEFTOVER_LOCK, trust::AlwaysTrust};
use uze_testkit::git::Repository;

/// What an earlier release wrote: a plugin the project never declares here,
/// pinned at a repository that does not exist.
const GENERATED: &str = "version: 1\nuze: 1.0.0-beta.27\nmarketplaces:\n  ai:\n    git: https://example.invalid/ai.git\n    revision: 02d2c9831eb619821c574622a78bbc5f6189485a\nplugins:\n  flow:\n    marketplace: ai\n    integrity: sha256:aaaa\n";

/// A project whose `agents.yaml` declares nothing and whose lock is `lock`,
/// both committed.
fn project_holding(label: &str, lock: &str) -> (UzeApplication, Repository) {
    let repository = Repository::new(label);
    repository.commit_file("agents.yaml", "");
    repository.commit_file(LEFTOVER_LOCK, lock);
    let home = UzeHome::at(uze_testkit::temp::scratch(&format!("{label}-home")));
    (UzeApplication::new(home, Vec::new()), repository)
}

fn status_names_it(app: &UzeApplication, root: &Path) -> bool {
    app.health().status(root).unwrap().drift.unread_files == [LEFTOVER_LOCK]
}

fn install(app: &UzeApplication, root: &Path) -> InstallReport {
    app.project().install(root, &AlwaysTrust).unwrap()
}

#[test]
fn a_generated_lock_is_named_unread_and_keeps_its_bytes() {
    let (app, repository) = project_holding("leftover-generated", GENERATED);
    let root = repository.root();

    assert!(status_names_it(&app, root));
    for run in ["first", "again"] {
        let report = install(&app, root);
        assert!(
            matches!(&report, InstallReport::Installed(done)
            if done.plugins.is_empty() && done.unread_files == [LEFTOVER_LOCK]),
            "{run}: {report:?}"
        );
    }
    assert!(
        app.plugins().list().unwrap().is_empty(),
        "nothing the lock pins is installed"
    );
    assert_eq!(
        fs::read_to_string(root.join(LEFTOVER_LOCK)).unwrap(),
        GENERATED
    );

    fs::remove_file(root.join(LEFTOVER_LOCK)).unwrap();
    assert!(!status_names_it(&app, root));
    assert!(matches!(install(&app, root), InstallReport::NoChanges));
}

#[test]
fn a_file_of_that_name_uze_did_not_generate_is_not_named() {
    let (app, repository) = project_holding("leftover-foreign", "agents:\n  reviewer: 1.2.0\n");

    assert!(!status_names_it(&app, repository.root()));
    assert!(matches!(
        install(&app, repository.root()),
        InstallReport::NoChanges
    ));
}

/// A slot's files are its branch's, and the main working tree is where the
/// person is told once.
#[test]
fn a_linked_worktree_says_nothing_of_it() {
    let (app, repository) = project_holding("leftover-slot", GENERATED);
    let slot = repository.root().join(".worktrees").join("agent");
    repository.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "agent/slot",
        &slot.display().to_string(),
    ]);

    assert!(slot.join(LEFTOVER_LOCK).is_file());
    assert!(!status_names_it(&app, &slot));
    assert!(matches!(install(&app, &slot), InstallReport::NoChanges));
}
