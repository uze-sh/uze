//! Where each project of a dots is on this machine, and putting one there.

use std::{
    cell::OnceCell,
    path::{Path, PathBuf},
};

use serde::Serialize;
use uze_core::{
    Result, UzeError,
    path::{is_within, resolved, same_path},
};
use uze_dots::{
    Clones, Declaration, DotsError, MainClone, Name, Operation, Place, Remote,
    Result as DotsResult, Solution,
};

use super::{Dots, ProjectAdded, refused};

/// What a person answers while a dots' projects are put on their machine.
pub trait ClonesAuthority {
    /// The folder `project` is cloned in, when the dots' clones share none.
    fn folder(&self, project: &str) -> Option<PathBuf>;
    /// Where the clone that was at `was` went.
    fn moved(&self, project: &str, was: &Path) -> Moved;
    /// A folder for a second clone, `clone` being the project of `holder`,
    /// another dots.
    fn second_clone(&self, project: &str, clone: &Path, holder: &str) -> Option<PathBuf>;
}

/// What became of a clone that is not where it was.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Moved {
    To(PathBuf),
    /// It is gone, and the project is cloned again.
    CloneAgain,
    /// Nobody said.
    Unsaid,
}

/// One project, and what this machine has of it now.
#[derive(Clone, Debug, Serialize)]
pub struct ProjectPlaced {
    pub project: String,
    pub remote: String,
    #[serde(flatten)]
    pub outcome: ProjectOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectOutcome {
    /// Its clone is where it was.
    Kept {
        clone: PathBuf,
    },
    Cloned {
        clone: PathBuf,
    },
    /// A clone that was here already, recorded now.
    Used {
        clone: PathBuf,
    },
    Missing {
        reason: String,
        next: Option<String>,
    },
}

impl ProjectOutcome {
    fn missing(error: DotsError) -> Self {
        match refused(error) {
            UzeError::Dots { reason, next } => Self::Missing { reason, next },
            other => Self::Missing {
                reason: other.to_string(),
                next: None,
            },
        }
    }
}

/// A clone fit to be a project, and whether it was made for it.
struct Found {
    clone: MainClone,
    made: bool,
}

/// Where a path that need not exist yet leads, once links are followed.
fn destination(path: &Path) -> Result<PathBuf> {
    resolved(path).map_err(UzeError::read(path))
}

/// Putting the projects of one dots on this machine.
struct Placing<'a> {
    dots: &'a Dots<'a>,
    solution: &'a Solution,
    clones: Clones,
    authority: &'a dyn ClonesAuthority,
    /// The folder they are cloned in: the one the command names, the one
    /// they share, or the one the person says, asked once.
    folder: OnceCell<Option<PathBuf>>,
}

impl Dots<'_> {
    /// Puts every project `declaration` names where this machine has it,
    /// cloning what it lacks. What goes wrong with one is its outcome.
    pub(super) fn place_projects(
        &self,
        solution: &Solution,
        declaration: &Declaration,
        folder: Option<PathBuf>,
        authority: &dyn ClonesAuthority,
    ) -> Result<Vec<ProjectPlaced>> {
        let placing = self.placing(solution, folder, authority)?;
        let places = placing.clones.places(solution.name(), declaration);
        Ok(declaration
            .projects
            .iter()
            .map(|(project, remote)| ProjectPlaced {
                project: project.to_string(),
                remote: remote.as_str().to_owned(),
                outcome: placing
                    .place(project, remote, &places[project])
                    .unwrap_or_else(ProjectOutcome::missing),
            })
            .collect())
    }

    fn placing<'a>(
        &'a self,
        solution: &'a Solution,
        folder: Option<PathBuf>,
        authority: &'a dyn ClonesAuthority,
    ) -> Result<Placing<'a>> {
        let clones = self.record().read().map_err(refused)?;
        let folder = folder.or_else(|| shared_folder(&clones, solution.name()));
        Ok(Placing {
            dots: self,
            solution,
            clones,
            authority,
            folder: folder.map_or_else(OnceCell::new, |folder| OnceCell::from(Some(folder))),
        })
    }

    /// Declares one more project in the dots `name`: the clone at a
    /// directory, or the repository at an address, which is cloned.
    #[tracing::instrument(name = "dots.project.add", skip_all, fields(name = %name), err)]
    pub fn add_project(
        &self,
        name: &str,
        what: &str,
        directory: &Path,
        authority: &dyn ClonesAuthority,
    ) -> Result<ProjectAdded> {
        let solution = self.named(name)?;
        let operation = solution
            .begin(&self.lock(solution.name()))
            .map_err(refused)?;
        self.record().bring_in_step(&solution).map_err(refused)?;
        let placing = self.placing(&solution, None, authority)?;
        let (project, declared) = placing
            .declare(&operation, what, directory)
            .map_err(refused)?;
        Ok(ProjectAdded {
            dots: solution.name().to_string(),
            path: solution.root().to_path_buf(),
            declared,
            project,
        })
    }

    /// Refuses a folder inside a dots, before anything is cloned into it.
    pub(super) fn outside_every_dots(&self, folder: &Path) -> Result<()> {
        self.refuse_inside_dots(folder).map_err(refused)
    }

    fn refuse_inside_dots(&self, folder: &Path) -> DotsResult<()> {
        let dots = self.0.home.dots_dir();
        let there = folder.ancestors().find(|ancestor| ancestor.is_dir());
        // Neither has to be there yet.
        let solutions = match there.map(|there| Solution::holding(&dots, there)) {
            Some(Ok(Some(solution))) => solution.root().to_path_buf(),
            Some(Err(error)) => return Err(error),
            _ if is_within(&destination(folder)?, &destination(&dots)?) => dots,
            _ => return Ok(()),
        };
        Err(DotsError::CloneInsideSolution {
            clone: folder.to_path_buf(),
            solutions,
        })
    }
}

impl Placing<'_> {
    /// Declares what the person named, once it is known to have a clone: a
    /// repository that cannot be cloned is declared by nobody. Answers whether
    /// it was not declared before.
    fn declare(
        &self,
        operation: &Operation<'_>,
        what: &str,
        directory: &Path,
    ) -> DotsResult<(ProjectPlaced, bool)> {
        let declaration = self.solution.read()?;
        let named = directory.join(what);
        let (clone, remote) = if named.is_dir() {
            let clone = MainClone::of(&named).ok_or(DotsError::NotAClone { directory: named })?;
            let remote = match declaration.project_of(&clone) {
                Some((_, declared)) => declared.clone(),
                None => clone.remote()?,
            };
            (Some(clone), remote)
        } else {
            let remote = Remote::parse(what).map_err(|refusal| {
                if what.contains(':') && !Path::new(what).is_absolute() {
                    refusal
                } else {
                    DotsError::NoDirectory { named }
                }
            })?;
            (None, remote)
        };
        let declared = declaration
            .projects
            .iter()
            .find(|(_, held)| held.same_repository(&remote));
        let mut newly = false;
        let places = self.clones.places(self.solution.name(), &declaration);
        let outcome;
        let project = match (declared, clone) {
            (Some((project, remote)), None) => {
                outcome = match &places[project] {
                    // An address asks for a clone, wherever the last one went.
                    Place::Gone(was) => self.record(project, self.again(project, remote, was)?)?,
                    place => self.place(project, remote, place)?,
                };
                project.clone()
            }
            (Some((project, _)), Some(clone)) if matches!(&places[project], Place::Cloned(held) if same_path(held, clone.path())) =>
            {
                outcome = ProjectOutcome::Kept {
                    clone: clone.path().to_path_buf(),
                };
                project.clone()
            }
            (declared, clone) => {
                let project = match declared {
                    Some((project, _)) => project.clone(),
                    None => remote.name()?,
                };
                operation.admits_project(&project, &remote)?;
                let found = match clone {
                    Some(clone) => self.admitted(&project, &remote, clone, false)?,
                    None => self.find_or_clone(&project, &remote)?,
                };
                newly = operation.declare_project(&project, &remote)?;
                outcome = self.record(&project, found)?;
                project
            }
        };
        let placed = ProjectPlaced {
            project: project.to_string(),
            remote: remote.as_str().to_owned(),
            outcome,
        };
        Ok((placed, newly))
    }

    /// A clone of `project` in place of the one that was at `was`: where the
    /// others are, or else where it was.
    fn again(&self, project: &Name, remote: &Remote, was: &Path) -> DotsResult<Found> {
        self.folder
            .get_or_init(|| was.parent().map(Path::to_path_buf));
        self.find_or_clone(project, remote)
    }

    fn place(&self, project: &Name, remote: &Remote, place: &Place) -> DotsResult<ProjectOutcome> {
        let found = match place {
            Place::Cloned(clone) => {
                return Ok(ProjectOutcome::Kept {
                    clone: clone.clone(),
                });
            }
            Place::OtherRepository { clone, remotes } => {
                return Err(DotsError::OtherRemote {
                    clone: clone.clone(),
                    project: project.clone(),
                    declared: remote.as_str().to_owned(),
                    found: remotes.clone(),
                });
            }
            Place::Gone(was) => match self.authority.moved(project.as_str(), was) {
                Moved::To(now) => {
                    let clone =
                        MainClone::of(&now).ok_or(DotsError::NotAClone { directory: now })?;
                    self.admitted(project, remote, clone, false)?
                }
                Moved::CloneAgain => self.again(project, remote, was)?,
                Moved::Unsaid => {
                    return Ok(ProjectOutcome::Missing {
                        reason: format!(
                            "its clone was at {}, and is not there; name where it is now, or its \
                             address to clone it again",
                            was.display()
                        ),
                        next: Some(format!(
                            "uze dots project add {} --dots {}",
                            remote.as_str(),
                            self.solution.name()
                        )),
                    });
                }
            },
            Place::NotCloned => self.find_or_clone(project, remote)?,
        };
        self.record(project, found)
    }

    fn record(&self, project: &Name, found: Found) -> DotsResult<ProjectOutcome> {
        self.dots
            .record()
            .take(self.solution, project, &found.clone)?;
        let clone = found.clone.path().to_path_buf();
        Ok(if found.made {
            ProjectOutcome::Cloned { clone }
        } else {
            ProjectOutcome::Used { clone }
        })
    }

    /// `clone`, when it may be `project` here; a second one where the person
    /// says, when another dots holds it.
    fn admitted(
        &self,
        project: &Name,
        remote: &Remote,
        clone: MainClone,
        made: bool,
    ) -> DotsResult<Found> {
        let admitted = self
            .dots
            .record()
            .admits(self.solution.name(), project, remote, &clone);
        let Err(refusal) = admitted else {
            return Ok(Found { clone, made });
        };
        if let DotsError::CloneHeld {
            clone: held,
            solution,
            ..
        } = &refusal
            && solution != self.solution.name()
            && let Some(folder) =
                self.authority
                    .second_clone(project.as_str(), held, solution.as_str())
        {
            return self.clone_into(&folder, project, remote);
        }
        Err(refusal)
    }

    /// A clone this machine has and nothing holds, in the folder or in the
    /// record, or a new one in the folder.
    fn find_or_clone(&self, project: &Name, remote: &Remote) -> DotsResult<Found> {
        if let Some(folder) = self.folder.get().and_then(Option::as_ref)
            && let Some(clone) = MainClone::among(folder, project, remote)
            && (self.clones.holder(&clone).is_none()
                || same_path(clone.path(), &folder.join(project.as_str())))
        {
            return self.admitted(project, remote, clone, false);
        }
        if let Some(clone) = self.clones.unclaimed(remote) {
            return self.admitted(project, remote, clone, false);
        }
        let folder = self
            .folder
            .get_or_init(|| self.authority.folder(project.as_str()));
        match folder {
            Some(folder) => self.clone_into(folder, project, remote),
            None => Err(DotsError::NoFolder {
                project: project.clone(),
            }),
        }
    }

    fn clone_into(&self, folder: &Path, project: &Name, remote: &Remote) -> DotsResult<Found> {
        let target = folder.join(project.as_str());
        self.dots.refuse_inside_dots(&target)?;
        if !uze_core::acquisition::marketplace::checkout_is_vacant(&target) {
            return Err(DotsError::Occupied {
                directory: target,
                declared: remote.as_str().to_owned(),
            });
        }
        clone_repository(remote, &target)?;
        let clone = MainClone::of(&target).ok_or(DotsError::NotAClone { directory: target })?;
        self.admitted(project, remote, clone, true)
    }
}

/// Clones `remote` at `target`. Git's own words on each address tried go to
/// the log, and the first thing it said of the declared one to the person.
pub(super) fn clone_repository(remote: &Remote, target: &Path) -> DotsResult<()> {
    let remote = remote.as_str();
    uze_core::acquisition::marketplace::clone_repository(remote, target).map_err(|error| {
        let UzeError::AcquisitionFailed(said) = &error else {
            return error.into();
        };
        tracing::warn!(%error, "a repository was not cloned");
        let first = said
            .lines()
            .skip_while(|line| !line.contains("Cloning into "))
            .nth(1)
            .or_else(|| said.lines().next())
            .unwrap_or_default();
        DotsError::Uncloned {
            remote: remote.to_owned(),
            reason: first.trim().trim_start_matches("fatal: ").to_owned(),
        }
    })
}

/// The folder every clone of `solution` that is there sits in, if it is one.
fn shared_folder(clones: &Clones, solution: &Name) -> Option<PathBuf> {
    let mut folders = clones
        .of(solution)
        .filter(|(_, clone)| clone.is_dir())
        .filter_map(|(_, clone)| clone.parent());
    let first = folders.next()?;
    folders
        .all(|folder| same_path(folder, first))
        .then(|| first.to_path_buf())
}
