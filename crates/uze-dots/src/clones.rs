//! Where this machine has each project of each dots.
//!
//! A record of the machine: nothing else knows it, and nobody else is told.
//! It is also what says a checkout belongs to a dots, so no directory is
//! climbed and no name is compared to find out (ADR-063). The rules
//! engine reads the same file from a shell, by the paths as they are here.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use uze_core::{
    UzeError,
    digest::sha256,
    path::{canonical, is_within, same_path},
    persistence::{FileLock, write_atomic},
    store::UzeStore,
};
use uze_document::{Carried, DocumentError, FIRST_SHAPE, Shaped};

use crate::{Declaration, Dots, DotsError, MainClone, Name, Remote, Result};

mod rules;

use rules::PluginRules;

const WRITE_PATIENCE: Duration = Duration::from_secs(10);
const WRITE_RETRY: Duration = Duration::from_millis(20);

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Clones {
    schema_version: u32,
    dots: BTreeMap<Name, Held>,
    /// The rule folders of the plugins the person added for themselves,
    /// handed over outside every dots. Additive: dropped by an older
    /// build, it is written again by the next install or update.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    personal: PluginRules,
}

/// What the record holds of one dots.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Held {
    path: PathBuf,
    /// The digest of the `dots.yaml` this was last brought in step with.
    read: String,
    projects: BTreeMap<Name, PathBuf>,
    /// Additive: clones of projects the file stopped declaring. They belong
    /// to nothing, and are kept because a file read half-written, or at an
    /// older commit, declares less than the team does.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    undeclared: BTreeMap<Name, PathBuf>,
    /// Additive: the files a harness would load as its own configuration from
    /// the dots' directory, each with the digest the person agreed to.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    agreed: BTreeMap<String, String>,
    /// The rule folders of the plugins it declares, of those installed here
    /// that ship any. Additive, like [`Clones::personal`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    rules: PluginRules,
}

impl Held {
    /// The project `clone` is recorded as.
    fn project_at(&self, clone: &Path) -> Option<&Name> {
        self.projects
            .iter()
            .find(|(_, path)| same_path(path, clone))
            .map(|(project, _)| project)
    }
}

impl Shaped for Clones {
    const SHAPE: u32 = FIRST_SHAPE;
    const KIND: &'static str = "clones";
}

/// The record's ladder, for the release floor to bound.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<Clones>(file!())
}

impl Default for Clones {
    fn default() -> Self {
        Self {
            schema_version: Self::SHAPE,
            dots: BTreeMap::new(),
            personal: PluginRules::new(),
        }
    }
}

/// Whether the rules engine, which reads the record as lines, takes `path`.
fn is_recordable(path: &Path) -> bool {
    path.is_absolute()
        && path
            .to_str()
            .is_some_and(|text| !text.chars().any(char::is_control))
}

/// The dots a directory is in, and the project, or none in the
/// dots' own directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Belonging {
    pub dots: Dots,
    pub project: Option<Name>,
}

impl std::fmt::Display for Belonging {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.project {
            Some(project) => write!(f, "`{project}` of `{}`", self.dots.name()),
            None => write!(f, "`{}` itself", self.dots.name()),
        }
    }
}

/// Where this machine has one project of a dots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Place {
    Cloned(PathBuf),
    /// It was cloned here and is not any more: it moved, or the disk is away.
    Gone(PathBuf),
    /// What is there is a clone of another repository, which its remotes name.
    OtherRepository {
        clone: PathBuf,
        remotes: Vec<String>,
    },
    NotCloned,
}

/// Whether the clone at `path` is of the repository `declared` names, or
/// `None` where there is no clone to ask.
fn is_clone_of(path: &Path, declared: &Remote) -> Option<bool> {
    MainClone::at(path)?.is_of(declared).ok()
}

impl Clones {
    /// One path that is not recordable costs every checkout its rules, so a
    /// record with one is neither written nor read.
    fn is_recordable(&self) -> bool {
        self.dots
            .values()
            .flat_map(|held| {
                std::iter::once(&held.path)
                    .chain(held.projects.values())
                    .chain(held.rules.values())
            })
            .chain(self.personal.values())
            .all(|path| is_recordable(path))
    }

    /// Every project of `dots` this machine has a clone of. It may have
    /// moved since.
    pub fn of(&self, dots: &Name) -> impl Iterator<Item = (&Name, &Path)> {
        self.dots
            .get(dots)
            .into_iter()
            .flat_map(|held| &held.projects)
            .map(|(project, clone)| (project, clone.as_path()))
    }

    /// A clone of the repository `remote` names that belongs to nothing: its
    /// project is not declared any more, or its dots is gone.
    pub fn unclaimed(&self, remote: &Remote) -> Option<MainClone> {
        self.dots
            .values()
            .flat_map(|held| {
                let orphaned = (!held.path.is_dir()).then_some(&held.projects);
                orphaned.into_iter().chain([&held.undeclared]).flatten()
            })
            .filter_map(|(_, path)| MainClone::at(path))
            .find(|clone| self.holder(clone).is_none() && clone.is_of(remote).unwrap_or(false))
    }

    /// Whether the person agreed to each file of `found` as it is now, as
    /// [`Dots::carried`] answers them.
    pub fn agreed(&self, dots: &Name, found: &BTreeMap<String, String>) -> bool {
        let agreed = self.dots.get(dots).map(|held| &held.agreed);
        found
            .iter()
            .all(|(file, digest)| agreed.and_then(|agreed| agreed.get(file)) == Some(digest))
    }

    /// Where each project `declared` names is, for the dots `name`. Ask it
    /// of a record in step with that declaration.
    pub fn places(&self, name: &Name, declared: &Declaration) -> BTreeMap<Name, Place> {
        let held = self.dots.get(name);
        let place = |project: &Name, remote: &Remote| {
            let recorded = held.and_then(|held| {
                held.projects
                    .get(project)
                    .or_else(|| held.undeclared.get(project))
            });
            let Some(path) = recorded else {
                return Place::NotCloned;
            };
            match is_clone_of(path, remote) {
                Some(true) => Place::Cloned(path.clone()),
                Some(false) => Place::OtherRepository {
                    clone: path.clone(),
                    remotes: MainClone::at(path)
                        .and_then(|clone| clone.addresses().ok())
                        .unwrap_or_default(),
                },
                None => Place::Gone(path.clone()),
            }
        };
        declared
            .projects
            .iter()
            .map(|(project, remote)| (project.clone(), place(project, remote)))
            .collect()
    }

    /// The dots `directory` belongs to: its own directory, a clone it
    /// records, or any worktree of that clone.
    pub fn belonging(&self, directory: &Path) -> Option<Belonging> {
        self.holder(&MainClone::of(directory)?)
    }

    /// The dots `clone` belongs to. One whose directory is gone holds
    /// nothing, and a record that names two settles nothing.
    pub fn holder(&self, clone: &MainClone) -> Option<Belonging> {
        let mut holders = self.holders(clone);
        let holder = holders.next()?;
        holders.next().is_none().then_some(holder)
    }

    fn holders<'a>(&'a self, clone: &'a MainClone) -> impl Iterator<Item = Belonging> + 'a {
        self.dots
            .iter()
            .filter(|(_, held)| held.path.is_dir())
            .flat_map(|(name, held)| {
                let own = same_path(&held.path, clone.path()).then_some(None);
                let projects = held
                    .projects
                    .iter()
                    .filter(|(_, path)| same_path(path, clone.path()))
                    .map(|(project, _)| Some(project.clone()));
                own.into_iter().chain(projects).map(|project| Belonging {
                    dots: Dots::at(name.clone(), held.path.clone()),
                    project,
                })
            })
    }

    /// Whether `clone` may be `project` of `dots`, declared as `remote`.
    fn admits(
        &self,
        shelf: &Path,
        dots: &Name,
        project: &Name,
        remote: &Remote,
        clone: &MainClone,
    ) -> Result<()> {
        let path = clone.path();
        if !is_recordable(path) {
            return Err(DotsError::UnrecordablePath);
        }
        // A dots may be a link to a directory kept elsewhere.
        let recorded = self.dots.values().map(|held| held.path.clone());
        if let Some(dots) = canonical(shelf)
            .into_iter()
            .chain(recorded)
            .find(|directory| is_within(path, directory))
        {
            return Err(DotsError::CloneInsideDots {
                clone: path.to_path_buf(),
                dots,
            });
        }
        let holder = self
            .dots
            .iter()
            .filter(|(_, held)| held.path.is_dir())
            .filter_map(|(name, held)| Some((name, held.project_at(path)?)))
            .find(|holder| *holder != (dots, project));
        if let Some((name, held_as)) = holder {
            return Err(DotsError::CloneHeld {
                clone: path.to_path_buf(),
                dots: name.clone(),
                project: held_as.clone(),
            });
        }
        if !clone.is_of(remote)? {
            return Err(DotsError::OtherRemote {
                clone: path.to_path_buf(),
                project: project.clone(),
                declared: remote.as_str().to_owned(),
                found: clone.addresses()?,
            });
        }
        Ok(())
    }

    /// Records what [`admits`](Self::admits) let through, taking the clone
    /// from wherever else it is written: a dots that is gone, or a
    /// project nobody declares.
    fn take(&mut self, dots: &Name, project: &Name, clone: &MainClone) {
        for held in self.dots.values_mut() {
            held.projects
                .retain(|_, path| !same_path(path, clone.path()));
            held.undeclared
                .retain(|_, path| !same_path(path, clone.path()));
        }
        if let Some(held) = self.dots.get_mut(dots) {
            held.undeclared.remove(project);
            held.projects
                .insert(project.clone(), clone.path().to_path_buf());
        }
    }

    /// Sorts the clones the dots has into the projects its file declares
    /// and the ones it does not, which wait to be declared again. A clone of
    /// another repository than the one declared waits too, whatever its
    /// project is called. One that is not there to be asked stays as it was.
    fn bring_in_step(&mut self, shelf: &Path, dots: &Dots, text: &str) -> Result<()> {
        let declared = dots.declared_in(text)?.projects;
        let path = canonical(dots.root()).map_err(UzeError::read(dots.root()))?;
        let renamed = self.take_renamed(shelf, dots.name(), &path)?;
        let own = self.dots.remove(dots.name());
        let mut next = Held {
            path,
            read: sha256(text.as_bytes()),
            projects: BTreeMap::new(),
            undeclared: BTreeMap::new(),
            agreed: BTreeMap::new(),
            rules: PluginRules::new(),
        };
        for held in renamed.into_iter().chain(own) {
            next.agreed = held.agreed;
            next.rules = held.rules;
            let waiting = held.undeclared.into_iter().map(|entry| (entry, false));
            let working = held.projects.into_iter().map(|entry| (entry, true));
            for ((project, clone), had) in waiting.chain(working) {
                let belongs = declared
                    .get(&project)
                    .is_some_and(|remote| is_clone_of(&clone, remote).unwrap_or(had));
                let to = if belongs {
                    &mut next.projects
                } else {
                    &mut next.undeclared
                };
                to.insert(project, clone);
            }
        }
        self.dots.insert(dots.name().clone(), next);
        Ok(())
    }

    /// What is recorded of the directory at `path` under a name other than
    /// `name`. While that name still leads there the two would claim the same
    /// clones, and it is refused; once it does not, the directory was renamed.
    fn take_renamed(&mut self, shelf: &Path, name: &Name, path: &Path) -> Result<Option<Held>> {
        let Some(recorded) = self
            .dots
            .iter()
            .find(|(other, held)| *other != name && same_path(&held.path, path))
            .map(|(other, _)| other.clone())
        else {
            return Ok(None);
        };
        let leads_to = canonical(Dots::new(shelf, recorded.clone()).root());
        if leads_to.is_ok_and(|other| same_path(&other, path)) {
            return Err(DotsError::SameDirectory {
                dots: name.clone(),
                recorded,
                path: path.to_path_buf(),
            });
        }
        Ok(self.dots.remove(&recorded))
    }

    fn is_in_step(&self, dots: &Dots, text: &str) -> bool {
        self.dots.get(dots.name()).is_some_and(|held| {
            held.undeclared.is_empty()
                && held.read == sha256(text.as_bytes())
                && canonical(dots.root()).is_ok_and(|root| same_path(&root, &held.path))
        })
    }
}

/// The record on disk, at the paths `UzeHome` names.
#[derive(Clone, Debug)]
pub struct ClonesRecord {
    path: PathBuf,
    lock: PathBuf,
    shelf: PathBuf,
    store: UzeStore,
}

impl ClonesRecord {
    /// `shelf` is the directory the dots are kept in, and `store` says
    /// where a plugin's rules are.
    pub fn new(path: PathBuf, lock: PathBuf, shelf: PathBuf, store: UzeStore) -> Self {
        Self {
            path,
            lock,
            shelf,
            store,
        }
    }

    pub fn read(&self) -> Result<Clones> {
        Ok(self.carried()?.or_default())
    }

    /// Brings the record in step with the dots' `dots.yaml`, and answers
    /// whether it was behind. When it was not, that takes no lock, and costs
    /// one comparison unless a clone is waiting to be declared, so a launch
    /// may ask every time.
    pub fn bring_in_step(&self, dots: &Dots) -> Result<bool> {
        let text = dots.text()?;
        let recorded = self.read()?;
        if recorded.is_in_step(dots, &text) {
            return Ok(false);
        }
        let mut next = recorded.clone();
        next.bring_in_step(&self.shelf, dots, &text)?;
        if next == recorded {
            return Ok(false);
        }
        self.change(|clones| clones.bring_in_step(&self.shelf, dots, &dots.text()?))?;
        Ok(true)
    }

    /// Brings in step every dots `directory` has to do with: the one it is
    /// inside, and any that records its clone, for a project declared now or
    /// before. Nothing is asked of Git where there is no dots.
    pub fn bring_in_step_at(&self, directory: &Path) -> Result<()> {
        let inside = Dots::holding(&self.shelf, directory)?;
        let recorded = self.read()?;
        let clone = (!recorded.dots.is_empty())
            .then(|| MainClone::of(directory))
            .flatten();
        let recording = recorded
            .dots
            .iter()
            .filter(|(_, held)| {
                clone.as_ref().is_some_and(|clone| {
                    held.projects
                        .values()
                        .chain(held.undeclared.values())
                        .any(|path| same_path(path, clone.path()))
                })
            })
            .filter(|(_, held)| held.path.is_dir())
            .map(|(name, held)| Dots::at(name.clone(), held.path.clone()));
        let mut outcome = Ok(());
        for dots in inside.into_iter().chain(recording) {
            if let Err(error) = self.bring_in_step(&dots) {
                outcome = Err(error);
            }
        }
        outcome
    }

    /// Keeps that the person agreed to `found`, as [`Clones::agreed`] asks it.
    pub fn agree(&self, dots: &Dots, found: BTreeMap<String, String>) -> Result<()> {
        self.change(|clones| {
            if !clones.dots.contains_key(dots.name()) {
                clones.bring_in_step(&self.shelf, dots, &dots.text()?)?;
            }
            if let Some(held) = clones.dots.get_mut(dots.name()) {
                held.agreed.extend(found);
            }
            Ok(())
        })
    }

    /// Whether [`take`](Self::take) would accept `clone`, asked before the
    /// project is declared, so that a refusal leaves `dots.yaml` as it is.
    /// [`DotsError::CloneHeld`] is the one a second clone answers.
    pub fn admits(
        &self,
        dots: &Name,
        project: &Name,
        remote: &Remote,
        clone: &MainClone,
    ) -> Result<()> {
        self.read()?
            .admits(&self.shelf, dots, project, remote, clone)
    }

    /// Records `clone` as `project` of `dots`, in the place of any other
    /// it had. `dots.yaml` declares the project first, and the clone is of the
    /// repository declared there. One clone belongs to one dots: another's
    /// is refused, and nothing is written.
    pub fn take(&self, dots: &Dots, project: &Name, clone: &MainClone) -> Result<()> {
        self.change(|clones| {
            let text = dots.text()?;
            let declared = dots.declared_in(&text)?.projects;
            let Some(remote) = declared.get(project) else {
                return Err(DotsError::NotDeclared {
                    dots: dots.name().clone(),
                    project: project.clone(),
                });
            };
            clones.bring_in_step(&self.shelf, dots, &text)?;
            clones.admits(&self.shelf, dots.name(), project, remote, clone)?;
            clones.take(dots.name(), project, clone);
            Ok(())
        })
    }

    /// Changes the record under its lock, and writes it when that changed it
    /// and did not fail. `dots.yaml` is read inside `change`: read before the
    /// lock, it could be older than what another process just recorded from
    /// it, and that would be taken out.
    fn change(&self, change: impl FnOnce(&mut Clones) -> Result<()>) -> Result<()> {
        let _held = FileLock::acquire(&self.lock, WRITE_PATIENCE, WRITE_RETRY)?;
        let carried = self.carried()?;
        let climbed = carried.climbed();
        let before = carried.or_default();
        let mut clones = before.clone();
        change(&mut clones)?;
        clones.take_rules(&self.store.installed_rules()?);
        if climbed || clones != before {
            if !clones.is_recordable() {
                return Err(DotsError::UnrecordablePath);
            }
            let mut bytes =
                serde_json::to_vec_pretty(&clones).map_err(|_| DotsError::UnrecordablePath)?;
            bytes.push(b'\n');
            write_atomic(&self.path, &bytes)?;
        }
        Ok(())
    }

    fn carried(&self) -> Result<Carried<Clones>> {
        let carried = uze_document::read::<Clones>(&self.path).map_err(|error| match error {
            DocumentError::Unreadable { .. } => DotsError::UnreadableRecord {
                reason: error.to_string(),
            },
            other => UzeError::from(other).into(),
        })?;
        match carried {
            Carried::Current(clones) | Carried::Climbed { record: clones, .. }
                if !clones.is_recordable() =>
            {
                Err(DotsError::UnreadableRecord {
                    reason: format!(
                        "{} holds a relative path, or one with a control character in it",
                        self.path.display()
                    ),
                })
            }
            carried => Ok(carried),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_core::home::UzeHome;
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in},
        temp::TempDir,
    };

    pub(super) const BOTH: &str = "\
projects:
  back:
    git: git@git.example.com:team/back.git
  front:
    git: git@git.example.com:team/front.git
";

    pub(super) struct World {
        pub(super) scratch: TempDir,
        pub(super) record: ClonesRecord,
    }

    impl World {
        pub(super) fn new(label: &str) -> Self {
            let scratch = TempDir::new(label);
            let state = scratch.join("state");
            Self {
                record: ClonesRecord::new(
                    state.join("clones.json"),
                    state.join("clones.lock"),
                    scratch.join("dots"),
                    UzeStore::new(UzeHome::at(scratch.join("uze"))),
                ),
                scratch,
            }
        }

        pub(super) fn repository(&self, relative: &str) -> PathBuf {
            let root = self.scratch.join(relative);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("README.md"), "x\n").unwrap();
            commit_everything_in(&root);
            let root = canonical(&root).unwrap();
            let url = format!(
                "git@git.example.com:team/{}.git",
                root.file_name().unwrap().to_str().unwrap()
            );
            isolated_git_in(&root, &["remote", "add", "origin", &url]);
            root
        }

        pub(super) fn dots(&self, name: &str, text: &str) -> Dots {
            let dots = Dots::new(&self.scratch.join("dots"), name.parse().unwrap());
            self.repository(&format!("dots/{name}"));
            std::fs::write(dots.file(), text).unwrap();
            dots
        }

        pub(super) fn take(&self, dots: &Dots, project: &str, directory: &Path) -> Result<()> {
            let clone = MainClone::of(directory).expect("a clone");
            self.record.take(dots, &name(project), &clone)
        }

        pub(super) fn bytes(&self) -> String {
            std::fs::read_to_string(self.scratch.join("state/clones.json")).unwrap()
        }

        pub(super) fn belonging(&self, directory: &Path) -> Option<(String, Option<String>)> {
            let found = self.record.read().unwrap().belonging(directory)?;
            Some((
                found.dots.name().to_string(),
                found.project.map(|project| project.to_string()),
            ))
        }
    }

    fn name(name: &str) -> Name {
        name.parse().unwrap()
    }

    pub(super) fn project_of(dots: &str, project: &str) -> Option<(String, Option<String>)> {
        Some((dots.to_owned(), Some(project.to_owned())))
    }

    /// The shape the rules engine reads from a shell (ADR-063).
    #[test]
    fn the_record_is_what_the_rules_engine_reads() {
        let world = World::new("clones-shape");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let written: serde_json::Value = serde_json::from_str(&world.bytes()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "schema_version": 1,
                "dots": {
                    "acme": {
                        "path": canonical(acme.root()).unwrap(),
                        "read": uze_core::digest::sha256(BOTH.as_bytes()),
                        "projects": { "back": back },
                    }
                }
            })
        );
    }

    #[test]
    fn a_dots_holds_its_directory_its_clones_and_their_worktrees() {
        let world = World::new("clones-belonging");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        let front = world.repository("work/front");
        world.take(&acme, "back", &back).unwrap();
        world.take(&acme, "front", &front).unwrap();

        let worktree = world.scratch.join("far/slot");
        isolated_git_in(
            &back,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                worktree.to_str().unwrap(),
            ],
        );
        let nested = back.join("src/api");
        std::fs::create_dir_all(&nested).unwrap();
        for directory in [&back, &worktree, &nested] {
            assert_eq!(world.belonging(directory), project_of("acme", "back"));
        }
        assert_eq!(world.belonging(&front), project_of("acme", "front"));
        assert_eq!(
            world.belonging(acme.root()),
            Some(("acme".to_owned(), None))
        );

        let neighbour = world.repository("src/other");
        let inside = world.repository("src/back/vendored");
        let plain = world.scratch.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        for directory in [&neighbour, &inside, &plain, &world.scratch.join("gone")] {
            assert_eq!(world.belonging(directory), None, "{}", directory.display());
        }
    }

    #[test]
    fn a_worktree_named_is_recorded_as_its_clone() {
        let world = World::new("clones-worktree");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        let worktree = world.scratch.join("slot");
        isolated_git_in(
            &back,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                worktree.to_str().unwrap(),
            ],
        );
        world.take(&acme, "back", &worktree).unwrap();
        let clones = world.record.read().unwrap();
        assert_eq!(
            clones.of(&name("acme")).collect::<Vec<_>>(),
            [(&name("back"), back.as_path())]
        );
    }

    #[test]
    fn a_repository_with_no_git_directory_of_its_own_is_no_clone() {
        let world = World::new("clones-bare");
        let bare = world.scratch.join("bare.git");
        std::fs::create_dir_all(&bare).unwrap();
        isolated_git_in(&bare, &["init", "-q", "--bare", "."]);
        assert_eq!(MainClone::of(&bare), None);
        assert_eq!(MainClone::of(&world.scratch.join("nowhere")), None);
    }

    #[test]
    fn one_clone_belongs_to_one_dots() {
        let world = World::new("clones-held");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        world.take(&acme, "back", &back).unwrap();
        let before = world.bytes();

        for (dots, project) in [(&billing, "back"), (&acme, "front")] {
            let error = world.take(dots, project, &back).unwrap_err();
            assert!(matches!(&error, DotsError::CloneHeld { dots, project, .. }
                    if dots.as_str() == "acme" && project.as_str() == "back"));
            assert!(error.to_string().contains("`acme`"), "{error}");
        }
        assert_eq!(world.bytes(), before);

        // A second clone is another.
        let again = world.repository("billing/back");
        world.take(&billing, "back", &again).unwrap();
        assert_eq!(world.belonging(&again), project_of("billing", "back"));
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
    }

    #[test]
    fn a_clone_that_belongs_to_nothing_is_found_by_its_repository() {
        let world = World::new("clones-unclaimed");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let declared = acme.read().unwrap().projects;
        let unclaimed = |project: &str| {
            let clones = world.record.read().unwrap();
            clones
                .unclaimed(&declared[&name(project)])
                .map(|clone| clone.path().to_path_buf())
        };
        assert_eq!(unclaimed("back"), None);

        std::fs::write(acme.file(), "projects:\n").unwrap();
        world.record.bring_in_step_at(&back).unwrap();
        assert_eq!(unclaimed("back"), Some(back.clone()));
        assert_eq!(unclaimed("front"), None);

        // Declared again, by a file read in the clone it left.
        std::fs::write(acme.file(), BOTH).unwrap();
        world.record.bring_in_step_at(&back).unwrap();
        assert_eq!(unclaimed("back"), None);
        assert_eq!(world.belonging(&back), project_of("acme", "back"));

        std::fs::remove_dir_all(acme.root()).unwrap();
        assert_eq!(unclaimed("back"), Some(back));
    }

    #[test]
    fn a_yes_is_for_the_files_as_they_were() {
        let world = World::new("clones-agreed");
        let acme = world.dots("acme", BOTH);
        let found = |digest: &str| BTreeMap::from([("settings".to_owned(), digest.to_owned())]);
        let agreed = |found| world.record.read().unwrap().agreed(acme.name(), &found);
        assert!(agreed(BTreeMap::new()));
        assert!(!agreed(found("one")));
        world.record.agree(&acme, found("one")).unwrap();
        assert!(agreed(found("one")));
        assert!(!agreed(found("two")));

        std::fs::write(acme.file(), "projects:\n").unwrap();
        world.record.bring_in_step_at(acme.root()).unwrap();
        assert!(agreed(found("one")));
    }

    #[test]
    fn a_dots_that_is_gone_holds_nothing() {
        let world = World::new("clones-gone");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", BOTH);
        let back = world.repository("src/back");
        let front = world.repository("src/front");
        world.take(&acme, "back", &back).unwrap();
        world.take(&acme, "front", &front).unwrap();
        std::fs::remove_dir_all(acme.root()).unwrap();
        assert_eq!(world.belonging(&back), None);

        world.take(&billing, "back", &back).unwrap();
        assert_eq!(world.belonging(&back), project_of("billing", "back"));
        // What it held and nobody took is still known, should it come back.
        let clones = world.record.read().unwrap();
        assert_eq!(clones.of(&name("acme")).count(), 1);
    }

    #[test]
    fn a_project_moved_to_another_clone_leaves_the_one_it_had() {
        let world = World::new("clones-moved");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", BOTH);
        let old = world.repository("src/back");
        let new = world.repository("code/back");
        world.take(&acme, "back", &old).unwrap();
        world.take(&acme, "back", &new).unwrap();
        assert_eq!(world.belonging(&old), None);
        world.take(&billing, "back", &old).unwrap();
    }

    #[test]
    fn what_cannot_be_a_project_is_refused() {
        let world = World::new("clones-refused");
        let acme = world.dots("acme", BOTH);
        let other = world.repository("src/other");
        assert!(matches!(
            world.take(&acme, "other", &other),
            Err(DotsError::NotDeclared { .. })
        ));
        let inside = world.repository("dots/acme/back");
        world.dots("billing", BOTH);
        let in_unrecorded = world.repository("dots/billing/back");
        for directory in [&inside, acme.root(), &in_unrecorded] {
            assert!(matches!(
                world.take(&acme, "back", directory),
                Err(DotsError::CloneInsideDots { .. })
            ));
        }
        assert!(!world.scratch.join("state/clones.json").exists());
    }

    /// The rules engine refuses the whole record over one such path.
    // Windows allows no control character in a name.
    #[cfg(unix)]
    #[test]
    fn a_path_the_rules_engine_refuses_is_never_recorded() {
        let world = World::new("clones-control");
        let acme = world.dots("acme", BOTH);
        world
            .take(&acme, "back", &world.repository("src/back"))
            .unwrap();
        let before = world.bytes();
        let directory = world.repository("odd\u{1b}/front");
        let clone = MainClone::of(&directory).unwrap();
        let remote = clone.remote().unwrap();
        let judged = world
            .record
            .admits(acme.name(), &name("front"), &remote, &clone);
        for refused in [judged, world.take(&acme, "front", &directory)] {
            assert!(
                matches!(refused, Err(DotsError::UnrecordablePath)),
                "{refused:?}"
            );
        }

        // A dots is recorded where its link leads.
        let kept = world.repository("odd\u{1b}/kept");
        std::fs::write(kept.join("dots.yaml"), BOTH).unwrap();
        std::os::unix::fs::symlink(&kept, world.scratch.join("dots/kept")).unwrap();
        let linked = Dots::new(&world.scratch.join("dots"), name("kept"));
        assert!(matches!(
            world.record.bring_in_step(&linked),
            Err(DotsError::UnrecordablePath)
        ));
        assert_eq!(world.bytes(), before);
    }

    #[test]
    fn a_project_taken_out_of_the_file_leaves_the_record_and_its_clone() {
        let world = World::new("clones-step");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        let front = world.repository("src/front");
        world.take(&acme, "back", &back).unwrap();
        world.take(&acme, "front", &front).unwrap();

        std::fs::write(acme.file(), BOTH.split("  front:").next().unwrap()).unwrap();
        assert!(world.record.bring_in_step(&acme).unwrap());
        assert_eq!(world.belonging(&front), None);
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
        assert!(front.join("README.md").exists());
    }

    /// Git and editors rewrite a file in place, and a launch may read it then.
    #[test]
    fn a_file_read_while_it_is_written_loses_no_clone() {
        let world = World::new("clones-half-written");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        let front = world.repository("src/front");
        world.take(&acme, "back", &back).unwrap();
        world.take(&acme, "front", &front).unwrap();
        let before = world.bytes();

        for half in ["", "projects:\n", BOTH.split("  front:").next().unwrap()] {
            std::fs::write(acme.file(), half).unwrap();
            assert!(world.record.bring_in_step(&acme).unwrap());
            assert_eq!(world.belonging(&front), None);
        }
        std::fs::write(acme.file(), BOTH).unwrap();
        assert!(world.record.bring_in_step(&acme).unwrap());
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
        assert_eq!(world.belonging(&front), project_of("acme", "front"));
        assert_eq!(world.bytes(), before);
    }

    #[test]
    fn a_clone_no_longer_declared_is_anyones_to_take() {
        let world = World::new("clones-undeclared");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        std::fs::write(acme.file(), "").unwrap();
        world.record.bring_in_step(&acme).unwrap();
        assert_eq!(world.record.read().unwrap().of(acme.name()).count(), 0);

        assert!(world.bytes().contains("\"undeclared\":"));

        world.take(&billing, "back", &back).unwrap();
        assert!(!world.bytes().contains("\"undeclared\":"));
        std::fs::write(acme.file(), BOTH).unwrap();
        world.record.bring_in_step(&acme).unwrap();
        assert_eq!(world.belonging(&back), project_of("billing", "back"));
        assert_eq!(world.record.read().unwrap().of(acme.name()).count(), 0);
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn two_names_for_one_directory_are_not_both_recorded() {
        let world = World::new("clones-alias");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let alias = Dots::new(&world.scratch.join("dots"), name("alias"));
        std::os::unix::fs::symlink(acme.root(), alias.root()).unwrap();
        for refused in [
            world.record.bring_in_step(&alias).map(drop),
            world.take(&alias, "front", &world.repository("src/front")),
        ] {
            let error = refused.unwrap_err().to_string();
            assert!(error.contains("`acme`"), "{error}");
        }
        assert_eq!(
            world.belonging(acme.root()),
            Some(("acme".to_owned(), None))
        );
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_directory_recorded_by_a_name_it_lost_keeps_its_clones() {
        let world = World::new("clones-alias-gone");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        let alias = Dots::new(&world.scratch.join("dots"), name("alias"));
        std::os::unix::fs::symlink(acme.root(), alias.root()).unwrap();
        world.take(&alias, "back", &back).unwrap();
        std::fs::remove_file(alias.root()).unwrap();
        world.record.bring_in_step(&acme).unwrap();
        assert_eq!(
            world.belonging(acme.root()),
            Some(("acme".to_owned(), None))
        );
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
    }

    const MOVED: &str = "\
projects:
  back:
    git: git@elsewhere.example.com:team/back.git
";

    fn point_at(clone: &Path, url: &str) {
        isolated_git_in(clone, &["remote", "set-url", "origin", url]);
    }

    #[test]
    fn a_clone_of_another_repository_is_refused_naming_both() {
        let world = World::new("clones-remote");
        let acme = world.dots("acme", BOTH);
        let other = world.repository("src/other");
        let error = world.take(&acme, "back", &other).unwrap_err().to_string();
        assert!(error.contains("team/other.git"), "{error}");
        assert!(error.contains("team/back.git"), "{error}");
        isolated_git_in(&other, &["remote", "remove", "origin"]);
        let error = world.take(&acme, "back", &other).unwrap_err().to_string();
        assert!(error.contains("has no remote"), "{error}");
        assert!(!world.scratch.join("state/clones.json").exists());
    }

    /// The same whether or not a launch saw the file without it in between.
    #[test]
    fn a_name_declared_for_another_repository_is_not_given_the_old_clone() {
        for seen_without_it in [false, true] {
            let world = World::new("clones-redeclared");
            let acme = world.dots("acme", BOTH);
            let back = world.repository("src/back");
            world.take(&acme, "back", &back).unwrap();
            if seen_without_it {
                std::fs::write(acme.file(), "").unwrap();
                world.record.bring_in_step(&acme).unwrap();
            }
            std::fs::write(acme.file(), MOVED).unwrap();
            world.record.bring_in_step(&acme).unwrap();
            assert_eq!(world.belonging(&back), None);
            let places = world
                .record
                .read()
                .unwrap()
                .places(acme.name(), &acme.read().unwrap());
            assert_eq!(
                places[&name("back")],
                Place::OtherRepository {
                    clone: back.clone(),
                    remotes: vec!["git@git.example.com:team/back.git".to_owned()],
                }
            );

            // The team moved to another host, and the clone follows.
            point_at(&back, "git@elsewhere.example.com:team/back.git");
            assert!(world.record.bring_in_step(&acme).unwrap());
            assert_eq!(world.belonging(&back), project_of("acme", "back"));
        }
    }

    #[test]
    fn a_clone_replaced_by_hand_does_not_come_back() {
        let world = World::new("clones-replaced");
        let acme = world.dots("acme", BOTH);
        let old = world.repository("src/back");
        let new = world.repository("code/back");
        world.take(&acme, "back", &old).unwrap();
        std::fs::write(acme.file(), MOVED).unwrap();
        world.record.bring_in_step(&acme).unwrap();
        point_at(&new, "git@elsewhere.example.com:team/back.git");
        world.take(&acme, "back", &new).unwrap();
        assert!(!world.bytes().contains(old.to_str().unwrap()));
    }

    #[test]
    fn a_clone_that_is_away_keeps_its_place() {
        let world = World::new("clones-away");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let away = world.scratch.join("away");
        std::fs::rename(&back, &away).unwrap();
        std::fs::write(acme.file(), format!("# edited\n{BOTH}")).unwrap();
        world.record.bring_in_step(&acme).unwrap();
        let places = || {
            let clones = world.record.read().unwrap();
            clones.places(acme.name(), &acme.read().unwrap())
        };
        assert_eq!(places()[&name("back")], Place::Gone(back.clone()));
        assert_eq!(places()[&name("front")], Place::NotCloned);

        // A disk mounted again: it belongs at once, with nothing run.
        std::fs::rename(&away, &back).unwrap();
        assert_eq!(world.belonging(&back), project_of("acme", "back"));
        std::fs::rename(&back, &away).unwrap();

        world.take(&acme, "back", &away).unwrap();
        assert_eq!(
            places()[&name("back")],
            Place::Cloned(canonical(&away).unwrap())
        );
    }

    #[test]
    fn a_clone_is_judged_before_its_project_is_declared() {
        let world = World::new("clones-admits");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", "");
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let before = world.bytes();
        let back = MainClone::of(&back).unwrap();
        let admits = |clone: &MainClone| {
            let remote = clone.remote().unwrap();
            world
                .record
                .admits(billing.name(), &name("back"), &remote, clone)
        };
        assert!(matches!(
            admits(&back),
            Err(DotsError::CloneHeld { dots, .. }) if dots.as_str() == "acme"
        ));
        let second = MainClone::of(&world.repository("billing/back")).unwrap();
        admits(&second).unwrap();
        assert_eq!(world.bytes(), before);
    }

    #[test]
    fn a_dots_with_no_clone_yet_is_recorded_when_it_is_first_met() {
        let world = World::new("clones-first");
        let acme = world.dots("acme", BOTH);
        assert_eq!(world.belonging(acme.root()), None);
        assert!(world.record.bring_in_step(&acme).unwrap());
        assert_eq!(
            world.belonging(acme.root()),
            Some(("acme".to_owned(), None))
        );
    }

    /// With the lock held elsewhere, only a record already in step answers.
    #[test]
    fn a_record_in_step_is_neither_locked_nor_written() {
        let world = World::new("clones-unchanged");
        let acme = world.dots("acme", BOTH);
        world.record.bring_in_step(&acme).unwrap();
        let lock = world.scratch.join("state/clones.lock");
        let _elsewhere = FileLock::acquire(&lock, WRITE_PATIENCE, WRITE_RETRY).unwrap();
        assert!(!world.record.bring_in_step(&acme).unwrap());
    }

    #[test]
    fn a_file_that_does_not_read_leaves_the_record_as_it_was() {
        let world = World::new("clones-malformed");
        let acme = world.dots("acme", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let before = world.bytes();
        std::fs::write(acme.file(), "project:\n").unwrap();
        let error = world.record.bring_in_step(&acme).unwrap_err().to_string();
        assert!(error.contains("dots.yaml:1"), "{error}");
        assert_eq!(world.bytes(), before);
    }

    #[test]
    fn a_record_uze_cannot_read_is_never_replaced() {
        let world = World::new("clones-unreadable");
        let acme = world.dots("acme", BOTH);
        let path = world.scratch.join("state/clones.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (kept, says) in [
            ("{\"schema_version\": 1, \"solu", "where your projects are"),
            (
                "{\"schema_version\":1,\"dots\":{\"..\":{\"path\":\"/x\",\"read\":\"\",\"projects\":{}}}}",
                "where your projects are",
            ),
            ("{\"schema_version\": 99}", "99"),
        ] {
            std::fs::write(&path, kept).unwrap();
            let error = world.record.bring_in_step(&acme).unwrap_err().to_string();
            assert!(error.contains(says), "{error}");
            assert_eq!(world.bytes(), kept);
        }
    }

    #[test]
    fn a_clone_two_dots_claim_belongs_to_neither() {
        let world = World::new("clones-twice");
        let acme = world.dots("acme", BOTH);
        let billing = world.dots("billing", BOTH);
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        world
            .record
            .change(|clones| {
                let held = clones.dots[acme.name()].projects.clone();
                clones.bring_in_step(&world.scratch.join("dots"), &billing, BOTH)?;
                clones
                    .dots
                    .get_mut(billing.name())
                    .unwrap()
                    .projects
                    .extend(held);
                Ok(())
            })
            .unwrap();
        assert_eq!(world.belonging(&back), None);
    }

    #[test]
    fn changes_made_together_are_all_kept() {
        let world = World::new("clones-together");
        let names: Vec<_> = (0..8).map(|at| format!("s{at}")).collect();
        let dots: Vec<_> = names.iter().map(|name| world.dots(name, BOTH)).collect();
        std::thread::scope(|scope| {
            for dots in &dots {
                scope.spawn(|| world.record.bring_in_step(dots).unwrap());
            }
        });
        let clones = world.record.read().unwrap();
        assert!(dots.iter().all(|dots| {
            clones
                .belonging(dots.root())
                .is_some_and(|found| found.dots.name() == dots.name())
        }));
    }
}
