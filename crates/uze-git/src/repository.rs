//! The three questions about a repository whose answer cannot change while
//! the path asked about is still there.
//!
//! Each is a `git rev-parse`, each costs a process, and each is asked on a
//! timer rather than once: the workspace client resolves a checkout's root
//! on every badge refresh, and every Git write resolves the common
//! directory to find the write lock. Over one run of the gate journeys the
//! first two were 890 of 3484 Git invocations — a quarter of them — for two
//! answers that never differed.
//!
//! Remembered per path asked, and only when Git answered. A failure is
//! never remembered: a directory that is not a repository yet is exactly
//! the thing `uze setup` and `git init` turn into one, and a remembered
//! "no" would outlive the truth. An answer is kept with the `.git` Git
//! found it by, and stands only while that is still the first one at or
//! above the path and leads to the same Git directory: a repository made
//! inside another, or taken away, and a path another repository's worktree
//! now stands at, are asked about again. An answer that is not about that
//! `.git` (Git does not take a half-made one for a repository, and answers
//! the one around it) is not kept. Looking costs a few `stat`s, a
//! worktree's one-line file, and no process.
//!
//! A path's own Git directory asks one thing more: a moved worktree keeps
//! the administrative directory it was first given, so a remembered one is
//! checked against the worktree it serves now before it is answered.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

/// Which of the stable answers is wanted. Part of the key, so one memo
/// serves them all without any shadowing another.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Question {
    /// `rev-parse --show-toplevel`.
    Root,
    /// `rev-parse --path-format=absolute --git-common-dir`.
    CommonDir,
    /// `rev-parse --absolute-git-dir`.
    GitDir,
}

/// What Git answered, and the `.git` it was found by.
#[derive(Clone)]
struct Remembered {
    answer: PathBuf,
    by: Marker,
}

/// The `.git` a path's repository is found by.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Marker {
    /// The directory holding it, canonical.
    at: PathBuf,
    leads_to: LeadsTo,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum LeadsTo {
    /// A repository's own directory, canonical.
    Directory(PathBuf),
    /// A linked worktree's file, by what it says.
    File(String),
}

impl Marker {
    /// Whether `answer` is about the repository this one marks, rather than
    /// one around it that Git answered for want of taking this for one.
    fn is_what_answered(&self, question: Question, answer: &Path) -> bool {
        let about = match (question, &self.leads_to) {
            (Question::Root, _) => &self.at,
            (_, LeadsTo::Directory(git_dir)) => git_dir,
            (_, LeadsTo::File(_)) => return true,
        };
        uze_platform::path::canonical(answer).is_ok_and(|answer| answer == *about)
    }
}

type Memo = Mutex<HashMap<(Question, PathBuf), Remembered>>;

fn remembered() -> &'static Memo {
    static MEMO: OnceLock<Memo> = OnceLock::new();
    MEMO.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The working tree `cwd` sits in — `git rev-parse --show-toplevel`.
///
/// Doubles as "is this inside a repository at all": Git's own message on
/// stderr comes back as the error, which is what callers show.
pub fn root(cwd: &Path) -> Result<PathBuf, String> {
    answer(Question::Root, cwd, &["rev-parse", "--show-toplevel"])
}

/// The repository's common directory, absolute — `<primary>/.git` for a
/// linked worktree as much as for the checkout that owns it, which is what
/// makes it the stable identity of "which repository is this".
pub fn common_dir(cwd: &Path) -> Result<PathBuf, String> {
    answer(
        Question::CommonDir,
        cwd,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
}

/// The checkout's own Git directory, absolute — `<primary>/.git` for the
/// primary, `<primary>/.git/worktrees/<name>` for a linked worktree: where
/// its index, its `HEAD` and any operation Git paused in it live.
pub fn git_dir(cwd: &Path) -> Result<PathBuf, String> {
    answer(Question::GitDir, cwd, &["rev-parse", "--absolute-git-dir"])
}

fn answer(question: Question, cwd: &Path, args: &[&str]) -> Result<PathBuf, String> {
    let key = (question, cwd.to_path_buf());
    let found_by = nearest_marker(cwd);
    let known = remembered()
        .lock()
        .ok()
        .and_then(|memo| memo.get(&key).cloned());
    if let Some(known) = known
        && found_by.as_ref() == Some(&known.by)
        && (question != Question::GitDir || still_serves(&known.answer, cwd))
    {
        return Ok(known.answer);
    }
    let stdout = crate::read(cwd, args)
        .map_err(|error| error.to_string())?
        .successful()?;
    let resolved = crate::native_path(stdout.trim());
    if resolved.as_os_str().is_empty() {
        return Err(format!("git {} answered with nothing", args.join(" ")));
    }
    if let Some(by) = found_by.filter(|marker| marker.is_what_answered(question, &resolved))
        && let Ok(mut memo) = remembered().lock()
    {
        memo.insert(
            key,
            Remembered {
                answer: resolved.clone(),
                by,
            },
        );
    }
    Ok(resolved)
}

/// The nearest `.git` at or above `cwd` that marks a repository: the file a
/// linked worktree has, or a directory with a `HEAD`.
fn nearest_marker(cwd: &Path) -> Option<Marker> {
    let cwd = uze_platform::path::canonical(cwd).ok()?;
    cwd.ancestors().find_map(|directory| {
        let marker = directory.join(".git");
        let leads_to = if marker.is_file() {
            LeadsTo::File(std::fs::read_to_string(&marker).ok()?)
        } else if marker.join("HEAD").is_file() {
            LeadsTo::Directory(uze_platform::path::canonical(&marker).ok()?)
        } else {
            return None;
        };
        Some(Marker {
            at: directory.to_path_buf(),
            leads_to,
        })
    })
}

/// Whether a remembered Git directory still belongs to the checkout `cwd`
/// is in. A linked worktree's administrative directory keeps its first name
/// when the worktree moves, and another worktree can move onto the path it
/// left, possibly in another process; its `gitdir` file names the worktree
/// it serves now, and reading it costs no process. A repository's own
/// `.git` has no such file and never moves.
fn still_serves(git_dir: &Path, cwd: &Path) -> bool {
    if !git_dir.is_dir() {
        return false;
    }
    let named = match std::fs::read_to_string(git_dir.join("gitdir")) {
        Ok(named) => named,
        Err(error) => return error.kind() == std::io::ErrorKind::NotFound,
    };
    // Absolute, or relative to the administrative directory under
    // `worktree.useRelativePaths`.
    let dot_git = git_dir.join(crate::native_path(named.trim()));
    let Some(worktree) = dot_git.parent() else {
        return false;
    };
    match (
        uze_platform::path::canonical(worktree),
        uze_platform::path::canonical(cwd),
    ) {
        (Ok(worktree), Ok(cwd)) => uze_platform::path::is_within(&cwd, &worktree),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The memo must not turn "not a repository" into a standing answer:
    /// a directory becoming a repository is an ordinary event here (`uze
    /// setup` in a fresh project, a journey's world being built), and a
    /// remembered failure would outlive the truth by the life of the
    /// process.
    #[test]
    fn a_directory_that_becomes_a_repository_is_seen_as_one() {
        let scratch = uze_testkit::temp::TempDir::new("git-memo-negative");
        let path = scratch.path().join("not-yet");
        std::fs::create_dir_all(&path).unwrap();

        assert!(
            root(&path).is_err(),
            "a plain directory is not inside a repository"
        );

        crate::write(&path, &["init", "-q"])
            .expect("git init runs")
            .successful()
            .expect("git init succeeds");

        assert_eq!(
            root(&path).ok().map(|found| found.canonicalize().unwrap()),
            Some(path.canonicalize().unwrap()),
            "the same path, asked again after `git init`, is its own root"
        );
    }

    /// A folder of one repository that becomes a repository of its own, and
    /// stops being one, is answered for what it is each time.
    #[test]
    fn a_repository_made_inside_another_is_its_own_root_until_it_is_gone() {
        let outer = uze_testkit::git::Repository::new("git-memo-nested");
        let canonical = |path: &Path| path.canonicalize().unwrap();
        let notes = outer.root().join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        let answers = || {
            (
                canonical(&root(&notes).unwrap()),
                canonical(&common_dir(&notes).unwrap()),
            )
        };
        let of_the_outer = (
            canonical(outer.root()),
            canonical(&outer.root().join(".git")),
        );
        assert_eq!(answers(), of_the_outer);

        uze_testkit::git::isolated_git_in(&notes, &["init", "-q"]);
        assert_eq!(
            answers(),
            (canonical(&notes), canonical(&notes.join(".git")))
        );

        std::fs::remove_dir_all(notes.join(".git")).unwrap();
        assert_eq!(answers(), of_the_outer);
    }

    /// A path answers with the repository whose checkout is there now: a
    /// worktree of another one put in its place, or one put where a
    /// repository of its own stood.
    #[test]
    fn a_path_given_to_another_repository_answers_with_that_one() {
        let scratch = uze_testkit::temp::TempDir::new("git-memo-other-repository");
        let slot = scratch.path().join("slot");
        let canonical = |path: &Path| path.canonicalize().unwrap();
        let git = uze_testkit::git::isolated_git_in;
        let [first, second] = ["first", "second"].map(|name| {
            let repository = scratch.path().join(name);
            std::fs::create_dir_all(&repository).unwrap();
            std::fs::write(repository.join("f.txt"), "one\n").unwrap();
            uze_testkit::git::commit_everything_in(&repository);
            repository
        });
        let at = slot.to_str().unwrap();
        for repository in [&first, &second, &first] {
            git(repository, &["worktree", "add", "-q", "--detach", at]);
            assert_eq!(
                canonical(&common_dir(&slot).unwrap()),
                canonical(&repository.join(".git"))
            );
            git(repository, &["worktree", "remove", "--force", at]);
        }
        std::fs::create_dir_all(&slot).unwrap();
        uze_testkit::git::isolated_git_in(&slot, &["init", "-q"]);
        assert_eq!(
            canonical(&common_dir(&slot).unwrap()),
            canonical(&slot.join(".git"))
        );
        std::fs::remove_dir_all(&slot).unwrap();
        git(&second, &["worktree", "add", "-q", "--detach", at]);
        assert_eq!(
            canonical(&common_dir(&slot).unwrap()),
            canonical(&second.join(".git"))
        );
    }

    /// A `.git` Git does not take for a repository yet has it answer the
    /// one around, and that answer does not outlive the repository's making.
    #[test]
    fn an_answer_given_while_a_repository_is_being_made_is_not_kept() {
        let outer = uze_testkit::git::Repository::new("git-memo-halfway");
        let notes = outer.root().join("notes");
        std::fs::create_dir_all(notes.join(".git")).unwrap();
        std::fs::write(notes.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let canonical = |path: PathBuf| path.canonicalize().unwrap();
        let answers = || [root, common_dir, git_dir].map(|ask| canonical(ask(&notes).unwrap()));
        let whole = canonical(outer.root().to_path_buf());
        assert_eq!(
            answers(),
            [whole.clone(), whole.join(".git"), whole.join(".git")]
        );

        uze_testkit::git::isolated_git_in(&notes, &["init", "-q"]);
        let made = canonical(notes.clone());
        assert_eq!(
            answers(),
            [made.clone(), made.join(".git"), made.join(".git")]
        );
    }

    /// The answer is the same one Git gives, and asking twice does not
    /// change it — the property the memo exists to exploit.
    #[test]
    fn the_remembered_answer_is_the_one_git_gave() {
        let repository = uze_testkit::git::Repository::new("git-memo-stable");
        let path = repository.root().to_path_buf();
        repository.commit_file("f.txt", "one\n");

        let first = root(&path).expect("a repository has a root");
        let again = root(&path).expect("and still has it");
        assert_eq!(first, again);
        assert_eq!(
            first.canonicalize().unwrap(),
            path.canonicalize().unwrap(),
            "the root of a checkout is the checkout"
        );

        let common = common_dir(&path).expect("a repository has a common directory");
        assert!(
            common.ends_with(".git"),
            "an ordinary checkout's common directory is its own .git: {}",
            common.display()
        );
        assert_eq!(common, common_dir(&path).unwrap());
    }

    /// Git renames a worktree's directory and keeps its administrative one,
    /// so after one worktree leaves a path and another moves onto it, the
    /// path's Git directory is the second worktree's: where its index, its
    /// `HEAD` and any operation paused in it live.
    #[test]
    fn a_path_another_worktree_moved_onto_answers_with_that_worktrees_git_dir() {
        let repository = uze_testkit::git::Repository::new("git-memo-moved");
        repository.commit_file("f.txt", "one\n");
        let [first, second, elsewhere] =
            ["first", "second", "elsewhere"].map(|name| repository.root().join(name));
        for (path, branch) in [(&first, "a"), (&second, "b")] {
            repository.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                path.to_str().unwrap(),
            ]);
        }
        let first_admin = git_dir(&first).unwrap();
        let second_admin = git_dir(&second).unwrap();
        assert_ne!(first_admin, second_admin);

        let path = |path: &Path| path.to_str().unwrap().to_owned();
        repository.git(&["worktree", "move", &path(&first), &path(&elsewhere)]);
        repository.git(&["worktree", "move", &path(&second), &path(&first)]);

        assert_eq!(git_dir(&first).unwrap(), second_admin);
        assert_eq!(git_dir(&elsewhere).unwrap(), first_admin);
        assert!(git_dir(&second).is_err(), "nothing stands at the path left");
    }
}
