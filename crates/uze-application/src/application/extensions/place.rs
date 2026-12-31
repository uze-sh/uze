//! Where a declared extension stands for a directory: the place it is
//! judged in, which is where the operator enables it and what its
//! per-project store is kept by, and the checkout it may use there or why
//! there is none (`extension-anywhere` D1, D11, D18).
//!
//! The one owner of that question. What runs an extension, what reports
//! it, what the workspace answers on its own and what it draws all ask
//! [`ExtensionPlace`], so none of them can say other than the rest.

use std::path::{Path, PathBuf};

use uze_core::anchor::{AnchorKind, resolve_anchor};

use super::{ExtensionCheckout, NotACheckout};
use crate::application::services::Extensions;

/// Where an agent stands, as declared extensions are concerned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionPlace {
    /// What the operator enables an extension in there.
    pub root: PathBuf,
    around: Result<Around, NotACheckout>,
}

/// The checkout an agent stands in, and the project it belongs to: the
/// place itself, or the one the place is nested in.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Around {
    checkout: ExtensionCheckout,
    owner: PathBuf,
}

impl ExtensionPlace {
    /// The place `root`, whose own checkout `checkout` is.
    pub fn in_checkout(root: PathBuf, checkout: ExtensionCheckout) -> Self {
        Self::in_checkout_of(root.clone(), checkout, root)
    }

    /// The place `root`, standing in a checkout of the project `owner`.
    pub fn in_checkout_of(root: PathBuf, checkout: ExtensionCheckout, owner: PathBuf) -> Self {
        Self {
            root,
            around: Ok(Around { checkout, owner }),
        }
    }

    /// The place `root`, where no extension has a checkout.
    pub fn without_checkout(root: PathBuf, why: NotACheckout) -> Self {
        Self {
            root,
            around: Err(why),
        }
    }

    /// The checkout an extension may use here, or why it has none. A
    /// project nested in a checkout is not handed the files around it
    /// unless the extension is enabled in the project they belong to, which
    /// is what `enabled_in` answers.
    pub fn checkout_for(
        &self,
        enabled_in: impl FnOnce(&Path) -> bool,
    ) -> Result<&ExtensionCheckout, NotACheckout> {
        let around = self.around.as_ref().map_err(Clone::clone)?;
        match self.lender() {
            Some(owner) if !enabled_in(owner) => Err(NotACheckout::OfAnotherProject {
                root: around.checkout.root.clone(),
                owner: owner.to_path_buf(),
            }),
            _ => Ok(&around.checkout),
        }
    }

    /// The other project the checkout here belongs to, when it is another's.
    pub(super) fn lender(&self) -> Option<&Path> {
        self.around
            .as_ref()
            .ok()
            .map(|around| around.owner.as_path())
            .filter(|owner| *owner != self.root)
    }
}

impl Extensions<'_> {
    /// Where an extension stands for an agent in `directory`. `None` for a
    /// directory that is gone. Asks Git, so never while drawing.
    pub fn place_here(&self, directory: &Path) -> Option<ExtensionPlace> {
        self.place_here_over(directory, |path| self.checkout(path))
    }

    /// [`Self::place_here`], with each checkout resolved by `checkout`.
    pub(crate) fn place_here_over(
        &self,
        directory: &Path,
        checkout: impl Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
    ) -> Option<ExtensionPlace> {
        let directory = uze_platform::path::canonical(directory).ok()?;
        Some(place_of(&directory, &checkout))
    }
}

/// `directory` with its links followed, or as it is when it is not there.
/// A place is read from the words of a path (an agent's slot is), so a
/// link is followed before it is.
pub(super) fn resolved(directory: &Path) -> PathBuf {
    uze_platform::path::canonical(directory).unwrap_or_else(|_| directory.to_path_buf())
}

/// Where an extension stands for `directory`, already [`resolved`].
pub(super) fn place_of(
    directory: &Path,
    checkout: &dyn Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
) -> ExtensionPlace {
    let own = checkout(directory);
    let root = root_of(directory, own.as_ref().ok(), checkout);
    ExtensionPlace {
        around: own.map(|own| Around {
            owner: root_of(&own.root, Some(&own), checkout),
            checkout: own,
        }),
        root,
    }
}

/// The root of the place `directory` belongs to, `own` being the checkout
/// it is in: its project, or the directory itself where it belongs to none.
///
/// A directory no extension may read is no project unless an `agents.yaml`
/// declares one: with a repository or a marketplace in the home directory,
/// every folder under it would otherwise be the one place `~`, sharing one
/// enabling and one store. So the project is taken only where it would be
/// accepted itself, then the repository a slot was made from, then the
/// checkout.
fn root_of(
    directory: &Path,
    own: Option<&ExtensionCheckout>,
    checkout: &dyn Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
) -> PathBuf {
    let project = crate::project_root_of(directory);
    if is_declared(directory) {
        return project;
    }
    let Some(own) = own else {
        return directory.to_path_buf();
    };
    if checkout(&project).is_ok() {
        return project;
    }
    checkout(&crate::slot_key(directory))
        .map_or_else(|_| own.root.clone(), |made_from| made_from.root)
}

/// Whether an `agents.yaml` anchors the project `directory` belongs to.
fn is_declared(directory: &Path) -> bool {
    resolve_anchor(&crate::slot_key(directory))
        .is_ok_and(|anchor| matches!(anchor.kind, AnchorKind::Consumer | AnchorKind::Hybrid))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use crate::ExtensionRunner;
    use crate::application::extensions::checkout::extension_checkout;
    use crate::application::extensions::runner::World;

    fn init(at: &Path) {
        uze_testkit::git::isolated_git_in(at, &["init", "-q"]);
    }

    /// A worktree of a repository in the home directory is accepted, and
    /// the home directory is not: the worktree is its own place.
    #[test]
    fn a_worktree_of_a_home_directory_repository_is_its_own_place() {
        let world = World::new("place-home-slot");
        let home = world.folder("");
        fs::write(home.join("README.md"), "mine").unwrap();
        uze_testkit::git::commit_everything_in(&home);
        for name in ["a1", "a2"] {
            let slot = home.join(".worktrees").join(name);
            let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
            uze_testkit::git::isolated_git_in(&home, &made);
            fs::create_dir_all(slot.join("docs")).unwrap();
            for within in [slot.clone(), slot.join("docs")] {
                let place = world.stands(&within);
                assert_eq!(place.root, slot, "{}", within.display());
                assert_eq!(place.checkout_for(|_| false).unwrap().root, slot);
            }
        }
    }

    /// A `marketplace.json` in the home directory makes no project of the
    /// repositories under it: each is its own place, its slots' too.
    #[test]
    fn a_marketplace_in_the_home_directory_is_the_place_of_nothing_under_it() {
        let world = World::new("place-home-market");
        fs::write(world.folder("").join("marketplace.json"), "{}").unwrap();
        let (api, web) = (world.folder("src/api"), world.folder("src/web"));
        for repository in [&api, &web] {
            fs::write(repository.join("README.md"), "one").unwrap();
            uze_testkit::git::commit_everything_in(repository);
            fs::create_dir_all(repository.join("docs")).unwrap();
            assert_eq!(world.stands(repository).root, *repository);
            assert_eq!(world.stands(&repository.join("docs")).root, *repository);
        }
        let slot = api.join(".worktrees/a1");
        let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
        uze_testkit::git::isolated_git_in(&api, &made);
        assert_eq!(world.stands(&slot).root, api, "a slot is its project's");
        let notes = world.folder("notes");
        assert_eq!(world.stands(&notes).root, notes);
    }

    /// An `agents.yaml` in the home directory declares it a project: what
    /// is under it is that place, and a repository there is still read.
    #[test]
    fn an_agents_yaml_in_the_home_directory_is_the_place_of_what_is_under_it() {
        let world = World::new("place-home-declared");
        let home = world.folder("");
        fs::write(home.join("agents.yaml"), "plugins: {}\n").unwrap();
        let api = world.folder("src/api");
        init(&api);
        let place = world.stands(&api);
        assert_eq!(place.root, home);
        assert_eq!(place.checkout_for(|_| false).unwrap().root, api);
    }

    /// Whatever place is found, its root is one a checkout is accepted at,
    /// the folder asked about, or a project an `agents.yaml` declares.
    #[test]
    fn a_place_is_never_a_root_the_checkout_rules_refuse_unless_declared() {
        let world = World::new("place-never-refused");
        let home = world.folder("");
        fs::write(home.join("README.md"), "mine").unwrap();
        uze_testkit::git::commit_everything_in(&home);
        let slot = home.join(".worktrees/a1");
        let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
        uze_testkit::git::isolated_git_in(&home, &made);
        fs::write(home.join("marketplace.json"), "{}").unwrap();
        let (api, notes) = (world.folder("src/api/docs"), world.folder("notes/deep"));
        init(&world.folder("src/api"));
        for directory in [slot, api, notes, world.checkout.join(".planning")] {
            let root = world.stands(&directory).root;
            assert!(
                root == directory || extension_checkout(&root, &world.around).is_ok(),
                "{} for {}",
                root.display(),
                directory.display()
            );
        }
    }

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
            uze_contract::Answer::withheld("needs enabling here")
        );
    }
}
