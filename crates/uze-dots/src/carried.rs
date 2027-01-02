//! What a solution holds that a harness would load as its own configuration:
//! hooks, servers, plugins and permissions, any of which runs something.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use uze_core::{
    UzeError,
    digest::sha256,
    path::{canonical, is_within, portable, same_path},
};

use crate::{DotsError, MainClone, Result, Solution, shelf::git};

/// More than any team keeps of these, and little enough to read before a
/// launch.
const MOST_FILES: usize = 2_000;
const MOST_BYTES: u64 = 32 * 1024 * 1024;

impl Solution {
    /// Each file a harness started in `directory` would load, by its path in
    /// the repository, with its digest. `loaded` is what the harnesses read
    /// from a directory, and every directory up to the repository's top is
    /// looked in. What Git ignores is left out: it did not come with the
    /// repository, and a harness keeps the person's own answers there.
    pub fn carried(
        &self,
        directory: &Path,
        loaded: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, String>> {
        let directory = canonical(directory).map_err(UzeError::read(directory))?;
        let top = self.top_of(&directory)?;
        let mut found = Found {
            ignored: self.ignored_among(&top, &directory, loaded)?,
            ..Found::default()
        };
        for level in directory
            .ancestors()
            .take_while(|level| is_within(level, &top))
        {
            for relative in loaded {
                found.collect(&level.join(relative))?;
            }
        }
        found
            .files
            .into_iter()
            .map(|path| {
                let bytes = fs::read(&path).map_err(UzeError::read(&path))?;
                let shown = path.strip_prefix(&top).unwrap_or(&path);
                Ok((portable(shown), sha256(&bytes)))
            })
            .collect()
    }

    /// The top of the working tree `directory` is in, so an agent's checkout
    /// of the solution answers as the solution does. A repository of its own
    /// kept inside is part of the solution.
    fn top_of(&self, directory: &Path) -> Result<PathBuf> {
        let root = canonical(self.root()).map_err(UzeError::read(self.root()))?;
        let own = MainClone::of(directory).is_some_and(|clone| same_path(clone.path(), &root));
        let top = own
            .then(|| uze_git::repository::root(directory).ok())
            .flatten()
            .and_then(|top| canonical(&top).ok());
        Ok(top.unwrap_or(root))
    }

    fn ignored_among(
        &self,
        top: &Path,
        directory: &Path,
        loaded: &BTreeSet<&str>,
    ) -> Result<BTreeSet<PathBuf>> {
        let mut args: Vec<String> = [
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--directory",
            "--exclude-standard",
            "--",
        ]
        .map(str::to_owned)
        .into();
        for level in directory
            .ancestors()
            .take_while(|level| is_within(level, top))
        {
            let level = level.strip_prefix(top).unwrap_or(level);
            args.extend(
                loaded
                    .iter()
                    .map(|relative| format!(":(literal){}", portable(&level.join(relative)))),
            );
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let listed = git(top, &args)?;
        Ok(listed
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(|path| top.join(path))
            .collect())
    }
}

#[derive(Default)]
struct Found {
    /// Files, and directories whole, that are passed over.
    ignored: BTreeSet<PathBuf>,
    files: BTreeSet<PathBuf>,
    bytes: u64,
    /// Everything looked at, so directories that link to each other end.
    seen: usize,
}

impl Found {
    /// Follows links, as a harness does.
    fn collect(&mut self, path: &Path) -> Result<()> {
        let Some(metadata) = fs::metadata(path)
            .ok()
            .filter(|_| !self.ignored.contains(path))
        else {
            return Ok(());
        };
        self.seen += 1;
        self.bytes += if metadata.is_file() {
            metadata.len()
        } else {
            0
        };
        let readable = metadata.is_file() || metadata.is_dir();
        if !readable || self.seen > MOST_FILES || self.bytes > MOST_BYTES {
            return Err(DotsError::UnreadableConfiguration {
                path: path.to_path_buf(),
            });
        }
        if metadata.is_dir() {
            for entry in fs::read_dir(path).map_err(UzeError::read(path))? {
                self.collect(&entry.map_err(UzeError::read(path))?.path())?;
            }
            return Ok(());
        }
        self.files.insert(path.to_path_buf());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in},
        temp::TempDir,
    };

    fn acme(scratch: &TempDir) -> Solution {
        let acme = Solution::new(&scratch.join("dots"), "acme".parse().unwrap());
        fs::create_dir_all(acme.root().join("rules")).unwrap();
        fs::write(acme.file(), "projects:\n").unwrap();
        commit_everything_in(acme.root());
        acme
    }

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn names(solution: &Solution, directory: &Path) -> Vec<String> {
        let loaded = BTreeSet::from([".vendor/settings.json", ".vendor/skills", ".tools.json"]);
        solution
            .carried(directory, &loaded)
            .unwrap()
            .into_keys()
            .collect()
    }

    #[test]
    fn a_file_is_found_from_every_directory_that_would_load_it() {
        let scratch = TempDir::new("dots-carried");
        let acme = acme(&scratch);
        assert!(names(&acme, acme.root()).is_empty());
        let root = acme.root().to_path_buf();
        write(root.join(".vendor/settings.json"), "{}");
        write(root.join(".vendor/skills/a/SKILL.md"), "a");
        write(root.join(".vendor/notes"), "nobody loads it");
        write(root.join("rules/.tools.json"), "{}");
        let at_the_top = [".vendor/settings.json", ".vendor/skills/a/SKILL.md"];
        assert_eq!(names(&acme, &root), at_the_top);
        let below = names(&acme, &root.join("rules"));
        assert_eq!(below[2..], ["rules/.tools.json"]);
        assert_eq!(below[..2], at_the_top);
    }

    #[test]
    fn what_git_ignores_is_the_persons_own() {
        let scratch = TempDir::new("dots-carried-ignored");
        let acme = acme(&scratch);
        write(acme.root().join(".tools.json"), "{}");
        write(acme.root().join(".git/info/exclude"), ".tools.json\n");
        assert!(names(&acme, acme.root()).is_empty());
        write(acme.root().join(".vendor/skills/.gitignore"), "modules/\n");
        for module in 0..=MOST_FILES {
            write(
                acme.root().join(format!(".vendor/skills/modules/{module}")),
                "",
            );
        }
        assert_eq!(names(&acme, acme.root()), [".vendor/skills/.gitignore"]);
        fs::remove_dir_all(acme.root().join(".vendor")).unwrap();
        isolated_git_in(acme.root(), &["add", "-f", ".tools.json"]);
        assert_eq!(names(&acme, acme.root()), [".tools.json"]);
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_to_what_it_loads() {
        use std::os::unix::fs::symlink;
        let scratch = TempDir::new("dots-carried-link");
        let acme = acme(&scratch);
        write(acme.root().join("shared/settings.json"), "{}");
        symlink("shared", acme.root().join(".vendor")).unwrap();
        assert_eq!(names(&acme, acme.root()), [".vendor/settings.json"]);

        fs::create_dir(acme.root().join("shared/skills")).unwrap();
        for again in ["one", "two"] {
            symlink(".", acme.root().join("shared/skills").join(again)).unwrap();
        }
        let loaded = BTreeSet::from([".vendor/skills"]);
        assert!(acme.carried(acme.root(), &loaded).is_err());
    }
}
