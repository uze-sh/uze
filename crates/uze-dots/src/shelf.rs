//! The solutions of this machine, and what of each only this machine has.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use uze_core::UzeError;

use crate::{DotsError, MainClone, Name, Result, Solution};

/// What of a solution its team does not have yet.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Unshared {
    /// A file changed, added or taken out and not committed.
    pub uncommitted: bool,
    /// Commits no remote is known to hold, on any branch or in the stash.
    pub unpushed: usize,
}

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

    /// Reads what Git knows here, and asks no remote.
    pub fn unshared(&self) -> Result<Unshared> {
        let changed = self.git(&["status", "--porcelain", "--untracked-files=normal"])?;
        // A tag fetched from a remote may be on no branch of it.
        let unpushed = self.git(&[
            "rev-list",
            "--count",
            "--exclude=refs/tags/*",
            "--all",
            "--not",
            "--remotes",
        ])?;
        Ok(Unshared {
            uncommitted: !changed.trim().is_empty(),
            unpushed: unpushed.trim().parse().map_err(|_| DotsError::Git {
                at: self.root().to_path_buf(),
                reason: "it did not count the commits".to_owned(),
            })?,
        })
    }

    /// Git's answer about the solution's own repository, and never about one
    /// around UZE's home, which Git would find by walking up.
    pub(crate) fn git(&self, args: &[&str]) -> Result<String> {
        if MainClone::at(self.root()).is_none() {
            return Err(DotsError::NotARepository {
                solution: self.root().to_path_buf(),
            });
        }
        uze_git::read(self.root(), args)
            .map_err(|error| error.to_string())
            .and_then(|output| output.successful())
            .map_err(|reason| DotsError::Git {
                at: self.root().to_path_buf(),
                reason,
            })
    }
}

fn directories(dots: &Path) -> Result<Vec<PathBuf>> {
    let mut found = entries(dots)?;
    found.retain(|path| path.is_dir());
    Ok(found)
}

fn entries(dots: &Path) -> Result<Vec<PathBuf>> {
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
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in, publish_to_origin},
        temp::TempDir,
    };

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

    fn published(scratch: &TempDir) -> Solution {
        let acme = Solution::new(&scratch.join("dots"), "acme".parse().unwrap());
        fs::create_dir_all(acme.root()).unwrap();
        fs::write(acme.file(), "projects:\n").unwrap();
        commit_everything_in(acme.root());
        let branch = acme.git(&["symbolic-ref", "--short", "HEAD"]).unwrap();
        publish_to_origin(acme.root(), branch.trim());
        acme
    }

    #[test]
    fn what_only_this_machine_has_is_said() {
        let unpushed = |count| Unshared {
            unpushed: count,
            ..Unshared::default()
        };
        let scratch = TempDir::new("dots-unshared");
        let acme = published(&scratch);
        let git = |args: &[&str]| isolated_git_in(acme.root(), args);
        assert_eq!(acme.unshared().unwrap(), Unshared::default());

        fs::write(acme.root().join("new"), "").unwrap();
        // The operator's choice of what `git status` shows hides nothing here.
        git(&["config", "status.showUntrackedFiles", "no"]);
        let uncommitted = Unshared {
            uncommitted: true,
            unpushed: 0,
        };
        assert_eq!(acme.unshared().unwrap(), uncommitted);

        git(&["stash", "-q", "-u"]);
        assert!(acme.unshared().unwrap().unpushed > 0);
        git(&["stash", "drop", "-q"]);

        git(&["switch", "-q", "-c", "aside"]);
        git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        git(&["switch", "-q", "-"]);
        assert_eq!(acme.unshared().unwrap(), unpushed(1));
        git(&["tag", "kept", "aside"]);
        git(&["branch", "-q", "-D", "aside"]);
        assert_eq!(acme.unshared().unwrap(), Unshared::default());
        git(&["switch", "-q", "--detach", "kept"]);
        assert_eq!(acme.unshared().unwrap(), unpushed(1));
    }

    #[test]
    fn a_repository_with_no_remote_has_shared_nothing() {
        let scratch = TempDir::new("dots-no-origin");
        let acme = published(&scratch);
        isolated_git_in(acme.root(), &["remote", "remove", "origin"]);
        assert_eq!(acme.unshared().unwrap().unpushed, 1);
    }

    #[test]
    fn a_repository_around_the_home_does_not_answer_for_a_solution() {
        let scratch = TempDir::new("dots-around");
        isolated_git_in(scratch.path(), &["init", "-q", "."]);
        let acme = Solution::new(&scratch.join("dots"), "acme".parse().unwrap());
        fs::create_dir_all(acme.root()).unwrap();
        assert!(matches!(
            acme.unshared(),
            Err(DotsError::NotARepository { .. })
        ));
    }
}
