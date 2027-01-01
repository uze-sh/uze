//! The solutions of this machine, and what of each only this machine has.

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

/// What of a solution its team does not have yet.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Unshared {
    /// A file changed, added or taken out and not committed, here or in any
    /// worktree.
    pub uncommitted: bool,
    /// Commits no remote is known to hold, on any branch or in the stash.
    pub unpushed: usize,
    /// Files Git was told to ignore, so nothing but a person can say whether
    /// they matter.
    pub ignored: Vec<PathBuf>,
}

/// A working tree of the solution's repository, and the commit it is at.
struct Worktree {
    path: PathBuf,
    head: Option<String>,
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

    /// The solution in `dots` whose directory `directory` is in, or is another
    /// worktree of. A solution may be a link to a directory kept elsewhere.
    pub fn holding(dots: &Path, directory: &Path) -> Result<Option<Self>> {
        let all = Self::all(dots)?;
        if all.is_empty() {
            return Ok(None);
        }
        let directory = canonical(directory).map_err(UzeError::read(directory))?;
        let clone = MainClone::of(&directory);
        Ok(all.into_iter().find(|solution| {
            canonical(solution.root()).is_ok_and(|root| {
                is_within(&directory, &root)
                    || clone
                        .as_ref()
                        .is_some_and(|clone| same_path(clone.path(), &root))
            })
        }))
    }

    /// Reads what Git knows here, and asks no remote.
    pub fn unshared(&self) -> Result<Unshared> {
        let worktrees = self.worktrees()?;
        let mut unshared = Unshared::default();
        for worktree in worktrees.iter().filter(|held| held.path.is_dir()) {
            let status = self.git_at(
                &worktree.path,
                &[
                    "status",
                    "--porcelain",
                    "-z",
                    "--untracked-files=normal",
                    "--ignored=matching",
                ],
            )?;
            for entry in status.split('\0').filter(|entry| !entry.is_empty()) {
                match entry.strip_prefix("!! ") {
                    None => unshared.uncommitted = true,
                    Some(ignored) => unshared
                        .ignored
                        .extend(beside(&worktree.path.join(ignored), &worktrees)?),
                }
            }
        }
        // A tag fetched from a remote may be on no branch of it. `--all` is
        // every branch and the stash, and each worktree may be at none.
        let mut counted = vec!["rev-list", "--count", "--exclude=refs/tags/*", "--all"];
        counted.extend(
            worktrees
                .iter()
                .filter_map(|worktree| worktree.head.as_deref()),
        );
        counted.extend(["--not", "--remotes"]);
        let unpushed = self.git(&counted)?;
        unshared.unpushed = unpushed.trim().parse().map_err(|_| DotsError::Git {
            at: self.root().to_path_buf(),
            reason: "it did not count the commits".to_owned(),
        })?;
        Ok(unshared)
    }

    fn worktrees(&self) -> Result<Vec<Worktree>> {
        let listed = self.git(&["worktree", "list", "--porcelain", "-z"])?;
        Ok(listed
            .split("\0\0")
            .filter_map(|described| {
                let mut lines = described.split('\0');
                let path = uze_git::native_path(lines.next()?.strip_prefix("worktree ")?);
                // A repository with no commit answers a commit of zeros.
                let head = lines
                    .find_map(|line| line.strip_prefix("HEAD "))
                    .filter(|head| head.bytes().any(|digit| digit != b'0'))
                    .map(str::to_owned);
                Some(Worktree { path, head })
            })
            .collect())
    }

    /// Git's answer about the solution's own repository, and never about one
    /// around UZE's home, which Git would find by walking up.
    pub(crate) fn git(&self, args: &[&str]) -> Result<String> {
        if MainClone::at(self.root()).is_none() {
            return Err(DotsError::NotARepository {
                solution: self.root().to_path_buf(),
            });
        }
        self.git_at(self.root(), args)
    }

    pub(crate) fn git_at(&self, worktree: &Path, args: &[&str]) -> Result<String> {
        uze_git::read(worktree, args)
            .map_err(|error| error.to_string())
            .and_then(|output| output.successful())
            .map_err(|reason| DotsError::Git {
                at: worktree.to_path_buf(),
                reason,
            })
    }
}

/// What of `ignored` is not a worktree, each of which answers for itself. A
/// directory that holds some is opened for what is beside them.
fn beside(ignored: &Path, worktrees: &[Worktree]) -> Result<Vec<PathBuf>> {
    let is_one = |path: &Path| worktrees.iter().any(|held| same_path(&held.path, path));
    let holds_one = |path: &Path| worktrees.iter().any(|held| is_within(&held.path, path));
    if is_one(ignored) {
        return Ok(Vec::new());
    }
    if ignored.is_symlink() || !holds_one(ignored) {
        return Ok(vec![ignored.to_path_buf()]);
    }
    let mut found = Vec::new();
    for entry in entries(ignored)? {
        found.extend(beside(&entry, worktrees)?);
    }
    Ok(found)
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
            ..Unshared::default()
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
    fn what_a_worktree_holds_is_said_too() {
        let scratch = TempDir::new("dots-unshared-worktree");
        let acme = published(&scratch);
        let git = |args: &[&str]| isolated_git_in(acme.root(), args);
        fs::write(acme.root().join(".git/info/exclude"), ".worktrees/\n").unwrap();
        git(&[
            "worktree",
            "add",
            "-q",
            "--detach",
            ".worktrees/one",
            "HEAD",
        ]);
        assert_eq!(acme.unshared().unwrap(), Unshared::default());
        let one = acme.root().join(".worktrees/one");
        assert_eq!(
            Solution::holding(&scratch.join("dots"), &one).unwrap(),
            Some(acme.clone())
        );

        isolated_git_in(&one, &["commit", "-q", "--allow-empty", "-m", "x"]);
        assert_eq!(acme.unshared().unwrap().unpushed, 1);
        fs::write(one.join("new"), "").unwrap();
        assert!(acme.unshared().unwrap().uncommitted);
    }

    #[test]
    fn what_git_ignores_is_named() {
        let scratch = TempDir::new("dots-ignored");
        let acme = published(&scratch);
        fs::write(acme.root().join(".git/info/exclude"), ".env\n").unwrap();
        fs::write(acme.root().join(".env"), "TOKEN=1").unwrap();
        let root = canonical(acme.root()).unwrap();
        assert_eq!(acme.unshared().unwrap().ignored, [root.join(".env")]);
    }

    #[test]
    fn a_directory_is_held_by_the_solution_it_is_in() {
        let scratch = TempDir::new("dots-holding");
        let acme = published(&scratch);
        let dots = scratch.join("dots");
        let inside = acme.root().join("rules");
        fs::create_dir_all(&inside).unwrap();
        assert_eq!(
            Solution::holding(&dots, &inside).unwrap(),
            Some(acme.clone())
        );
        assert_eq!(Solution::holding(&dots, &dots).unwrap(), None);
        assert_eq!(Solution::holding(&dots, scratch.path()).unwrap(), None);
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
