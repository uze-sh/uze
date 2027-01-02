//! Where a declared extension stands for a directory: the place it is
//! judged in, which is where the operator enables it and what its
//! per-project store is kept by, and the checkout it may use there or why
//! there is none (`extension-anywhere` D1, D11, D18).
//!
//! The one owner of that question. What runs an extension, what reports
//! it, what the workspace answers on its own and what it draws all ask
//! [`ExtensionPlace`], so none of them can say other than the rest.

use std::path::{Path, PathBuf};

use uze_core::anchor::{AnchorKind, anchor_root_or_self, resolve_anchor};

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

/// The projects an extension must stay enabled in for what it was started
/// for to stand: the place it was judged in, and the other project whose
/// checkout it was handed, when it is another's.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct JudgedIn {
    pub place: PathBuf,
    pub lender: Option<PathBuf>,
}

impl JudgedIn {
    /// Whether `enabled_in` says yes of each of them.
    pub(super) fn holds(&self, enabled_in: impl Fn(&Path) -> bool) -> bool {
        enabled_in(&self.place) && self.lender.as_deref().is_none_or(enabled_in)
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
fn place_of(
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
/// enabling and one store. Nor is a repository of the project around it
/// for standing inside its directory. So an undeclared project is taken
/// only where it is accepted and of the same repository, then the
/// repository a slot was made from, then the checkout.
fn root_of(
    directory: &Path,
    own: Option<&ExtensionCheckout>,
    checkout: &dyn Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
) -> PathBuf {
    let slot = Slot::of(directory);
    let project = Project::of(directory, slot.as_ref());
    if project.declared {
        return project.root;
    }
    let Some(own) = own else {
        return directory.to_path_buf();
    };
    let of_the_same_repository = |at: &Path| {
        checkout(at)
            .ok()
            .filter(|at| at.common_dir == own.common_dir)
    };
    if of_the_same_repository(&project.held_by).is_some() {
        return project.root;
    }
    slot.and_then(|slot| of_the_same_repository(&slot.primary))
        .map_or_else(|| own.root.clone(), |made_from| made_from.root)
}

/// A checkout UZE placed an agent in, and the one it was made from.
struct Slot {
    root: PathBuf,
    primary: PathBuf,
}

impl Slot {
    /// The slot `directory` is in. Its path says so and its repository
    /// confirms it: another repository at such a path is no slot.
    fn of(directory: &Path) -> Option<Self> {
        let root = crate::isolated_checkout_root(directory)?;
        let primary = crate::slot_key(directory);
        let repository = |at: &Path| {
            let common = uze_git::repository::common_dir(at).ok()?;
            uze_platform::path::canonical(&common).ok()
        };
        (repository(&root)? == repository(&primary)?).then_some(Self { root, primary })
    }
}

/// The project a directory's files say it belongs to, before asking
/// whether an extension may take it for a place.
struct Project {
    root: PathBuf,
    /// An `agents.yaml` declares it.
    declared: bool,
    /// Where its files are in the operator's own tree: the root itself, or
    /// for one nested in a slot the checkout the slot was made from, which
    /// may not have it yet.
    held_by: PathBuf,
}

impl Project {
    /// A project is the same one in every checkout of its repository, so
    /// one found in a slot is named by where it is in the slot's primary.
    fn of(directory: &Path, slot: Option<&Slot>) -> Self {
        let declares = |kind| matches!(kind, AnchorKind::Consumer | AnchorKind::Hybrid);
        if let Some(slot) = slot
            && let Ok(anchor) = resolve_anchor(directory)
            && anchor.kind != AnchorKind::NoWorkspace
            && let Ok(within) = anchor.root.strip_prefix(&slot.root)
            && !within.as_os_str().is_empty()
        {
            return Self {
                root: slot.primary.join(within),
                declared: declares(anchor.kind),
                held_by: slot.primary.clone(),
            };
        }
        let from = slot.map_or(directory, |slot| slot.primary.as_path());
        let root = anchor_root_or_self(from);
        Self {
            declared: resolve_anchor(from).is_ok_and(|anchor| declares(anchor.kind)),
            held_by: root.clone(),
            root,
        }
    }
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

    /// A repository cloned inside another one's directory is not a checkout
    /// of it: it is its own place, and no enabling in the other lends it,
    /// where nothing but a `marketplace.json` or a slot's path joins them.
    #[test]
    fn a_repository_inside_another_is_its_own_place() {
        let world = World::new("place-vendored");
        let project = &world.checkout;
        fs::write(project.join("marketplace.json"), "{}").unwrap();
        uze_testkit::git::commit_everything_in(project);
        for inside in ["vendor/lib", ".worktrees/other"] {
            let clone = project.join(inside);
            fs::create_dir_all(clone.join("src")).unwrap();
            init(&clone);
            for within in [clone.clone(), clone.join("src")] {
                let place = world.stands(&within);
                assert_eq!(place.root, clone, "{}", within.display());
                assert_eq!(place.lender(), None);
                assert_eq!(place.checkout_for(|_| false).unwrap().root, clone);
            }
        }
        // A worktree of the project is still the project's.
        let slot = project.join(".worktrees/a1");
        let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
        uze_testkit::git::isolated_git_in(project, &made);
        assert_eq!(world.stands(&slot).root, *project);
        // One declaring itself is its own place whatever its path says.
        let other = project.join(".worktrees/other");
        fs::write(project.join("agents.yaml"), "plugins: {}\n").unwrap();
        fs::write(other.join("agents.yaml"), "plugins: {}\n").unwrap();
        assert_eq!(world.stands(&other).root, other);
    }

    /// A project nested in a repository is one place, whichever checkout of
    /// the repository its files are read from, and the checkout around it
    /// is the repository's.
    #[test]
    fn a_nested_project_is_the_same_place_in_every_checkout() {
        let world = World::new("place-nested-slot");
        let nested = world.nested();
        uze_testkit::git::commit_everything_in(&world.checkout);
        let slot = world.checkout.join(".worktrees/a1");
        let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
        uze_testkit::git::isolated_git_in(&world.checkout, &made);
        let within = slot.join("packages/web");
        fs::create_dir_all(within.join("src")).unwrap();
        for (directory, checkout) in [
            (nested.clone(), &world.checkout),
            (within.clone(), &slot),
            (within.join("src"), &slot),
        ] {
            let place = world.stands(&directory);
            assert_eq!(place.root, nested, "{}", directory.display());
            assert_eq!(place.lender(), Some(world.checkout.as_path()));
            assert_eq!(place.checkout_for(|_| true).unwrap().root, *checkout);
            assert!(place.checkout_for(|_| false).is_err());
        }
        assert_eq!(world.stands(&slot).root, world.checkout);
        assert_eq!(world.stands(&slot.join("packages")).root, world.checkout);

        // One only the slot's branch has is the place it will be.
        let new = slot.join("packages/new");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("agents.yaml"), "plugins: {}\n").unwrap();
        assert_eq!(world.stands(&new).root, world.checkout.join("packages/new"));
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
