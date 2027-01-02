//! The dots of this machine.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use uze_core::{
    UzeError,
    path::{canonical, is_within, same_path},
};

use crate::{Dots, DotsError, MainClone, Name, Result};

impl Dots {
    /// Every dots in `shelf`, by name. A directory with no `dots.yaml` is
    /// one all the same, so whoever asks can say what is wrong with it.
    pub fn all(shelf: &Path) -> Result<Vec<Self>> {
        let mut names: Vec<Name> = directories(shelf)?
            .iter()
            .filter_map(|path| path.file_name()?.to_str()?.parse().ok())
            .collect();
        names.sort();
        Ok(names
            .into_iter()
            .map(|name| Self::new(shelf, name))
            .collect())
    }

    /// Whatever in `shelf` holds `name` already, on any platform the
    /// dots' people use.
    pub(crate) fn taken(shelf: &Path, name: &Name) -> Result<Option<PathBuf>> {
        Ok(entries(shelf)?.into_iter().find(|path| {
            path.file_name()
                .and_then(|held| held.to_str())
                .is_some_and(|held| held.eq_ignore_ascii_case(name.as_str()))
        }))
    }

    /// The dots in `shelf` whose directory `directory` is in, or is another
    /// worktree of. A dots may be a link to a directory kept elsewhere.
    pub fn holding(shelf: &Path, directory: &Path) -> Result<Option<Self>> {
        let mut all = Self::all(shelf)?;
        if all.is_empty() {
            return Ok(None);
        }
        let directory = canonical(directory).map_err(UzeError::read(directory))?;
        let roots: Vec<_> = all.iter().map(|dots| canonical(dots.root()).ok()).collect();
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

    /// Git's answer about the dots' own repository, and never about one
    /// around UZE's home, which Git would find by walking up.
    pub(crate) fn git(&self, args: &[&str]) -> Result<String> {
        if MainClone::at(self.root()).is_none() {
            return Err(DotsError::NotARepository {
                dots: self.root().to_path_buf(),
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

fn directories(shelf: &Path) -> Result<Vec<PathBuf>> {
    let mut found = entries(shelf)?;
    found.retain(|path| path.is_dir());
    Ok(found)
}

pub(crate) fn entries(shelf: &Path) -> Result<Vec<PathBuf>> {
    let listed = match fs::read_dir(shelf) {
        Ok(listed) => listed,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(UzeError::read(shelf)(error).into()),
    };
    listed
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| UzeError::read(shelf)(error).into())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::temp::TempDir;

    #[test]
    fn every_directory_named_as_a_dots_is_one() {
        let scratch = TempDir::new("dots-all");
        let shelf = scratch.join("dots");
        assert_eq!(Dots::all(&shelf).unwrap(), []);
        for directory in ["billing", "acme", ".acme.new"] {
            fs::create_dir_all(shelf.join(directory)).unwrap();
        }
        fs::write(shelf.join("notes"), "").unwrap();
        let names: Vec<_> = Dots::all(&shelf)
            .unwrap()
            .iter()
            .map(|dots| dots.name().to_string())
            .collect();
        assert_eq!(names, ["acme", "billing"]);
    }

    #[test]
    fn a_directory_is_held_by_the_dots_it_is_in() {
        let scratch = TempDir::new("dots-holding");
        let shelf = scratch.join("dots");
        let acme = Dots::new(&shelf, "acme".parse().unwrap());
        let inside = acme.root().join("rules");
        fs::create_dir_all(&inside).unwrap();
        let holding = |at: &Path| Dots::holding(&shelf, at);
        assert_eq!(holding(&inside).unwrap(), Some(acme.clone()));
        assert_eq!(holding(&shelf).unwrap(), None);
        assert_eq!(holding(scratch.path()).unwrap(), None);
    }
}
