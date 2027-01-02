//! What can go wrong with a solution, each said so a person can act on it. A
//! person knows a solution as "a dots", so that is the word of every message.

use std::path::{Path, PathBuf};

use uze_core::UzeError;

use crate::Name;

pub type Result<T> = std::result::Result<T, DotsError>;

#[derive(Debug, thiserror::Error)]
pub enum DotsError {
    /// `dots.yaml` says something UZE does not accept. The file is its
    /// authors' to mend, so this names where and what to do.
    #[error("{}{}: {reason}", path.display(), at_line(*line))]
    Malformed {
        path: PathBuf,
        line: Option<usize>,
        reason: String,
    },
    #[error("{} has no dots.yaml, so it declares nothing", solution.display())]
    NoDeclaration { solution: PathBuf },
    #[error("{0}")]
    InvalidName(String),
    #[error("the repository's address is refused: {0}")]
    InvalidRemote(String),
    /// The remote a project would be declared by, refused.
    #[error(
        "the project at {} is declared by its remote `{remote}`: {reason}", clone.display()
    )]
    UndeclarableRemote {
        clone: PathBuf,
        remote: String,
        reason: String,
    },
    #[error(
        "{} is not there; name the directory of a clone, or a repository by its Git address",
        named.display()
    )]
    NoDirectory { named: PathBuf },
    #[error("another uze is working on `{0}`; run this again when it finishes")]
    Busy(Name),
    #[error(
        "`{project}` is already declared as {remote}; give this one another name, or correct the \
         `git` of that one"
    )]
    ProjectDeclared { project: Name, remote: String },
    #[error("`{solution}` declares no project `{project}`")]
    NotDeclared { solution: Name, project: Name },
    #[error(
        "{} is already `{project}` of `{solution}`, and a clone is one project of one dots; \
         clone the repository again for this one",
        clone.display()
    )]
    CloneHeld {
        clone: PathBuf,
        solution: Name,
        project: Name,
    },
    #[error(
        "{} is inside {}, which is kept for dots; clone the project outside it",
        clone.display(),
        solutions.display()
    )]
    CloneInsideSolution { clone: PathBuf, solutions: PathBuf },
    #[error(
        "`{solution}` and `{recorded}` are the same directory, {}; use `{recorded}`, or take that \
         name away",
        path.display()
    )]
    SameDirectory {
        solution: Name,
        recorded: Name,
        path: PathBuf,
    },
    #[error("{}", no_remote(clone, *several))]
    NoRemote { clone: PathBuf, several: bool },
    #[error(
        "{} {}, and `{project}` is declared as {declared}; name a clone of that repository, or \
         correct the address that is wrong",
        clone.display(),
        cloned_from(found)
    )]
    OtherRemote {
        clone: PathBuf,
        project: Name,
        declared: String,
        /// The addresses of the clone's remotes, fit to be shown.
        found: Vec<String>,
    },
    #[error("a dots named `{solution}` is already at {}", path.display())]
    NameTaken { solution: Name, path: PathBuf },
    #[error("{} is there already and is no clone of {declared}; it was left as it is", directory.display())]
    Occupied {
        directory: PathBuf,
        declared: String,
    },
    #[error("{remote} could not be cloned: {reason}")]
    Uncloned { remote: String, reason: String },
    #[error("{} is not a clone of anything", directory.display())]
    NotAClone { directory: PathBuf },
    #[error(
        "`{project}` is cloned nowhere, and the clones of its dots share no folder to put it in; \
         run this at a terminal to be asked, or clone it yourself and name the directory"
    )]
    NoFolder { project: Name },
    #[error("{} is not a Git repository, and a dots is one", solution.display())]
    NotARepository { solution: PathBuf },
    #[error("Git could not answer about {}: {reason}", at.display())]
    Git { at: PathBuf, reason: String },
    /// A repository of a submodule that is checked out nowhere.
    #[error(
        "{} is what a submodule left there, and uze does not know what it holds", directory.display()
    )]
    LeftBehind { directory: PathBuf },
    /// What a harness would load from a solution, and nobody can be shown.
    #[error(
        "{} holds more than uze reads of a harness's configuration, or is no file", path.display()
    )]
    UnreadableConfiguration { path: PathBuf },
    #[error("a directory whose path is not UTF-8 text cannot be recorded; rename it")]
    UnrecordablePath,
    /// The record is never set aside to start over: nothing could say again
    /// what was in it.
    #[error(
        "{reason}. Nothing else knows where your projects are cloned, so it was left as it is: \
         mend it, or move it away and say again where each clone is"
    )]
    UnreadableRecord { reason: String },
    #[error(transparent)]
    Core(#[from] UzeError),
}

impl DotsError {
    pub(crate) fn unanswered(at: &Path, reason: impl Into<String>) -> Self {
        Self::Git {
            at: at.to_path_buf(),
            reason: reason.into(),
        }
    }
}

fn at_line(line: Option<usize>) -> String {
    line.map(|line| format!(":{line}")).unwrap_or_default()
}

fn no_remote(clone: &Path, several: bool) -> String {
    let clone = clone.display();
    if several {
        return format!(
            "{clone} has several remotes and none is `origin`; name the project by its address"
        );
    }
    format!(
        "{clone} has no remote, and a project is declared by its remote; push it somewhere the \
         team reaches first"
    )
}

fn cloned_from(found: &[String]) -> String {
    match found {
        [] => "has no remote".to_owned(),
        found => format!("is a clone of {}", found.join(" and ")),
    }
}
