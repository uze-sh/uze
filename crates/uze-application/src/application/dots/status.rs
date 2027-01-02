//! What each dots of this machine is, and what of it nobody else has.

use std::path::{Path, PathBuf};

use serde::Serialize;
use uze_core::{Result, home::UzeHome};
use uze_dots::{DotsError, Place, Solution};

use super::{Dots, clones_record, manifest_of, refused};
use crate::application::{DeclaredPluginHealth, HeldDifferently};

/// A dots, as `uze dots list` and `uze status` say it.
#[derive(Clone, Debug, Serialize)]
pub struct DotsSummary {
    pub dots: String,
    pub path: PathBuf,
    /// Why its `dots.yaml` does not read, or the record does not follow it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    pub plugins: Vec<DeclaredPluginHealth>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_differently: Vec<HeldDifferently>,
    pub projects: Vec<DotsProject>,
    pub unshared: UnsharedWork,
}

#[derive(Clone, Debug, Serialize)]
pub struct DotsProject {
    pub project: String,
    pub remote: String,
    #[serde(flatten)]
    pub place: ProjectPlace,
}

/// Where this machine has one project.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectPlace {
    Cloned {
        clone: PathBuf,
    },
    /// It was cloned here, and is not there any more.
    Gone {
        clone: PathBuf,
    },
    /// What is there is a clone of another repository.
    OtherRepository {
        clone: PathBuf,
    },
    NotCloned,
}

/// What of a dots its team does not have.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct UnsharedWork {
    pub uncommitted: bool,
    pub unpushed: usize,
    /// Why Git could not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
}

/// The dots a project belongs to.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProjectDots {
    pub dots: String,
    pub project: String,
    /// Why its `dots.yaml` does not read, or the record does not follow it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

impl Dots<'_> {
    /// Every dots of this machine, with no network.
    #[tracing::instrument(name = "dots.list", skip_all, err)]
    pub fn list(&self) -> Result<Vec<DotsSummary>> {
        Solution::all(&self.0.home.dots_dir())
            .map_err(refused)?
            .iter()
            .map(|solution| self.summary(solution))
            .collect()
    }

    /// The dots called `name`.
    #[tracing::instrument(name = "dots.status", skip_all, fields(name = %name), err)]
    pub fn status(&self, name: &str) -> Result<DotsSummary> {
        self.summary(&self.named(name)?)
    }

    fn summary(&self, solution: &Solution) -> Result<DotsSummary> {
        let problem = said(self.record().bring_in_step(solution));
        let clones = self.record().read().map_err(refused)?;
        // One that does not read is the problem already said.
        let declaration = solution.read().unwrap_or_default();
        let manifest = manifest_of(&declaration);
        let project = self.0.project();
        let places = clones.places(solution.name(), &declaration);
        Ok(DotsSummary {
            dots: solution.name().to_string(),
            path: solution.root().to_path_buf(),
            problem,
            plugins: project.declared_health(&manifest),
            held_differently: project.held_differently(solution.root(), &manifest),
            projects: declaration
                .projects
                .iter()
                .map(|(name, remote)| DotsProject {
                    project: name.to_string(),
                    remote: remote.as_str().to_owned(),
                    place: placed(&places[name]),
                })
                .collect(),
            unshared: unshared(solution, self.0.home.root()),
        })
    }

    /// The dots the project at `directory` belongs to, if it is in one.
    pub fn of_project(&self, directory: &Path) -> Option<ProjectDots> {
        let belonging = self.record().read().ok()?.belonging(directory)?;
        Some(ProjectDots {
            dots: belonging.solution.name().to_string(),
            project: belonging.project?.to_string(),
            problem: said(self.record().bring_in_step(&belonging.solution)),
        })
    }
}

/// Brings the record in step with the dots `directory` has to do with, since
/// a plain `git pull` runs nothing of UZE's. What stops it stops nothing
/// else: `uze status` says it.
pub fn follow(home: &UzeHome, directory: &Path) {
    if let Err(error) = clones_record(home).bring_in_step_at(directory) {
        tracing::warn!(%error, "the record of the dots is behind");
    }
}

fn said(outcome: std::result::Result<bool, DotsError>) -> Option<String> {
    outcome.err().map(|error| error.to_string())
}

fn placed(place: &Place) -> ProjectPlace {
    match place {
        Place::Cloned(clone) => ProjectPlace::Cloned {
            clone: clone.clone(),
        },
        Place::Gone(clone) => ProjectPlace::Gone {
            clone: clone.clone(),
        },
        Place::OtherRepository { clone, .. } => ProjectPlace::OtherRepository {
            clone: clone.clone(),
        },
        Place::NotCloned => ProjectPlace::NotCloned,
    }
}

fn unshared(solution: &Solution, home: &Path) -> UnsharedWork {
    match solution.unshared(home) {
        Ok(unshared) => UnsharedWork {
            uncommitted: unshared.uncommitted,
            unpushed: unshared.unpushed,
            unknown: None,
        },
        Err(error) => UnsharedWork {
            unknown: Some(error.to_string()),
            ..UnsharedWork::default()
        },
    }
}
