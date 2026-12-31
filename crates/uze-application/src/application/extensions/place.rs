//! The place a declared extension is judged in: where the operator enables
//! it and what its per-project store is kept by (`extension-anywhere` D1).

use std::path::{Path, PathBuf};

use uze_core::anchor::{AnchorKind, resolve_anchor};

/// `directory` with its links followed, or as it is when it is not there.
/// A place is read from the words of a path (an agent's slot is), so a
/// link is followed before it is.
pub(super) fn resolved(directory: &Path) -> PathBuf {
    uze_platform::path::canonical(directory).unwrap_or_else(|_| directory.to_path_buf())
}

/// The place `directory`, already [`resolved`], belongs to: its project, or
/// the directory itself where it belongs to none.
///
/// A repository no extension may read (`in_checkout` is false in it) is not
/// a project either, unless an `agents.yaml` declares one: with a dotfiles
/// repository in the home directory, every folder under it would otherwise
/// be the one place `~`, sharing one enabling and one store.
pub(super) fn place_of(directory: &Path, in_checkout: bool) -> PathBuf {
    if in_checkout || is_declared(directory) {
        crate::project_root_of(directory)
    } else {
        directory.to_path_buf()
    }
}

/// Whether an `agents.yaml` anchors the project `directory` belongs to.
fn is_declared(directory: &Path) -> bool {
    resolve_anchor(&crate::slot_key(directory))
        .is_ok_and(|anchor| matches!(anchor.kind, AnchorKind::Consumer | AnchorKind::Hybrid))
}

#[cfg(test)]
mod tests {
    use crate::ExtensionRunner;
    use crate::application::extensions::runner::tests::World;

    /// A link is followed before the place is read from the path's words:
    /// a slot's name in one project does not stand for another repository.
    // Unix only: making a link takes no privilege there.
    #[cfg(unix)]
    #[test]
    fn a_link_named_as_a_slot_is_judged_where_it_leads() {
        let world = World::new("runner-linked-slot");
        world.enabled();
        let other = world.scratch.join("other");
        std::fs::create_dir_all(other.join(".planning")).unwrap();
        std::fs::write(other.join(".planning/STATE.md"), "elsewhere").unwrap();
        uze_testkit::git::isolated_git_in(&other, &["init", "-q"]);
        let slot = world.checkout.join(".worktrees/a1");
        std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&other, &slot).unwrap();
        assert_eq!(
            world.ask(&ExtensionRunner::new(), &world.state_from(&slot)),
            uze_contract::Answer::withheld("needs enabling in this project")
        );
    }
}
