//! The clone a person works in, as Git describes it.

use std::path::{Path, PathBuf};

use uze_core::{
    acquisition::git::redact,
    path::{canonical, same_path},
};

use crate::{DotsError, Name, Remote, Result, shown};

/// The main working tree of a repository, which every worktree of it is
/// known by. Only one holding its own `.git` is one: a submodule, a bare
/// repository and a Git directory kept apart have no clone to record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MainClone(PathBuf);

impl MainClone {
    /// The clone `directory` is in, or `None` when it is in none. Every launch
    /// asks it, so Git is asked only where the files do not say: in a linked
    /// worktree, a submodule, or a repository laid out some other way.
    pub fn of(directory: &Path) -> Option<Self> {
        let directory = canonical(directory).ok()?;
        let top = directory
            .ancestors()
            .find(|level| level.join(".git").symlink_metadata().is_ok())?;
        let kept = top.join(".git");
        if !kept.is_symlink() && kept.join("HEAD").is_file() && !kept.join("commondir").exists() {
            return Some(Self(top.to_path_buf()));
        }
        let shared = uze_git::repository::common_dir(&directory).ok()?;
        if shared.file_name()? != ".git" {
            return None;
        }
        canonical(shared.parent()?).ok().map(Self)
    }

    /// The clone whose main working tree is `directory` itself.
    pub(crate) fn at(directory: &Path) -> Option<Self> {
        let directory = canonical(directory).ok()?;
        Self::of(&directory).filter(|clone| same_path(&clone.0, &directory))
    }

    /// The clone in `folder` of the repository `declared` names: the one called
    /// `name`, or whichever there is.
    pub fn among(folder: &Path, name: &Name, declared: &Remote) -> Option<Self> {
        let mut held: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.join(".git").is_dir())
            .collect();
        let named = folder.join(name.as_str());
        held.sort_by_key(|path| (*path != named, path.clone()));
        held.iter()
            .filter_map(|path| Self::at(path))
            .find(|clone| clone.is_of(declared).unwrap_or(false))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The address a project is declared by: `origin`'s, or the only remote's.
    /// A credential the clone keeps in it stays in the clone.
    pub fn remote(&self) -> Result<Remote> {
        let remotes = self.remotes()?;
        let chosen = match remotes.as_slice() {
            [only] => Some(only),
            several => several.iter().find(|remote| remote.name == "origin"),
        };
        let Some(chosen) = chosen else {
            return Err(DotsError::NoRemote {
                clone: self.0.clone(),
                several: !remotes.is_empty(),
            });
        };
        Remote::of_clone(&chosen.url).or_else(|refusal| {
            self.rewritten(&chosen.name)
                .and_then(|url| Remote::of_clone(&url).ok())
                .ok_or_else(|| match refusal {
                    DotsError::InvalidRemote(reason) => DotsError::UndeclarableRemote {
                        clone: self.0.clone(),
                        remote: shown(&chosen.name),
                        reason,
                    },
                    other => other,
                })
        })
    }

    /// Whether any remote of the clone is the repository `declared` names: a
    /// person who works from a fork keeps the team's as a second one.
    pub(crate) fn is_of(&self, declared: &Remote) -> Result<bool> {
        let names_it =
            |url: &str| Remote::of_clone(url).is_ok_and(|found| found.same_repository(declared));
        let remotes = self.remotes()?;
        Ok(remotes.iter().any(|remote| names_it(&remote.url))
            || remotes
                .iter()
                .filter_map(|remote| self.rewritten(&remote.name))
                .any(|url| names_it(&url)))
    }

    /// Each remote's address, fit to be shown.
    pub(crate) fn addresses(&self) -> Result<Vec<String>> {
        let remotes = self.remotes()?;
        Ok(remotes
            .iter()
            .map(|remote| shown(&redact(&remote.url)))
            .collect())
    }

    fn remotes(&self) -> Result<Vec<Configured>> {
        let listed = [
            "config",
            "--local",
            "--includes",
            "-z",
            "--get-regexp",
            r"^remote\..*\.url$",
        ];
        let answer = uze_git::read(&self.0, &listed)
            .map_err(|error| error.to_string())
            .and_then(|output| output.or_exit(&[1]))
            .map_err(|reason| DotsError::Git {
                at: self.0.clone(),
                reason,
            })?;
        Ok(answer
            .split('\0')
            .filter_map(|entry| {
                let (key, url) = entry.split_once('\n')?;
                let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
                Some(Configured {
                    name: name.to_owned(),
                    url: url.to_owned(),
                })
            })
            .collect())
    }

    /// The address Git reaches for the remote `name`, once this machine's
    /// `url.<base>.insteadOf` has spelled out a shorthand.
    fn rewritten(&self, name: &str) -> Option<String> {
        uze_git::read(&self.0, &["remote", "get-url", "--", name])
            .ok()?
            .successful()
            .ok()
            .map(|url| url.trim_end().to_owned())
    }
}

/// A remote as the clone's configuration spells it.
struct Configured {
    name: String,
    url: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in},
        temp::TempDir,
    };

    fn clone_with(scratch: &TempDir, settings: &[(&str, &str)]) -> MainClone {
        isolated_git_in(scratch.path(), &["init", "-q", "."]);
        for (key, value) in settings {
            isolated_git_in(scratch.path(), &["config", "--add", key, value]);
        }
        MainClone::of(scratch.path()).unwrap()
    }

    fn remote(written: &str) -> Remote {
        Remote::parse(written).unwrap()
    }

    #[test]
    fn a_project_is_declared_by_origin_or_the_only_remote() {
        for (settings, declared) in [
            (
                vec![
                    ("remote.fork.url", "git@h:me/back.git"),
                    ("remote.origin.url", "git@h:team/back.git"),
                ],
                "git@h:team/back.git",
            ),
            (
                vec![("remote.team.url", "https://h/team/back")],
                "https://h/team/back",
            ),
            (
                vec![("remote.origin.url", "https://me:s3cret@h/team/back")],
                "https://h/team/back",
            ),
            (
                vec![
                    ("remote.origin.url", "work:back"),
                    ("url.git@h:team/.insteadOf", "work:"),
                ],
                "git@h:team/back",
            ),
        ] {
            let scratch = TempDir::new("dots-remote");
            let clone = clone_with(&scratch, &settings);
            assert_eq!(clone.remote().unwrap().as_str(), declared);
            assert!(clone.is_of(&remote("https://h/team/back")).unwrap());
            assert!(!clone.is_of(&remote("https://h/team/front")).unwrap());
        }
    }

    #[test]
    fn a_clone_nobody_else_reaches_declares_nothing() {
        for (settings, says) in [
            (vec![], "no remote"),
            (
                vec![
                    ("remote.a.url", "git@h:a/back"),
                    ("remote.b.url", "git@h:b/back"),
                ],
                "none is `origin`",
            ),
            (
                vec![("remote.origin.url", "/srv/back.git")],
                "whole team can reach",
            ),
        ] {
            let scratch = TempDir::new("dots-no-remote");
            let error = clone_with(&scratch, &settings).remote().unwrap_err();
            assert!(error.to_string().contains(says), "{error}");
        }
    }

    #[test]
    fn the_team_s_repository_may_be_a_fork_s_second_remote() {
        let scratch = TempDir::new("dots-fork");
        let clone = clone_with(
            &scratch,
            &[
                ("remote.origin.url", "git@h:me/back.git"),
                ("remote.upstream.url", "git@h:team/back.git"),
            ],
        );
        assert!(clone.is_of(&remote("https://h/team/back")).unwrap());
    }

    #[test]
    fn an_address_is_shown_without_its_credential() {
        let scratch = TempDir::new("dots-shown");
        let url = "https://me:s3cret@h/team/back";
        let clone = clone_with(&scratch, &[("remote.origin.url", url)]);
        let shown = clone.addresses().unwrap().concat();
        assert!(shown.contains("h/team/back"), "{shown}");
        assert!(!shown.contains("s3cret"), "{shown}");
    }

    #[test]
    fn a_directory_inside_a_clone_is_not_one() {
        let scratch = TempDir::new("dots-at");
        clone_with(&scratch, &[]);
        let inside = scratch.join("src");
        std::fs::create_dir_all(&inside).unwrap();
        assert!(MainClone::at(scratch.path()).is_some());
        assert_eq!(MainClone::at(&inside), None);
        assert_eq!(MainClone::at(&scratch.join("gone")), None);
    }

    /// Every launch asks, and most are in no repository of a dots.
    #[test]
    fn git_is_asked_for_a_clone_only_in_a_worktree_of_it() {
        let scratch = TempDir::new("dots-clone-asks");
        let clone = scratch.join("back");
        std::fs::create_dir_all(clone.join("src")).unwrap();
        std::fs::write(clone.join("src/main.rs"), "").unwrap();
        commit_everything_in(&clone);
        isolated_git_in(&clone, &["worktree", "add", "-q", "--detach", "../aside"]);
        let clone = canonical(&clone).unwrap();
        for (directory, found, processes) in [
            (scratch.path().to_path_buf(), None, 0),
            (clone.join("src"), Some(&clone), 0),
            (scratch.join("aside"), Some(&clone), 1),
        ] {
            let before = uze_git::processes_started_on_this_thread();
            let at = MainClone::of(&directory);
            assert_eq!(at.as_ref().map(|at| &at.0), found);
            let asked = uze_git::processes_started_on_this_thread() - before;
            assert_eq!(asked, processes, "{}", directory.display());
        }
    }
}
