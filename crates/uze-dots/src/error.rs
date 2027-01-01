//! What can go wrong with a solution, each said so a person can act on it.

use std::path::PathBuf;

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
    #[error("another uze is working on `{0}`; run this again when it finishes")]
    Busy(Name),
    #[error(
        "`{project}` is already declared as {remote}; give this one another name, or correct the \
         `git` of that one"
    )]
    ProjectDeclared { project: Name, remote: String },
    #[error(transparent)]
    Core(#[from] UzeError),
}

fn at_line(line: Option<usize>) -> String {
    line.map(|line| format!(":{line}")).unwrap_or_default()
}
