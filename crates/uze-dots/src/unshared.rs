//! What of a solution only this machine has.

use std::{
    fs,
    path::{Path, PathBuf},
};

use uze_core::{
    UzeError,
    path::{canonical, is_within, resolved, same_path},
};

use crate::{
    DotsError, MainClone, Result, Solution,
    shelf::{entries, git},
};

/// What of a solution its team does not have yet, in its repository and in
/// every submodule checked out there.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Unshared {
    /// A file changed, added or taken out and not committed, here or in any
    /// worktree.
    pub uncommitted: bool,
    /// Commits no remote is known to hold, on any branch, tag or in the stash.
    /// A tag may name one its remote has on no branch: Git does not say where
    /// a tag came from, so it counts.
    pub unpushed: usize,
    /// Files Git was told to ignore, so nothing but a person can say whether
    /// they matter.
    pub ignored: Vec<PathBuf>,
}

/// A working tree of a repository, and the commit it is at.
struct Worktree {
    path: PathBuf,
    head: Option<String>,
}

impl Solution {
    /// Reads what Git knows here, and asks no remote. A repository in the
    /// directory `leaving` shares nothing: that directory is UZE's home, and
    /// what is asked is what would be left without it.
    pub fn unshared(&self, leaving: &Path) -> Result<Unshared> {
        if MainClone::at(self.root()).is_none() {
            return Err(DotsError::NotARepository {
                solution: self.root().to_path_buf(),
            });
        }
        let leaving = resolved(leaving).map_err(UzeError::read(leaving))?;
        let mut unshared = Unshared::default();
        unshared.add(self.root(), &leaving)?;
        Ok(unshared)
    }
}

impl Unshared {
    /// Adds what the repository checked out at `root` holds, and its
    /// submodules. Whatever does not answer is an error, never nothing.
    fn add(&mut self, root: &Path, leaving: &Path) -> Result<()> {
        let worktrees = worktrees(root)?;
        let mut submodules = Vec::new();
        for worktree in worktrees.iter().filter(|held| held.path.is_dir()) {
            answers_for_itself(&worktree.path)?;
            self.add_status(&worktree.path, &worktrees)?;
            submodules.extend(self.add_index(&worktree.path)?);
        }
        self.unpushed += unpushed(root, &worktrees, leaving)?;
        nothing_left_behind(root, &submodules)?;
        for submodule in submodules {
            self.add(&submodule, leaving)?;
        }
        Ok(())
    }

    fn add_status(&mut self, worktree: &Path, worktrees: &[Worktree]) -> Result<()> {
        // A submodule's own files are asked of the submodule. That it is at
        // another commit is said here, whatever it was configured to hide.
        let status = git(
            worktree,
            &[
                "status",
                "--porcelain",
                "-z",
                "--untracked-files=normal",
                "--ignored=matching",
                "--ignore-submodules=dirty",
            ],
        )?;
        for entry in status.split('\0').filter(|entry| !entry.is_empty()) {
            match entry.strip_prefix("!! ") {
                None => self.uncommitted = true,
                Some(ignored) => self
                    .ignored
                    .extend(beside(&worktree.join(ignored), worktrees)?),
            }
        }
        Ok(())
    }

    /// Reads what `git status` passes over: the files Git was told not to
    /// look at, and the submodules, whose directories are answered.
    fn add_index(&mut self, worktree: &Path) -> Result<Vec<PathBuf>> {
        let listed = git(worktree, &["ls-files", "-v", "-s", "-z"])?;
        let mut submodules = Vec::new();
        let mut unwatched = Vec::new();
        for entry in listed.split('\0').filter_map(Indexed::read) {
            if !entry.is_submodule && !entry.is_unwatched {
                continue;
            }
            if entry.path.contains(char::REPLACEMENT_CHARACTER) {
                return Err(DotsError::unanswered(
                    worktree,
                    "a path in it is not UTF-8 text",
                ));
            }
            let at = worktree.join(entry.path);
            if !entry.is_submodule {
                unwatched.push(entry);
            } else if at.join(".git").symlink_metadata().is_ok() {
                submodules.push(at);
            } else if at.is_dir() && !entries(&at)?.is_empty() {
                self.uncommitted = true;
            }
        }
        self.uncommitted = self.uncommitted || any_edited(worktree, &unwatched)?;
        Ok(submodules)
    }
}

/// An entry of the index, as `git ls-files -v -s` prints it.
struct Indexed<'a> {
    object: &'a str,
    path: &'a str,
    is_submodule: bool,
    /// Marked `skip-worktree`, as a sparse checkout does, or
    /// `assume-unchanged`.
    is_unwatched: bool,
}

impl<'a> Indexed<'a> {
    fn read(line: &'a str) -> Option<Self> {
        let (described, path) = line.split_once('\t')?;
        let mut words = described.split(' ');
        let (tag, mode, object) = (words.next()?, words.next()?, words.next()?);
        Some(Self {
            object,
            path,
            is_submodule: mode == "160000",
            is_unwatched: tag == "S" || tag.bytes().all(|letter| letter.is_ascii_lowercase()),
        })
    }
}

/// Whether any of `unwatched` is there and is not what the index holds. A
/// sparse checkout keeps most of them off the disk.
fn any_edited(worktree: &Path, unwatched: &[Indexed<'_>]) -> Result<bool> {
    /// What fits the command line of every platform.
    const AT_ONCE: usize = 64;
    let mut files = Vec::new();
    for entry in unwatched {
        let at = worktree.join(entry.path);
        let Ok(metadata) = at.symlink_metadata() else {
            continue;
        };
        if metadata.is_symlink() {
            let leads = fs::read_link(&at).map_err(UzeError::read(&at))?;
            if git(worktree, &["cat-file", "-p", entry.object])? != leads.to_string_lossy() {
                return Ok(true);
            }
        } else if metadata.is_file() {
            files.push(entry);
        } else {
            return Ok(true);
        }
    }
    for some in files.chunks(AT_ONCE) {
        let mut args = vec!["hash-object", "--"];
        args.extend(some.iter().map(|entry| entry.path));
        let hashed = git(worktree, &args)?;
        if !hashed.lines().eq(some.iter().map(|entry| entry.object)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// That Git answers for `worktree` itself. Where it cannot read the
/// repository it would answer for one around it.
fn answers_for_itself(worktree: &Path) -> Result<()> {
    let top = uze_git::repository::root(worktree)
        .map_err(|reason| DotsError::unanswered(worktree, reason))?;
    let here = canonical(worktree).map_err(UzeError::read(worktree))?;
    if canonical(&top).is_ok_and(|top| same_path(&top, &here)) {
        return Ok(());
    }
    Err(DotsError::unanswered(
        worktree,
        "its own repository does not answer",
    ))
}

fn unpushed(root: &Path, worktrees: &[Worktree], leaving: &Path) -> Result<usize> {
    // `--all` is every branch, every tag and the stash, and each worktree may
    // be at none of them.
    let mut counted = vec!["rev-list", "--count", "--all"];
    counted.extend(
        worktrees
            .iter()
            .filter_map(|worktree| worktree.head.as_deref()),
    );
    counted.push("--not");
    let staying = remotes_staying(root, leaving)?;
    counted.extend(staying.iter().map(String::as_str));
    git(root, &counted)?
        .trim()
        .parse()
        .map_err(|_| DotsError::unanswered(root, "it did not count the commits"))
}

/// Each remote that is there once `leaving` is gone, as `rev-list` takes it.
/// One pushed to there is not, wherever it is fetched from.
fn remotes_staying(root: &Path, leaving: &Path) -> Result<Vec<String>> {
    let mut staying = Vec::new();
    for remote in git(root, &["remote"])?.lines() {
        let fetched = git(root, &["remote", "get-url", "--all", "--", remote])?;
        let pushed = git(
            root,
            &["remote", "get-url", "--push", "--all", "--", remote],
        )?;
        let leaves = fetched
            .lines()
            .chain(pushed.lines())
            .filter_map(local)
            .any(|path| {
                // An escape in the address, or a path that does not resolve, is
                // not known to stay.
                path.contains('%')
                    || resolved(&root.join(path)).map_or(true, |path| is_within(&path, leaving))
            });
        if !leaves {
            staying.push(format!("--remotes={remote}"));
        }
    }
    Ok(staying)
}

/// The path `address` names on this machine, or `None` for one reached over
/// a network: a host is told from a path as Git tells them, by a colon ahead
/// of any slash.
fn local(address: &str) -> Option<&str> {
    if let Some(named) = address.strip_prefix("file://") {
        let path = &named[named.find('/')?..];
        // `file:///C:/dots` is `C:/dots`.
        let drive = path.strip_prefix('/');
        return drive
            .filter(|drive| Path::new(drive).is_absolute())
            .or(Some(path));
    }
    let host = address
        .split(['/', '\\'])
        .next()
        .is_some_and(|first| first.contains(':'));
    (!host || Path::new(address).is_absolute()).then_some(address)
}

/// That no repository of a submodule is kept in the one at `root` besides
/// those of `submodules`. Git keeps it when the submodule is taken out, and
/// with no working tree nobody can say what of it matters.
fn nothing_left_behind(root: &Path, submodules: &[PathBuf]) -> Result<()> {
    let shared = common_dir(root)?;
    let known = submodules
        .iter()
        .map(|submodule| common_dir(submodule))
        .collect::<Result<Vec<_>>>()?;
    let mut kept = vec![shared.join("modules")];
    kept.extend(
        entries(&shared.join("worktrees"))?
            .iter()
            .map(|worktree| worktree.join("modules")),
    );
    while let Some(directory) = kept.pop() {
        if known.iter().any(|known| same_path(known, &directory)) {
            continue;
        }
        let held = entries(&directory)?;
        // A name with a slash is a directory of directories. A repository
        // holds files of its own.
        if held
            .iter()
            .any(|entry| entry.is_symlink() || !entry.is_dir())
        {
            return Err(DotsError::LeftBehind { directory });
        }
        kept.extend(held);
    }
    Ok(())
}

fn common_dir(root: &Path) -> Result<PathBuf> {
    let found = uze_git::repository::common_dir(root)
        .map_err(|reason| DotsError::unanswered(root, reason))?;
    canonical(&found).map_err(|error| UzeError::read(&found)(error).into())
}

/// Every working tree of the repository at `root`, that one first.
fn worktrees(root: &Path) -> Result<Vec<Worktree>> {
    let listed = git(root, &["worktree", "list", "--porcelain", "-z"])?;
    let mut found: Vec<Worktree> = listed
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
        .collect();
    // For a submodule Git lists first where the repository is kept, and not
    // where it is checked out.
    match found.first_mut() {
        Some(main) => main.path = root.to_path_buf(),
        None => return Err(DotsError::unanswered(root, "it listed no working tree")),
    }
    Ok(found)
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

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in, publish_to_origin},
        temp::TempDir,
    };

    /// Asked as a home that holds nothing of it goes away.
    fn unshared(solution: &Solution) -> Result<Unshared> {
        solution.unshared(&solution.root().join("none"))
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
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());

        fs::write(acme.root().join("new"), "").unwrap();
        // The operator's choice of what `git status` shows hides nothing here.
        git(&["config", "status.showUntrackedFiles", "no"]);
        let uncommitted = Unshared {
            uncommitted: true,
            ..Unshared::default()
        };
        assert_eq!(unshared(&acme).unwrap(), uncommitted);

        git(&["stash", "-q", "-u"]);
        assert!(unshared(&acme).unwrap().unpushed > 0);
        git(&["stash", "drop", "-q"]);

        git(&["switch", "-q", "-c", "aside"]);
        git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        git(&["switch", "-q", "-"]);
        assert_eq!(unshared(&acme).unwrap(), unpushed(1));
        git(&["tag", "kept", "aside"]);
        git(&["branch", "-q", "-D", "aside"]);
        assert_eq!(unshared(&acme).unwrap(), unpushed(1));
        git(&["switch", "-q", "--detach", "kept"]);
        assert_eq!(unshared(&acme).unwrap(), unpushed(1));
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
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());
        let one = acme.root().join(".worktrees/one");
        assert_eq!(
            Solution::holding(&scratch.join("dots"), &one).unwrap(),
            Some(acme.clone())
        );

        isolated_git_in(&one, &["commit", "-q", "--allow-empty", "-m", "x"]);
        assert_eq!(unshared(&acme).unwrap().unpushed, 1);
        fs::write(one.join("new"), "").unwrap();
        assert!(unshared(&acme).unwrap().uncommitted);
    }

    #[test]
    fn what_git_ignores_is_named() {
        let scratch = TempDir::new("dots-ignored");
        let acme = published(&scratch);
        fs::write(acme.root().join(".git/info/exclude"), ".env\n").unwrap();
        fs::write(acme.root().join(".env"), "TOKEN=1").unwrap();
        let root = canonical(acme.root()).unwrap();
        assert_eq!(unshared(&acme).unwrap().ignored, [root.join(".env")]);
    }

    #[test]
    fn a_repository_with_no_remote_has_shared_nothing() {
        let scratch = TempDir::new("dots-no-origin");
        let acme = published(&scratch);
        isolated_git_in(acme.root(), &["remote", "remove", "origin"]);
        assert_eq!(unshared(&acme).unwrap().unpushed, 1);
    }

    #[test]
    fn a_repository_around_the_home_does_not_answer_for_a_solution() {
        let scratch = TempDir::new("dots-around");
        isolated_git_in(scratch.path(), &["init", "-q", "."]);
        let acme = Solution::new(&scratch.join("dots"), "acme".parse().unwrap());
        fs::create_dir_all(acme.root()).unwrap();
        assert!(matches!(
            unshared(&acme),
            Err(DotsError::NotARepository { .. })
        ));
    }

    /// A repository of its own, all of it pushed, as the submodule `name` of
    /// the one at `of`.
    fn submodule(scratch: &TempDir, of: &Path, name: &str) -> PathBuf {
        let from = scratch.join("from").join(name);
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("kept"), "").unwrap();
        commit_everything_in(&from);
        isolated_git_in(&from, &["config", "receive.denyCurrentBranch", "ignore"]);
        let from = from.to_str().unwrap();
        let local = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
        isolated_git_in(of, &[&local[..], &["add", from, name]].concat());
        isolated_git_in(of, &["commit", "-q", "-m", name]);
        isolated_git_in(of, &["push", "-q", "origin", "HEAD"]);
        of.join(name)
    }

    #[test]
    fn what_a_submodule_holds_is_said_at_any_depth() {
        let scratch = TempDir::new("dots-submodule");
        let acme = published(&scratch);
        let rules = submodule(&scratch, acme.root(), "team/rules");
        let deep = submodule(&scratch, &rules, "deep");
        commit_everything_in(acme.root());
        isolated_git_in(acme.root(), &["push", "-q", "origin", "HEAD"]);
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());

        for at in [&rules, &deep] {
            fs::write(at.join("kept"), "edited").unwrap();
            assert!(unshared(&acme).unwrap().uncommitted, "{}", at.display());
            isolated_git_in(at, &["stash", "-q"]);
            assert!(unshared(&acme).unwrap().unpushed > 0, "{}", at.display());
            isolated_git_in(at, &["stash", "drop", "-q"]);
            assert_eq!(unshared(&acme).unwrap(), Unshared::default());

            let exclude = isolated_git_in(at, &["rev-parse", "--git-path", "info/exclude"]);
            fs::create_dir_all(at.join(&exclude).parent().unwrap()).unwrap();
            fs::write(at.join(&exclude), ".env\n").unwrap();
            fs::write(at.join(".env"), "TOKEN=1").unwrap();
            assert!(unshared(&acme).unwrap().ignored[0].ends_with(".env"));
            fs::remove_file(at.join(".env")).unwrap();
        }
    }

    #[test]
    fn a_submodule_nobody_initialized_holds_nothing() {
        let scratch = TempDir::new("dots-submodule-absent");
        let acme = published(&scratch);
        let rules = submodule(&scratch, acme.root(), "rules");
        fs::remove_dir_all(&rules).unwrap();
        fs::remove_dir_all(acme.root().join(".git/modules")).unwrap();
        fs::create_dir(&rules).unwrap();
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());

        fs::write(rules.join("mine"), "").unwrap();
        assert!(unshared(&acme).unwrap().uncommitted);
    }

    #[test]
    fn what_cannot_be_read_of_a_submodule_or_a_worktree_is_an_error() {
        let scratch = TempDir::new("dots-submodule-broken");
        let acme = published(&scratch);
        let rules = submodule(&scratch, acme.root(), "rules");
        fs::write(rules.join(".git"), "gitdir: nowhere\n").unwrap();
        assert!(unshared(&acme).is_err());

        let scratch = TempDir::new("dots-worktree-broken");
        let acme = published(&scratch);
        fs::write(acme.root().join(".git/info/exclude"), "one/\n").unwrap();
        isolated_git_in(acme.root(), &["worktree", "add", "-q", "--detach", "one"]);
        fs::remove_file(acme.root().join("one/.git")).unwrap();
        assert!(unshared(&acme).is_err());
    }

    #[test]
    fn a_repository_a_removed_submodule_left_is_unknown() {
        let scratch = TempDir::new("dots-submodule-left");
        let acme = published(&scratch);
        submodule(&scratch, acme.root(), "team/rules");
        let git = |args: &[&str]| isolated_git_in(acme.root(), args);
        git(&["rm", "-q", "team/rules"]);
        git(&["commit", "-q", "-m", "x"]);
        git(&["push", "-q", "origin", "HEAD"]);
        let left = acme.root().join(".git/modules/team/rules");
        assert!(matches!(
            unshared(&acme),
            Err(DotsError::LeftBehind { directory }) if same_path(&directory, &left)
        ));
        fs::remove_dir_all(left).unwrap();
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());
    }

    #[test]
    fn what_was_pushed_only_inside_the_home_leaves_with_it() {
        let scratch = TempDir::new("dots-pushed-inside");
        let acme = published(&scratch);
        let git = |args: &[&str]| isolated_git_in(acme.root(), args);
        let origin = scratch.join("dots/origin.git");
        let held = || acme.unshared(&scratch.join("dots")).unwrap().unpushed;
        let file = format!("file://{}", uze_core::path::portable(&origin));
        for inside in [origin.to_str().unwrap(), "../origin.git", &file] {
            git(&["remote", "set-url", "origin", inside]);
            assert_eq!(held(), 1, "{inside}");
        }
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());

        for outside in [
            "git@example.com:acme/dots.git",
            "https://example.com/acme/dots.git",
            "/elsewhere/dots.git",
        ] {
            git(&["remote", "set-url", "origin", outside]);
            assert_eq!(held(), 0, "{outside}");
        }
        git(&["remote", "set-url", "--push", "origin", "../origin.git"]);
        assert_eq!(held(), 1, "pushed inside, fetched from outside");
    }

    #[test]
    fn an_edit_git_was_told_not_to_look_at_is_a_change() {
        for flag in ["--skip-worktree", "--assume-unchanged"] {
            let scratch = TempDir::new("dots-flagged");
            let acme = published(&scratch);
            isolated_git_in(acme.root(), &["update-index", flag, "dots.yaml"]);
            assert_eq!(unshared(&acme).unwrap(), Unshared::default());
            fs::write(acme.file(), "edited").unwrap();
            assert!(unshared(&acme).unwrap().uncommitted, "{flag}");
            // As a sparse checkout leaves it.
            fs::remove_file(acme.file()).unwrap();
            assert_eq!(unshared(&acme).unwrap(), Unshared::default());
        }
    }

    // A symbolic link, which Windows lets an ordinary account make only in
    // developer mode.
    #[cfg(unix)]
    #[test]
    fn a_link_git_was_told_not_to_look_at_is_compared_by_where_it_leads() {
        use std::os::unix::fs::symlink;
        let scratch = TempDir::new("dots-flagged-link");
        let acme = published(&scratch);
        let link = acme.root().join("link");
        symlink("dots.yaml", &link).unwrap();
        commit_everything_in(acme.root());
        isolated_git_in(acme.root(), &["push", "-q", "origin", "HEAD"]);
        isolated_git_in(acme.root(), &["update-index", "--skip-worktree", "link"]);
        assert_eq!(unshared(&acme).unwrap(), Unshared::default());
        fs::remove_file(&link).unwrap();
        symlink("elsewhere", &link).unwrap();
        assert!(unshared(&acme).unwrap().uncommitted);
    }
}
