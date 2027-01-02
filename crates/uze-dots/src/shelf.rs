//! The solutions of this machine.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use uze_core::{
    UzeError,
    path::{canonical, is_within, same_path},
};

use crate::{DotsError, MainClone, Name, Result, Solution};

impl Solution {
    /// Every solution in `dots`, by name. A directory with no `dots.yaml` is
    /// one all the same, so whoever asks can say what is wrong with it.
    pub fn all(dots: &Path) -> Result<Vec<Self>> {
        let mut names: Vec<Name> = directories(dots)?
            .iter()
            .filter_map(|path| path.file_name()?.to_str()?.parse().ok())
            .collect();
        names.sort();
        Ok(names
            .into_iter()
            .map(|name| Self::new(dots, name))
            .collect())
    }

    /// Whatever in `dots` holds `name` already, on any platform the
    /// solution's people use.
    pub(crate) fn taken(dots: &Path, name: &Name) -> Result<Option<PathBuf>> {
        Ok(entries(dots)?.into_iter().find(|path| {
            path.file_name()
                .and_then(|held| held.to_str())
                .is_some_and(|held| held.eq_ignore_ascii_case(name.as_str()))
        }))
    }

    /// The solution in `dots` whose directory `directory` is in, or is another
    /// worktree of. A solution may be a link to a directory kept elsewhere.
    pub fn holding(dots: &Path, directory: &Path) -> Result<Option<Self>> {
        let mut all = Self::all(dots)?;
        if all.is_empty() {
            return Ok(None);
        }
        let directory = canonical(directory).map_err(UzeError::read(directory))?;
        let roots: Vec<_> = all
            .iter()
            .map(|solution| canonical(solution.root()).ok())
            .collect();
        let at = |holds: &dyn Fn(&Path) -> bool| {
            roots
                .iter()
                .position(|root| root.as_deref().is_some_and(holds))
        };
        let found = at(&|root| is_within(&directory, root)).or_else(|| {
            let clone = MainClone::of(&directory)?;
            at(&|root| same_path(clone.path(), root))
        });
        Ok(found.map(|found| all.swap_remove(found)))
    }

    /// Git's answer about the solution's own repository, and never about one
    /// around UZE's home, which Git would find by walking up.
    pub(crate) fn git(&self, args: &[&str]) -> Result<String> {
        if MainClone::at(self.root()).is_none() {
            return Err(DotsError::NotARepository {
                solution: self.root().to_path_buf(),
            });
        }
        git(self.root(), args)
    }
}

/// Git's answer in the working tree `at`, which the caller knows to be one.
pub(crate) fn git(at: &Path, args: &[&str]) -> Result<String> {
    uze_git::read(at, args)
        .map_err(|error| error.to_string())
        .and_then(|output| output.successful())
        .map_err(|reason| DotsError::unanswered(at, reason))
}

fn directories(dots: &Path) -> Result<Vec<PathBuf>> {
    let mut found = entries(dots)?;
    found.retain(|path| path.is_dir());
    Ok(found)
}

pub(crate) fn entries(dots: &Path) -> Result<Vec<PathBuf>> {
    let listed = match fs::read_dir(dots) {
        Ok(listed) => listed,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(UzeError::read(dots)(error).into()),
    };
    listed
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| UzeError::read(dots)(error).into())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::temp::TempDir;

    #[test]
    fn every_directory_named_as_a_solution_is_one() {
        let scratch = TempDir::new("dots-all");
        let dots = scratch.join("dots");
        assert_eq!(Solution::all(&dots).unwrap(), []);
        for directory in ["billing", "acme", ".acme.new"] {
            fs::create_dir_all(dots.join(directory)).unwrap();
        }
        fs::write(dots.join("notes"), "").unwrap();
        let names: Vec<_> = Solution::all(&dots)
            .unwrap()
            .iter()
            .map(|solution| solution.name().to_string())
            .collect();
        assert_eq!(names, ["acme", "billing"]);
    }

    #[test]
    fn a_directory_is_held_by_the_solution_it_is_in() {
        let scratch = TempDir::new("dots-holding");
        let dots = scratch.join("dots");
        let acme = Solution::new(&dots, "acme".parse().unwrap());
        let inside = acme.root().join("rules");
        fs::create_dir_all(&inside).unwrap();
        let holding = |at: &Path| Solution::holding(&dots, at);
        assert_eq!(holding(&inside).unwrap(), Some(acme.clone()));
        assert_eq!(holding(&dots).unwrap(), None);
        assert_eq!(holding(scratch.path()).unwrap(), None);
    }
}
