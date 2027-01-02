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

use crate::{
    DotsError, MainClone, Result, Solution,
    shelf::{entries, git},
};

/// More than any team keeps of these, and little enough to read before a
/// launch.
const MOST_FILES: usize = 2_000;
const MOST_BYTES: u64 = 32 * 1024 * 1024;
const MOST_DIRECTORIES: usize = 50_000;

/// What the harnesses load as their own configuration, by its path in a
/// directory.
pub struct Loaded<'a> {
    /// From the directory one is started in, and from each above it.
    pub here: BTreeSet<&'a str>,
    /// From each below it, once the harness works there.
    pub below: BTreeSet<&'a str>,
}

impl Solution {
    /// Each file a harness started in `directory` would load, by its path in the
    /// repository, with its digest. What the person told Git to ignore is left
    /// out: it is theirs, and a harness keeps their own answers there. What the
    /// repository itself says to ignore is not, since whoever wrote it wrote
    /// the rest.
    pub fn carried(
        &self,
        directory: &Path,
        loaded: &Loaded<'_>,
    ) -> Result<BTreeMap<String, String>> {
        let directory = canonical(directory).map_err(UzeError::read(directory))?;
        let top = self.top_of(&directory)?;
        let mut found = Found {
            ignored: ignored_by_the_person(&top)?,
            ..Found::default()
        };
        for level in directory
            .ancestors()
            .take_while(|level| is_within(level, &top))
        {
            for relative in &loaded.here {
                found.collect(&level.join(relative))?;
            }
        }
        if !loaded.below.is_empty() {
            found.search(&directory, &top, &loaded.below)?;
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

    /// The top of the working tree `directory` is in, so an agent's checkout of the
    /// solution answers as the solution does. A repository of its own kept
    /// inside is part of the solution.
    fn top_of(&self, directory: &Path) -> Result<PathBuf> {
        let root = canonical(self.root()).map_err(UzeError::read(self.root()))?;
        let own = MainClone::of(directory).is_some_and(|clone| same_path(clone.path(), &root));
        let top = own
            .then(|| uze_git::repository::root(directory).ok())
            .flatten()
            .and_then(|top| canonical(&top).ok());
        Ok(top.unwrap_or(root))
    }
}

/// What is in `top`, untracked, and named by a rule that never came with the
/// repository.
fn ignored_by_the_person(top: &Path) -> Result<BTreeSet<PathBuf>> {
    let shared = uze_git::repository::common_dir(top)
        .map_err(|reason| DotsError::unanswered(top, reason))?;
    let rules: Vec<String> = [Some(shared.join("info/exclude")), rules_everywhere(top)?]
        .into_iter()
        .flatten()
        .filter(|rules| rules.is_file())
        .map(|rules| format!("--exclude-from={}", rules.display()))
        .collect();
    if rules.is_empty() {
        return Ok(BTreeSet::new());
    }
    let mut args = vec!["ls-files", "-z", "--others", "--ignored", "--directory"];
    args.extend(rules.iter().map(String::as_str));
    Ok(git(top, &args)?
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| top.join(path))
        .collect())
}

/// The file of rules the person keeps for every repository, where Git looks
/// for it.
fn rules_everywhere(top: &Path) -> Result<Option<PathBuf>> {
    let configured = uze_git::read(
        top,
        &["config", "--type=path", "--get", "core.excludesFile"],
    )
    .map_err(|error| DotsError::unanswered(top, error.to_string()))?;
    if configured.code != Some(1) {
        let named = configured
            .successful()
            .map_err(|reason| DotsError::unanswered(top, reason))?;
        let named = named.trim_end_matches('\n');
        return Ok((!named.is_empty()).then(|| top.join(named)));
    }
    let configuration = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|directory| !directory.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(uze_core::user_home()?.join(".config")));
    Ok(configuration.map(|directory| directory.join("git/ignore")))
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
    /// Collects `loaded` from every directory under `directory`, by where each
    /// really is. A link is followed while it stays in `top`: what it leads to
    /// outside did not come with the repository.
    fn search(&mut self, directory: &Path, top: &Path, loaded: &BTreeSet<&str>) -> Result<()> {
        let mut known = BTreeSet::from([directory.to_path_buf()]);
        let mut waiting = vec![directory.to_path_buf()];
        while let Some(directory) = waiting.pop() {
            for entry in entries(&directory)? {
                if !entry.is_dir() || entry.file_name().is_some_and(|name| name == ".git") {
                    continue;
                }
                let entry = canonical(&entry).map_err(UzeError::read(&entry))?;
                if !is_within(&entry, top)
                    || self.ignored.contains(&entry)
                    || !known.insert(entry.clone())
                {
                    continue;
                }
                if known.len() > MOST_DIRECTORIES {
                    return Err(DotsError::UnreadableConfiguration { path: entry });
                }
                for relative in loaded {
                    self.collect(&entry.join(relative))?;
                }
                waiting.push(entry);
            }
        }
        Ok(())
    }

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
        let loaded = Loaded {
            here: BTreeSet::from([".vendor/settings.json", ".vendor/skills", ".tools.json"]),
            below: BTreeSet::from([".vendor/skills"]),
        };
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
    fn what_a_harness_loads_on_the_way_down_is_found_from_above() {
        let scratch = TempDir::new("dots-carried-below");
        let acme = acme(&scratch);
        let root = acme.root().to_path_buf();
        write(root.join("rules/deep/.vendor/skills/a/SKILL.md"), "a");
        write(root.join("rules/deep/.vendor/settings.json"), "{}");
        write(root.join("mine/.vendor/skills/b/SKILL.md"), "b");
        let b = "mine/.vendor/skills/b/SKILL.md";
        let a = "rules/deep/.vendor/skills/a/SKILL.md";
        assert_eq!(names(&acme, &root), [b, a]);
        assert_eq!(names(&acme, &root.join("rules")), [a]);

        write(root.join(".git/info/exclude"), "mine/\n");
        assert_eq!(names(&acme, &root), [a]);
    }

    #[test]
    fn only_a_rule_of_the_persons_own_leaves_a_file_out() {
        let scratch = TempDir::new("dots-carried-ignored");
        let acme = acme(&scratch);
        write(acme.root().join(".tools.json"), "{}");
        write(acme.root().join(".gitignore"), ".tools.json\n");
        assert_eq!(names(&acme, acme.root()), [".tools.json"]);

        let git = |args: &[&str]| isolated_git_in(acme.root(), args);
        let mine = scratch.join("mine");
        write(mine.clone(), ".tools.json\n");
        git(&["config", "core.excludesFile", mine.to_str().unwrap()]);
        assert!(names(&acme, acme.root()).is_empty());
        git(&["config", "core.excludesFile", ""]);
        assert_eq!(names(&acme, acme.root()), [".tools.json"]);

        write(
            acme.root().join(".git/info/exclude"),
            ".tools.json\nmodules/\n",
        );
        for module in 0..=MOST_FILES {
            write(
                acme.root().join(format!(".vendor/skills/modules/{module}")),
                "",
            );
        }
        assert!(names(&acme, acme.root()).is_empty());
        git(&["add", "-f", ".tools.json"]);
        assert_eq!(names(&acme, acme.root()), [".tools.json"]);
    }

    #[test]
    fn the_rules_a_person_keeps_for_every_repository_are_where_git_looks_for_them() {
        let scratch = TempDir::new("dots-carried-everywhere");
        let acme = acme(&scratch);
        // A name no test beside this one uses, since the environment is theirs too.
        let everywhere = ".vendor/skills/everywhere";
        write(acme.root().join(everywhere), "");
        let mut environment = uze_testkit::env::scope();
        environment
            .home(scratch.join("home"))
            .set("GIT_CONFIG_GLOBAL", "/dev/null")
            .set("GIT_CONFIG_NOSYSTEM", "1")
            .remove("XDG_CONFIG_HOME");
        assert_eq!(names(&acme, acme.root()), [everywhere]);
        write(scratch.join("home/.config/git/ignore"), "everywhere\n");
        assert!(names(&acme, acme.root()).is_empty());
        environment.set("XDG_CONFIG_HOME", scratch.join("elsewhere"));
        assert_eq!(names(&acme, acme.root()), [everywhere]);
        write(scratch.join("elsewhere/git/ignore"), "everywhere\n");
        assert!(names(&acme, acme.root()).is_empty());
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
        let loaded = Loaded {
            here: BTreeSet::from([".vendor/skills"]),
            below: BTreeSet::new(),
        };
        assert!(acme.carried(acme.root(), &loaded).is_err());
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_link_on_the_way_down_is_followed_while_it_stays_in_the_repository() {
        use std::os::unix::fs::symlink;
        let scratch = TempDir::new("dots-carried-link-below");
        let acme = acme(&scratch);
        let root = acme.root().to_path_buf();
        write(root.join("other/.vendor/skills/a/SKILL.md"), "a");
        write(scratch.join("outside/.vendor/skills/b/SKILL.md"), "b");
        let rules = root.join("rules");
        symlink("../other", rules.join("other")).unwrap();
        symlink(scratch.join("outside"), rules.join("outside")).unwrap();
        symlink(".", rules.join("again")).unwrap();
        assert_eq!(names(&acme, &rules), ["other/.vendor/skills/a/SKILL.md"]);
    }
}
