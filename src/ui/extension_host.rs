//! What the workspace client grants an extension.
//!
//! An extension holds no machine access of its own (see
//! `uze_extensions::Host`): it names what it needs, and this decides
//! whether to oblige. Today it always obliges, in this process, so nothing
//! observable changes — the point is that the grant now has a single, named
//! place, which is where a real capability model would go if extensions
//! were ever authored elsewhere.
//!
//! Not only the client's, despite the name: `uze agent artifacts check`
//! runs the architect over the same project from the CLI, and an
//! extension asked to work outside the client is still an extension —
//! giving it a second grant would be two answers to "what can this reach"
//! for one piece of code.
//!
//! Most of it reads. Two methods write — the file explorer's save and
//! delete — and they are the reason this file is the one place to look
//! when the question is "what can an extension actually do to this
//! machine". Both are narrow on purpose: a write replaces a file that
//! already exists, and a delete removes a file and never a directory.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use uze_extensions::Unreadable;

/// How much of a file this host will hand an extension.
///
/// Generous for anything a person reads and small enough that the read
/// itself is never what they notice — see [`WorkspaceHost::read_file`]
/// for what the bound is protecting against.
const READABLE_FILE_LIMIT: u64 = 2 * 1024 * 1024;

/// The same cap for a file read as bytes to be decoded. Larger, because
/// an image is compressed and a screenshot is routinely past the text
/// cap; what it decodes to is shrunk to what a screen can show.
const READABLE_BYTES_LIMIT: u64 = 32 * 1024 * 1024;

/// What a file that cannot be shown as text is called, wherever the
/// reason is the filesystem's rather than ours. Said once so the surface
/// and this grant cannot describe the same state differently.
const UNREADABLE: &str = "not readable as text";

fn unreadable() -> Unreadable {
    Unreadable::Failed(UNREADABLE.to_owned())
}

/// Where this project declares its artifacts, read from its manifest.
///
/// Beside the grant rather than at either caller because
/// `uze_extensions::ArtifactSource` says whose answer it is:
/// the host's, since only the host may read the project's manifest. The
/// client asks it on a thread and the CLI's check asks it directly, and
/// neither should be able to answer it differently.
pub fn artifacts_declared_in(project: &Path) -> uze_extensions::ArtifactSource {
    use uze_extensions::ArtifactSource;
    match uze_application::project_artifacts(project) {
        uze_application::ProjectArtifacts::Undeclared => ArtifactSource::Undeclared,
        uze_application::ProjectArtifacts::Refused(reason) => ArtifactSource::Refused(reason),
        uze_application::ProjectArtifacts::Declared {
            directories,
            project,
        } => ArtifactSource::Directories {
            roots: directories
                .into_iter()
                .map(|directory| uze_extensions::ArtifactRoot {
                    path: directory.directory,
                    declared: directory.declared.display().to_string(),
                })
                .collect(),
            project,
        },
    }
}

/// The workspace client's grant. Zero-sized: the capabilities are the
/// host's own, not per-extension state.
pub struct WorkspaceHost;

impl uze_extensions::Host for WorkspaceHost {
    fn artifact_source(&self, project: &Path) -> uze_extensions::ArtifactSource {
        artifacts_declared_in(project)
    }

    /// Through `uze-git`'s read path, so an overlay refreshing every few
    /// seconds cannot contend with an agent writing in a sibling checkout.
    ///
    /// A `status` is shared (see [`shared_status`]): the badge and the
    /// code surface ask the same one on their own clocks, and on a large
    /// checkout each is a walk of the whole tree.
    fn git(&self, root: &Path, args: &[&str], answers: &[i32]) -> Result<String, String> {
        if let Some(reason) = uze_application::unanchored_checkout(root) {
            return Err(reason);
        }
        let run = || {
            uze_git::read(root, args)
                .map_err(|error| error.to_string())?
                .or_exit(answers)
        };
        match args.first() {
            Some(&"status") => shared_status(root, args, run),
            _ => run(),
        }
    }

    /// Remembered by `uze-git`: a quarter of the Git processes a session
    /// spawned were this one question, whose answer never differed.
    fn repository_root(&self, path: &Path) -> Result<PathBuf, String> {
        uze_git::repository::root(path)
    }

    /// Bounded, because the gesture behind it is a single click on a row
    /// in a tree. Everything downstream of the read keeps a copy —
    /// syntect's spans per line, then the buffer's own — so the file's
    /// size is paid three times over, and a checked-in fixture, a log or
    /// a minified bundle that is one enormous line is a multi-gigabyte
    /// allocation and a highlighting pass measured in minutes from a
    /// click nobody would expect to cost anything.
    ///
    /// Read through a `take` rather than checked with `metadata` first:
    /// what the cap has to bound is how much lands in memory, and a
    /// length read separately from the bytes is a different question.
    fn read_file(&self, path: &Path) -> Result<String, Unreadable> {
        use std::io::Read;

        let file = std::fs::File::open(path).map_err(|_| unreadable())?;
        let mut text = String::new();
        let read = file
            // One byte past the cap: a file exactly at it still opens,
            // and anything larger is known to be larger without reading
            // the rest of it.
            .take(READABLE_FILE_LIMIT + 1)
            .read_to_string(&mut text)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::InvalidData => Unreadable::NotText,
                _ => unreadable(),
            })?;
        if read as u64 > READABLE_FILE_LIMIT {
            return Err(Unreadable::Failed(format!(
                "too large to open here — over {} MiB",
                READABLE_FILE_LIMIT / (1024 * 1024)
            )));
        }
        Ok(text)
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, Unreadable> {
        use std::io::Read;

        let file = std::fs::File::open(path).map_err(|_| unreadable())?;
        let mut bytes = Vec::new();
        file.take(READABLE_BYTES_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| unreadable())?;
        if bytes.len() as u64 > READABLE_BYTES_LIMIT {
            return Err(Unreadable::Failed(format!(
                "too large to open here — over {} MiB",
                READABLE_BYTES_LIMIT / (1024 * 1024)
            )));
        }
        Ok(bytes)
    }

    /// Directories first, then files, each half by name — the order the
    /// contract promises, resolved here rather than in the extension
    /// because `read_dir` answers in whatever order the filesystem
    /// happens to hold, and a tree that reorders itself between two
    /// listings of the same directory is a tree nobody can click in.
    fn list_dir(&self, path: &Path) -> Result<Vec<uze_extensions::DirEntry>, String> {
        let mut entries: Vec<uze_extensions::DirEntry> = std::fs::read_dir(path)
            .map_err(|error| error.to_string())?
            .filter_map(Result::ok)
            .map(|entry| uze_extensions::DirEntry {
                // `file_type` rather than a follow: a symlink to a
                // directory is still browsable, and one that dangles is
                // reported as the file it is not rather than as an error
                // that takes the whole listing with it.
                directory: entry.file_type().is_ok_and(|kind| kind.is_dir()),
                name: entry.file_name().to_string_lossy().into_owned(),
            })
            .collect();
        entries.sort();
        Ok(entries)
    }

    /// Refuses a path that is not already a file, so "save" can only ever
    /// mean "save this file" — never "create whatever this string names".
    ///
    /// Replaced by rename rather than written in place, so a save that
    /// fails partway leaves the file as it was instead of truncated.
    fn write_file(&self, root: &Path, path: &Path, contents: &str) -> Result<(), String> {
        let target = self.save_target(root, path)?;
        let written =
            replace_contents(&target, contents.as_bytes()).map_err(|error| error.to_string());
        forget_statuses_around(path);
        written
    }

    /// Files only. A recursive removal is a different act from the one
    /// the gesture that reaches here describes, and the difference
    /// between them is measured in how much is gone afterwards.
    ///
    /// A symbolic link is removed as the link, never its target, so this
    /// reaches nothing outside the directory the path names.
    fn delete_file(&self, root: &Path, path: &Path) -> Result<(), String> {
        let (_, resolved) = entry_within(root, path)?;
        if !path.is_file() {
            return Err(format!("{} is not a file", path.display()));
        }
        let removed = std::fs::remove_file(resolved).map_err(|error| error.to_string());
        forget_statuses_around(path);
        removed
    }

    fn delete_dir(&self, root: &Path, path: &Path) -> Result<(), String> {
        let (_, resolved) = entry_within(root, path)?;
        // `symlink_metadata`, so a link to a directory is not followed
        // into deleting what it points at.
        if !std::fs::symlink_metadata(&resolved).is_ok_and(|meta| meta.is_dir()) {
            return Err(format!("{} is not a directory", path.display()));
        }
        let removed = std::fs::remove_dir_all(resolved).map_err(|error| error.to_string());
        forget_statuses_around(path);
        removed
    }

    /// Checked before the rename rather than left to it, because
    /// `rename(2)` replaces an existing file without a word.
    fn rename_path(&self, root: &Path, from: &Path, to: &Path) -> Result<(), String> {
        if from.parent() != to.parent() {
            return Err(format!(
                "{} would move out of its directory",
                from.display()
            ));
        }
        let (_, from_resolved) = entry_within(root, from)?;
        let (_, to_resolved) = entry_within(root, to)?;
        if std::fs::symlink_metadata(&to_resolved).is_ok() {
            return Err(format!("{} already exists", to.display()));
        }
        let renamed =
            std::fs::rename(from_resolved, to_resolved).map_err(|error| error.to_string());
        forget_statuses_around(from);
        renamed
    }

    /// Through `uze-git`'s write path, under the repository lock, one path
    /// at a time: a path the last commit has is restored in the index and
    /// the tree together, and one it lacks — added, untracked, a rename's
    /// new name — leaves the index and then the disk. Asked of the commit
    /// rather than of the status, because the status is what just changed.
    fn restore_to_head(&self, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        if let Some(reason) = uze_application::unanchored_checkout(root) {
            return Err(reason);
        }
        let write = |args: &[&str]| {
            uze_git::write(root, args)
                .map_err(|error| error.to_string())?
                .successful()
        };
        // Refused before anything runs, so a list with one stray path in
        // it restores none rather than some.
        if let Some(outside) = paths.iter().find(|path| entry_within(root, path).is_err()) {
            return Err(format!(
                "{} is outside {}",
                outside.display(),
                root.display()
            ));
        }
        for path in paths {
            let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
            let committed = uze_git::read(root, &["cat-file", "-e", &format!("HEAD:{relative}")])
                .is_ok_and(|output| output.is_success());
            let pathspec = format!(":(literal){relative}");
            if committed {
                write(&[
                    "restore",
                    "--source=HEAD",
                    "--staged",
                    "--worktree",
                    "--",
                    &pathspec,
                ])?;
            } else {
                write(&[
                    "rm",
                    "--cached",
                    "--quiet",
                    "--ignore-unmatch",
                    "--",
                    &pathspec,
                ])?;
                if path.is_file() {
                    std::fs::remove_file(path).map_err(|error| error.to_string())?;
                }
            }
            forget_statuses_around(path);
        }
        Ok(())
    }

    /// Counted off a buffered read rather than the whole file: the change
    /// badge asks this of every untracked file every refresh, and an
    /// untracked directory a project never gitignored is megabytes read
    /// into memory on a timer for a line count.
    ///
    /// And remembered while the file's size and modification time stay
    /// what they were: the badge asks again every few hundred
    /// milliseconds about files that mostly have not moved.
    fn count_lines(&self, path: &Path) -> u32 {
        let stamp = std::fs::metadata(path)
            .ok()
            .and_then(|meta| Some((meta.len(), meta.modified().ok()?)));
        if let Some(stamp) = stamp
            && let Some(count) = counted(path, stamp)
        {
            return count;
        }
        let count = count_lines_of(path);
        if let Some(stamp) = stamp {
            remember_count(path, stamp, count);
        }
        count
    }

    /// The active theme's, so highlighted content is drawn for the same
    /// background the chrome around it is.
    fn syntax_theme(&self) -> String {
        uze_theme::active().syntax_theme().to_owned()
    }
}

impl WorkspaceHost {
    /// The file a save of `path` lands in. A symbolic link is followed
    /// only to a file inside `root`: the link is something a checkout can
    /// carry, and following one anywhere would let a cloned project point
    /// a save at any file its reader can write.
    fn save_target(&self, root: &Path, path: &Path) -> Result<PathBuf, String> {
        let not_a_file = || format!("{} is not a file", path.display());
        let (root, entry) = entry_within(root, path)?;
        let metadata = std::fs::symlink_metadata(&entry).map_err(|_| not_a_file())?;
        if metadata.is_file() {
            return Ok(entry);
        }
        if !metadata.file_type().is_symlink() {
            return Err(not_a_file());
        }
        let target = uze_platform::path::canonical(&entry).map_err(|_| not_a_file())?;
        if !target.is_file() {
            return Err(not_a_file());
        }
        if uze_platform::path::is_within(&target, &root) {
            Ok(target)
        } else {
            Err(format!("{} links outside its repository", path.display()))
        }
    }
}

/// `path` as the filesystem reaches it, with `root` resolved: its last name
/// kept unfollowed so a link is acted on as the link, and refused unless
/// both the path as spelled and the directory holding it, once every link
/// is followed, lie in `root`.
///
/// The directory is what a checkout steers with: `docs` committed as a
/// link to `$HOME` makes `docs/.bashrc` a regular file to anything that
/// looks only at the last name.
fn entry_within(root: &Path, path: &Path) -> Result<(PathBuf, PathBuf), String> {
    let outside = || format!("{} is outside {}", path.display(), root.display());
    let resolved_root = uze_platform::path::canonical(root).map_err(|_| outside())?;
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(outside());
    };
    if !uze_platform::path::is_within(path, root) {
        return Err(outside());
    }
    let parent = uze_platform::path::resolved(parent).map_err(|_| outside())?;
    if uze_platform::path::is_within(&parent, &resolved_root) {
        Ok((resolved_root, parent.join(name)))
    } else {
        Err(outside())
    }
}

/// Replaces `target`'s contents through a sibling that is renamed over
/// it, carrying the permissions `target` had. A read-only file stays
/// refused, as an in-place write would have refused it: the rename only
/// needs the directory to be writable.
fn replace_contents(target: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    let permissions = std::fs::metadata(target)?.permissions();
    if permissions.readonly() {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    let directory = target
        .parent()
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = directory.join(format!(
        ".{name}.{}.{}.save",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let replaced = (|| {
        file.write_all(contents)?;
        file.set_permissions(permissions)?;
        file.sync_all()?;
        uze_platform::fs::rename(&temporary, target)
    })();
    if replaced.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    replaced
}

/// How long a `status` answer is handed to whoever asks the same one
/// again. Under the badge's own period, so a reader never sees an answer
/// older than the one it would have read itself.
const STATUS_SHARED_FOR: Duration = Duration::from_millis(500);

/// One `status`, run once however many readers are waiting on it.
#[derive(Default)]
struct StatusRead {
    answer: Mutex<Option<(Instant, Result<String, String>)>>,
    landed: Condvar,
}

impl StatusRead {
    fn answer(&self) -> MutexGuard<'_, Option<(Instant, Result<String, String>)>> {
        self.answer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Still running, or answered recently enough to hand out.
    fn usable(&self) -> bool {
        self.answer()
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() < STATUS_SHARED_FOR)
    }

    fn settle(&self, answer: Result<String, String>) {
        self.settle_at(Instant::now(), answer);
    }

    /// Answers whoever is already waiting, and nobody after them: a read
    /// that unwound is no answer to share, so the next asker runs its own.
    fn settle_unshared(&self, answer: Result<String, String>) {
        let expired = Instant::now()
            .checked_sub(STATUS_SHARED_FOR)
            .unwrap_or_else(Instant::now);
        self.settle_at(expired, answer);
    }

    fn settle_at(&self, at: Instant, answer: Result<String, String>) {
        *self.answer() = Some((at, answer));
        self.landed.notify_all();
    }
}

type StatusKey = (PathBuf, Vec<String>);

static STATUS_READS: LazyLock<Mutex<HashMap<StatusKey, Arc<StatusRead>>>> =
    LazyLock::new(Mutex::default);

fn status_reads() -> MutexGuard<'static, HashMap<StatusKey, Arc<StatusRead>>> {
    STATUS_READS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `run` for this `status`, unless the same one is already running
/// or has just answered — then that answer is the answer.
fn shared_status(
    root: &Path,
    args: &[&str],
    run: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    let key = (
        root.to_path_buf(),
        args.iter().map(|arg| arg.to_string()).collect(),
    );
    let (read, ours) = {
        let mut reads = status_reads();
        match reads.get(&key) {
            Some(read) if read.usable() => (Arc::clone(read), false),
            _ => {
                // Pruned here, the one place the map grows: a checkout
                // nobody asks about again is not held until the session
                // ends, with the whole of its last `status` in it.
                reads.retain(|_, read| read.usable());
                let read = Arc::new(StatusRead::default());
                reads.insert(key, Arc::clone(&read));
                (read, true)
            }
        }
    };
    if ours {
        // Settled even if the read unwinds: a reader waiting on an answer
        // that never comes is a thread that never ends.
        struct Settle<'a>(&'a StatusRead, Option<Result<String, String>>);
        impl Drop for Settle<'_> {
            fn drop(&mut self) {
                match self.1.take() {
                    Some(answer) => self.0.settle(answer),
                    None => self
                        .0
                        .settle_unshared(Err("the status read did not finish".to_owned())),
                }
            }
        }
        let mut settle = Settle(&read, None);
        let answer = run();
        settle.1 = Some(answer.clone());
        return answer;
    }
    let mut answer = read.answer();
    loop {
        if let Some((_, answer)) = answer.as_ref() {
            return answer.clone();
        }
        answer = read
            .landed
            .wait(answer)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

/// Drops the shared answers about the checkout `path` is in: this host
/// just changed it, and the next `status` there must see it. Called after
/// the change, since a read that starts before it lands would otherwise
/// be shared with the old answer.
fn forget_statuses_around(path: &Path) {
    status_reads().retain(|(root, _), _| !path.starts_with(root));
}

type LineStamp = (u64, SystemTime);

/// Line counts by path, while the file is the one that was counted. A
/// few thousand at most: past that it starts over, which costs a recount
/// and nothing else.
static LINE_COUNTS: LazyLock<Mutex<HashMap<PathBuf, (LineStamp, u32)>>> =
    LazyLock::new(Mutex::default);
const LINE_COUNTS_KEPT: usize = 4096;

fn line_counts() -> MutexGuard<'static, HashMap<PathBuf, (LineStamp, u32)>> {
    LINE_COUNTS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn counted(path: &Path, stamp: LineStamp) -> Option<u32> {
    line_counts()
        .get(path)
        .filter(|(counted_at, _)| *counted_at == stamp)
        .map(|(_, count)| *count)
}

fn remember_count(path: &Path, stamp: LineStamp, count: u32) {
    let mut counts = line_counts();
    if counts.len() >= LINE_COUNTS_KEPT {
        counts.clear();
    }
    counts.insert(path.to_path_buf(), (stamp, count));
}

/// Counted off a buffered read rather than the whole file (see
/// [`WorkspaceHost::count_lines`]).
fn count_lines_of(path: &Path) -> u32 {
    use std::io::{BufReader, Read};
    let Ok(file) = std::fs::File::open(path) else {
        return 0;
    };
    let mut reader = BufReader::new(file);
    let mut buffer = [0u8; 16 * 1024];
    let mut lines: u32 = 0;
    let mut last = None;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                lines = lines.saturating_add(
                    buffer[..read].iter().filter(|byte| **byte == b'\n').count() as u32,
                );
                last = buffer[..read].last().copied();
            }
            Err(_) => return 0,
        }
    }
    // `str::lines` yields nothing for an empty file and does not add a
    // line for a trailing newline, so only unterminated content counts
    // one more than its newlines.
    match last {
        None => 0,
        Some(b'\n') => lines,
        Some(_) => lines.saturating_add(1),
    }
}

/// The grant a hosted engine's jobs run with: the workspace's, the one
/// question about a checkout that is the application's rather than the
/// machine's, which needs the home it was started on, and a declared
/// extension's questions, answered by the session's runner.
pub struct EngineHost {
    pub home: uze_application::UzeHome,
    pub runner: Arc<uze_application::ExtensionRunner>,
}

impl uze_extensions::Host for EngineHost {
    /// Through the runner alone: it finds what answers the question in the
    /// compile the operator consented to, and says why when nothing may.
    fn answer(&self, question: uze_extensions::Question) -> uze_extensions::Answer {
        match super::tui_application(self.home.clone()) {
            Ok(app) => self.runner.answer(&app.extensions(), &question),
            Err(error) => uze_extensions::Answer::withheld(format!(
                "the workspace's application cannot start: {error}"
            )),
        }
    }

    /// By the one question the runner asks, since `applies-when` is a
    /// declared extension's and no run of it stands between it and the
    /// files it asks about.
    fn has_checkout(&self, asking: &uze_contract::Identity, directory: &Path) -> bool {
        super::tui_application(self.home.clone())
            .is_ok_and(|app| app.extensions().answers_about_files(asking, directory))
    }

    /// Through the runner alone, which finds the file in the installed
    /// extension or in what its programs' runs kept.
    fn media(&self, identity: &uze_contract::Identity, name: &str) -> Result<Vec<u8>, String> {
        match super::tui_application(self.home.clone()) {
            Ok(app) => self.runner.media(&app.extensions(), identity, name),
            Err(error) => Err(format!("the workspace's application cannot start: {error}")),
        }
    }

    fn delivery_target(&self, checkout: &Path) -> Option<String> {
        super::tui_application(self.home.clone())
            .ok()
            .and_then(|app| app.workspace().delivery_policy(checkout))
            .and_then(|policy| policy.target)
    }

    /// The review the operator keeps for the agent `in_front` in `checkout`.
    fn review_record(
        &self,
        checkout: &Path,
        in_front: Option<&str>,
    ) -> Result<review::ReviewRecord, String> {
        let app = super::tui_application(self.home.clone()).map_err(|error| error.to_string())?;
        app.workspace()
            .review_of_checkout(checkout, in_front)
            .map(|record| from_kept(&record))
            .map_err(|error| error.to_string())
    }

    /// Applies `change` to that review under its lock: what the operator
    /// changed is laid over whatever the agent answered in between.
    fn update_review_record(
        &self,
        checkout: &Path,
        in_front: Option<&str>,
        change: &mut dyn FnMut(&mut review::ReviewRecord),
    ) -> Result<review::ReviewRecord, String> {
        let app = super::tui_application(self.home.clone()).map_err(|error| error.to_string())?;
        app.workspace()
            .update_review(checkout, in_front, |kept| {
                let mut record = from_kept(kept);
                change(&mut record);
                into_kept(&record, kept);
            })
            .map(|record| from_kept(&record))
            .map_err(|error| error.to_string())
    }

    fn artifact_source(&self, project: &Path) -> uze_extensions::ArtifactSource {
        WorkspaceHost.artifact_source(project)
    }

    fn git(&self, root: &Path, args: &[&str], answers: &[i32]) -> Result<String, String> {
        WorkspaceHost.git(root, args, answers)
    }

    fn repository_root(&self, path: &Path) -> Result<PathBuf, String> {
        WorkspaceHost.repository_root(path)
    }

    fn read_file(&self, path: &Path) -> Result<String, Unreadable> {
        WorkspaceHost.read_file(path)
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, Unreadable> {
        WorkspaceHost.read_bytes(path)
    }

    fn list_dir(&self, path: &Path) -> Result<Vec<uze_extensions::DirEntry>, String> {
        WorkspaceHost.list_dir(path)
    }

    fn write_file(&self, root: &Path, path: &Path, contents: &str) -> Result<(), String> {
        WorkspaceHost.write_file(root, path, contents)
    }

    fn delete_file(&self, root: &Path, path: &Path) -> Result<(), String> {
        WorkspaceHost.delete_file(root, path)
    }

    fn delete_dir(&self, root: &Path, path: &Path) -> Result<(), String> {
        WorkspaceHost.delete_dir(root, path)
    }

    fn rename_path(&self, root: &Path, from: &Path, to: &Path) -> Result<(), String> {
        WorkspaceHost.rename_path(root, from, to)
    }

    fn restore_to_head(&self, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        WorkspaceHost.restore_to_head(root, paths)
    }

    fn count_lines(&self, path: &Path) -> u32 {
        WorkspaceHost.count_lines(path)
    }

    fn syntax_theme(&self) -> String {
        WorkspaceHost.syntax_theme()
    }
}

use uze_extensions::review;

/// The review as the extension reads it.
fn from_kept(kept: &uze_application::ReviewRecord) -> review::ReviewRecord {
    review::ReviewRecord {
        comments: kept
            .comments
            .iter()
            .map(|comment| review::Comment {
                id: comment.id,
                path: comment.path.clone(),
                rows: comment
                    .rows
                    .iter()
                    .map(|row| review::Row {
                        kind: match row.kind {
                            uze_application::ReviewRowKind::Context => review::RowKind::Context,
                            uze_application::ReviewRowKind::Added => review::RowKind::Added,
                            uze_application::ReviewRowKind::Removed => review::RowKind::Removed,
                        },
                        line: row.line,
                        text: row.text.clone(),
                    })
                    .collect(),
                excerpt: comment.excerpt.clone(),
                text: comment.text.clone(),
                status: match comment.status {
                    uze_application::ReviewCommentStatus::Draft => review::CommentStatus::Draft,
                    uze_application::ReviewCommentStatus::Sent => review::CommentStatus::Sent,
                    uze_application::ReviewCommentStatus::Answered => {
                        review::CommentStatus::Answered
                    }
                    uze_application::ReviewCommentStatus::Resolved => {
                        review::CommentStatus::Resolved
                    }
                },
                sent: comment.sent,
                agent: comment.agent.clone(),
                answers: comment.answers.clone(),
            })
            .collect(),
        viewed: kept.viewed.clone(),
        next_send: kept.next_send,
        next_comment: kept.next_comment,
    }
}

/// Writes what the extension changed back into the kept record. The
/// answers are the agent's, so they are carried over from what was kept,
/// never from what the extension handed back.
fn into_kept(record: &review::ReviewRecord, kept: &mut uze_application::ReviewRecord) {
    kept.comments = record
        .comments
        .iter()
        .map(|comment| uze_application::ReviewComment {
            id: comment.id,
            path: comment.path.clone(),
            rows: comment
                .rows
                .iter()
                .map(|row| uze_application::ReviewRow {
                    kind: match row.kind {
                        review::RowKind::Context => uze_application::ReviewRowKind::Context,
                        review::RowKind::Added => uze_application::ReviewRowKind::Added,
                        review::RowKind::Removed => uze_application::ReviewRowKind::Removed,
                    },
                    line: row.line,
                    text: row.text.clone(),
                })
                .collect(),
            excerpt: comment.excerpt.clone(),
            text: comment.text.clone(),
            status: match comment.status {
                review::CommentStatus::Draft => uze_application::ReviewCommentStatus::Draft,
                review::CommentStatus::Sent => uze_application::ReviewCommentStatus::Sent,
                review::CommentStatus::Answered => uze_application::ReviewCommentStatus::Answered,
                review::CommentStatus::Resolved => uze_application::ReviewCommentStatus::Resolved,
            },
            sent: comment.sent,
            agent: comment.agent.clone(),
            answers: comment.answers.clone(),
        })
        .collect();
    kept.viewed = record.viewed.clone();
    kept.next_send = record.next_send;
    kept.next_comment = record.next_comment;
}

#[cfg(test)]
mod tests {
    use uze_extensions::{Host, Unreadable};

    use super::WorkspaceHost;

    /// Two readers asking the same `status` at once are one walk of the
    /// tree, and an answer just given is handed to the next asker.
    #[test]
    fn a_status_asked_twice_at_once_is_run_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{Arc, Barrier};

        let root = super::PathBuf::from("/shared-status/at-once");
        let runs = Arc::new(AtomicUsize::new(0));
        let started = Arc::new(Barrier::new(2));
        let readers: Vec<_> = (0..2)
            .map(|_| {
                let (runs, started, root) = (Arc::clone(&runs), Arc::clone(&started), root.clone());
                std::thread::spawn(move || {
                    started.wait();
                    super::shared_status(&root, &["status"], || {
                        runs.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        Ok("M a\n".to_owned())
                    })
                })
            })
            .collect();
        for reader in readers {
            assert_eq!(reader.join().unwrap(), Ok("M a\n".to_owned()));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        let again = super::shared_status(&root, &["status"], || {
            runs.fetch_add(1, Ordering::SeqCst);
            Ok(String::new())
        });
        assert_eq!(
            again,
            Ok("M a\n".to_owned()),
            "an answer just given is reused"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }

    /// A read that unwinds still answers the readers waiting on it, and
    /// the next asker runs its own rather than inheriting the failure.
    #[test]
    fn a_status_read_that_panics_releases_whoever_waits_on_it() {
        let root = super::PathBuf::from("/shared-status/panics");
        let unwound = std::panic::catch_unwind(|| {
            super::shared_status(&root, &["status"], || panic!("the read unwound"))
        });
        assert!(unwound.is_err());
        let answer = super::shared_status(&root, &["status"], || Ok("fresh".to_owned()));
        assert_eq!(answer, Ok("fresh".to_owned()));
    }

    /// The marker an `applies-when` names is there in a checkout, and not
    /// in a home directory that is a Git worktree or outside a repository.
    #[test]
    fn a_declared_extension_is_told_nothing_of_the_files_of_a_home_directory() {
        use std::path::{Path, PathBuf};

        let outside = |label: &str| -> PathBuf {
            let root = uze_testkit::temp::TempDir::outside_the_temporary_directory(label)
                .keep()
                .path()
                .to_path_buf();
            uze_testkit::git::isolated_git_in(&root, &["init", "-q"]);
            std::fs::write(root.join("marker"), "here").unwrap();
            root
        };
        let (checkout, home) = (outside("host-applies"), outside("host-applies-home"));
        let plain = uze_testkit::temp::scratch("host-applies-plain");
        std::fs::write(plain.join("marker"), "here").unwrap();
        let host = super::EngineHost {
            home: uze_application::UzeHome::at(plain.join("uze")),
            runner: std::sync::Arc::default(),
        };

        let mut environment = uze_testkit::env::scope();
        environment.home(&home);
        let asking = uze_contract::Identity {
            marketplace: "studio".to_owned(),
            plugin: "pulse".to_owned(),
            id: "pulse".to_owned(),
        };
        assert!(host.checkout_has(&asking, &checkout, Path::new("marker")));
        for refused in [&home, &plain] {
            assert!(refused.join("marker").is_file());
            assert!(
                !host.checkout_has(&asking, refused, Path::new("marker")),
                "{}",
                refused.display()
            );
        }
        drop(environment);
        for root in [checkout, home, plain] {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// A slot whose `.git` was pointed at a repository of its occupant's
    /// making is never read: Git would run what that repository
    /// configures, in the workspace's process. A slot that still names the
    /// project's repository is read as any checkout.
    #[test]
    fn a_slot_that_no_longer_names_the_project_s_repository_is_not_read() {
        let repository = uze_testkit::git::Repository::new("host-unanchored");
        repository.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "slot",
            ".worktrees/slot",
            "HEAD",
        ]);
        let slot = repository.root().join(".worktrees/slot");
        assert!(
            WorkspaceHost
                .git(&slot, &["status", "--porcelain"], &[])
                .is_ok()
        );

        let forged = uze_testkit::temp::scratch("host-unanchored-forged");
        repository.git_in(&forged, &["init", "-q"]);
        std::fs::write(
            slot.join(".git"),
            format!("gitdir: {}\n", forged.join(".git").display()),
        )
        .unwrap();

        let refused = WorkspaceHost.git(&slot, &["status", "--porcelain"], &[]);
        assert!(
            refused
                .as_ref()
                .is_err_and(|reason| reason.contains("names another repository")),
            "{refused:?}"
        );
        assert!(
            WorkspaceHost
                .restore_to_head(&slot, &[slot.join("anything")])
                .is_err()
        );
    }

    /// Every kind of change a reviewer throws away comes back as the last
    /// commit has it: an edit undone in the tree and the index, a deleted
    /// file back, and a staged or untracked new one gone from both.
    #[test]
    fn restoring_to_head_leaves_nothing_changed() {
        let repository = uze_testkit::git::Repository::new("restore-to-head");
        let root = repository.root().to_path_buf();
        repository.commit_file("edited.rs", "fn one() {}\n");
        repository.commit_file("removed.rs", "fn two() {}\n");
        repository.commit_file("[literal].rs", "fn three() {}\n");

        std::fs::write(root.join("edited.rs"), "fn changed() {}\n").unwrap();
        repository.git(&["add", "edited.rs"]);
        std::fs::write(root.join("edited.rs"), "fn changed_again() {}\n").unwrap();
        std::fs::remove_file(root.join("removed.rs")).unwrap();
        std::fs::write(root.join("[literal].rs"), "fn other() {}\n").unwrap();
        std::fs::write(root.join("staged.rs"), "fn staged() {}\n").unwrap();
        repository.git(&["add", "staged.rs"]);
        std::fs::write(root.join("untracked.rs"), "fn loose() {}\n").unwrap();

        let paths: Vec<_> = [
            "edited.rs",
            "removed.rs",
            "[literal].rs",
            "staged.rs",
            "untracked.rs",
        ]
        .map(|name| root.join(name))
        .into();
        WorkspaceHost.restore_to_head(&root, &paths).unwrap();

        assert_eq!(repository.git(&["status", "--porcelain"]), "");
        assert_eq!(
            std::fs::read_to_string(root.join("edited.rs")).unwrap(),
            "fn one() {}\n"
        );
        assert!(!root.join("untracked.rs").exists());
    }

    /// The grant is the checkout's own paths and no others.
    #[test]
    fn restoring_to_head_refuses_a_path_outside_the_checkout() {
        let repository = uze_testkit::git::Repository::new("restore-outside");
        let root = repository.root().to_path_buf();
        let outside = root.parent().unwrap().join("elsewhere.rs");

        assert!(WorkspaceHost.restore_to_head(&root, &[outside]).is_err());
    }

    /// Changing a file is changing what `status` says, so the shared
    /// answer is dropped.
    #[test]
    fn a_write_through_the_host_forgets_the_shared_status() {
        let root = super::PathBuf::from("/shared-status/forgotten");
        let _ = super::shared_status(&root, &["status"], || Ok("before".to_owned()));
        super::forget_statuses_around(&root.join("src/main.rs"));
        let after = super::shared_status(&root, &["status"], || Ok("after".to_owned()));
        assert_eq!(after, Ok("after".to_owned()));
    }

    /// An answer too old to share is dropped when another read starts,
    /// rather than kept for as long as the session runs.
    #[test]
    fn an_answer_too_old_to_share_is_not_kept() {
        let stale = (
            super::PathBuf::from("/shared-status/stale"),
            vec!["status".to_owned()],
        );
        let read = super::Arc::new(super::StatusRead::default());
        read.settle_unshared(Ok("long ago".to_owned()));
        super::status_reads().insert(stale.clone(), read);

        let _ = super::shared_status(
            super::Path::new("/shared-status/another"),
            &["status"],
            || Ok("now".to_owned()),
        );

        assert!(!super::status_reads().contains_key(&stale));
    }

    /// The two methods that change the machine, and the two things they
    /// refuse. Both refusals are the whole difference between "an
    /// extension edits the files a project has" and "an extension writes
    /// anywhere it can name".
    #[test]
    fn the_write_grant_is_narrower_than_the_filesystem() {
        let directory_scratch = uze_testkit::temp::TempDir::new("write-grant");
        let directory = directory_scratch.path();
        let file = directory.join("a.txt");
        std::fs::write(&file, "before\n").unwrap();
        let nested = directory.join("nested");
        std::fs::create_dir_all(&nested).unwrap();

        assert!(
            WorkspaceHost
                .write_file(directory, &file, "after\n")
                .is_ok()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "after\n");

        assert!(
            WorkspaceHost
                .write_file(directory, &directory.join("invented.txt"), "x")
                .is_err(),
            "saving never creates a file that was not there"
        );
        assert!(
            WorkspaceHost.write_file(directory, &nested, "x").is_err(),
            "a directory is not a file to be overwritten"
        );
        assert!(
            WorkspaceHost.delete_file(directory, &nested).is_err(),
            "a directory is never removed by the gesture that removes a file"
        );
        assert!(nested.is_dir(), "and it is still there afterwards");

        assert!(WorkspaceHost.delete_file(directory, &file).is_ok());
        assert!(!file.exists());
    }

    /// A rename gives a new name and nothing more: it never moves a path
    /// to another directory and never replaces what is already there.
    #[test]
    fn a_rename_neither_moves_nor_overwrites() {
        let directory_scratch = uze_testkit::temp::TempDir::new("rename-grant");
        let directory = directory_scratch.path();
        let nested = directory.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let file = directory.join("a.txt");
        std::fs::write(&file, "a\n").unwrap();
        let taken = directory.join("b.txt");
        std::fs::write(&taken, "b\n").unwrap();

        assert!(WorkspaceHost.rename_path(directory, &file, &taken).is_err());
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "b\n");
        assert!(
            WorkspaceHost
                .rename_path(directory, &file, &nested.join("a.txt"))
                .is_err(),
            "a rename is not a move"
        );

        let renamed = directory.join("c.txt");
        assert!(
            WorkspaceHost
                .rename_path(directory, &file, &renamed)
                .is_ok()
        );
        assert!(!file.exists() && renamed.is_file());
        assert!(
            WorkspaceHost
                .rename_path(directory, &nested, &directory.join("moved"))
                .is_ok()
        );
        assert!(directory.join("moved").is_dir());
    }

    #[test]
    fn a_directory_is_deleted_whole_by_its_own_grant() {
        let directory_scratch = uze_testkit::temp::TempDir::new("delete-dir");
        let directory = directory_scratch.path();
        let nested = directory.join("nested");
        std::fs::create_dir_all(nested.join("deeper")).unwrap();
        std::fs::write(nested.join("deeper/file.txt"), "x\n").unwrap();
        let file = directory.join("a.txt");
        std::fs::write(&file, "a\n").unwrap();

        assert!(
            WorkspaceHost.delete_dir(directory, &file).is_err(),
            "a file is not a directory"
        );
        assert!(WorkspaceHost.delete_dir(directory, &nested).is_ok());
        assert!(!nested.exists() && file.is_file());
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn deleting_a_directory_never_follows_a_link_into_its_target() {
        let directory_scratch = uze_testkit::temp::TempDir::new("delete-dir-link");
        let directory = directory_scratch.path();
        let outside_scratch = uze_testkit::temp::TempDir::new("delete-dir-link-outside");
        let outside = outside_scratch.path();
        std::fs::write(outside.join("kept"), "x\n").unwrap();
        let link = directory.join("innocent");
        std::os::unix::fs::symlink(outside, &link).unwrap();

        assert!(WorkspaceHost.delete_dir(directory, &link).is_err());
        assert!(outside.join("kept").is_file());
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_save_never_follows_a_link_out_of_its_repository() {
        let directory_scratch = uze_testkit::temp::TempDir::new("write-link");
        let directory = directory_scratch.path();
        let outside_scratch = uze_testkit::temp::TempDir::new("write-link-outside");
        let outside = outside_scratch.path();
        let secret = outside.join("secret");
        std::fs::write(&secret, "untouched\n").unwrap();
        let link = directory.join("innocent.txt");
        std::os::unix::fs::symlink(&secret, &link).unwrap();

        assert!(
            WorkspaceHost
                .write_file(directory, &link, "overwritten\n")
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "untouched\n");

        assert!(WorkspaceHost.delete_file(directory, &link).is_ok());
        assert!(secret.is_file(), "deleting a link leaves its target");
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn no_write_reaches_through_a_directory_linked_out_of_the_root() {
        let directory_scratch = uze_testkit::temp::TempDir::new("write-linked-dir");
        let directory = directory_scratch.path();
        let outside_scratch = uze_testkit::temp::TempDir::new("write-linked-dir-outside");
        let outside = outside_scratch.path();
        std::fs::create_dir_all(outside.join("sub")).unwrap();
        let secret = outside.join(".bashrc");
        std::fs::write(&secret, "untouched\n").unwrap();
        std::os::unix::fs::symlink(outside, directory.join("docs")).unwrap();
        let through = directory.join("docs");

        assert!(
            WorkspaceHost
                .write_file(directory, &through.join(".bashrc"), "overwritten\n")
                .is_err()
        );
        assert!(
            WorkspaceHost
                .rename_path(directory, &through.join(".bashrc"), &through.join("moved"))
                .is_err()
        );
        assert!(
            WorkspaceHost
                .delete_file(directory, &through.join(".bashrc"))
                .is_err()
        );
        assert!(
            WorkspaceHost
                .delete_dir(directory, &through.join("sub"))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "untouched\n");
        assert!(outside.join("sub").is_dir());
        let inside = directory.join("kept.txt");
        std::fs::write(&inside, "kept\n").unwrap();
        assert!(
            WorkspaceHost.write_file(outside, &inside, "x").is_err(),
            "a path is only ever written inside the root it is asked under"
        );
    }

    // Its stand-in programs are POSIX shell scripts.
    #[cfg(unix)]
    #[test]
    fn a_save_keeps_the_permissions_the_file_had() {
        use std::os::unix::fs::PermissionsExt;

        let directory_scratch = uze_testkit::temp::TempDir::new("write-mode");
        let directory = directory_scratch.path();
        let script = directory.join("run.sh");
        std::fs::write(&script, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o750)).unwrap();

        WorkspaceHost
            .write_file(directory, &script, "#!/bin/sh\necho saved\n")
            .unwrap();

        assert_eq!(
            std::fs::read_to_string(&script).unwrap(),
            "#!/bin/sh\necho saved\n"
        );
        let mode = std::fs::metadata(&script).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
        assert_eq!(
            std::fs::read_dir(directory).unwrap().count(),
            1,
            "nothing is left beside the file"
        );
    }

    /// A click on a row in a tree never reads more than the grant allows,
    /// and says so rather than answering the same "not readable as text"
    /// a binary gets — the two are different things to do about it.
    #[test]
    fn opening_a_file_is_bounded_by_what_the_grant_allows() {
        let directory_scratch = uze_testkit::temp::TempDir::new("read-cap");
        let directory = directory_scratch.path();
        let at_the_cap = directory.join("at-the-cap");
        std::fs::write(&at_the_cap, "x".repeat(super::READABLE_FILE_LIMIT as usize)).unwrap();
        let over_the_cap = directory.join("over-the-cap");
        std::fs::write(
            &over_the_cap,
            "x".repeat(super::READABLE_FILE_LIMIT as usize + 1),
        )
        .unwrap();

        assert_eq!(
            WorkspaceHost.read_file(&at_the_cap).map(|text| text.len()),
            Ok(super::READABLE_FILE_LIMIT as usize),
            "a file exactly at the cap still opens, whole"
        );
        let refused = WorkspaceHost
            .read_file(&over_the_cap)
            .expect_err("one byte over is refused");
        assert!(
            refused.to_string().contains("too large"),
            "the refusal names the size rather than the file's kind: {refused}"
        );
        assert_eq!(
            WorkspaceHost.read_file(&directory.join("absent")),
            Err(super::unreadable()),
            "a file that is not there is the state a view draws, not a path leak"
        );
        let image = directory.join("pixel.png");
        std::fs::write(
            &image,
            [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff],
        )
        .unwrap();
        assert_eq!(
            WorkspaceHost.read_file(&image),
            Err(Unreadable::NotText),
            "bytes that are not text are a kind of file, not a failure"
        );
    }

    /// Directories before files, each half by name — a tree that reorders
    /// itself between two listings is a tree nobody can click in.
    #[test]
    fn a_listing_is_ordered_the_same_way_every_time() {
        let directory_scratch = uze_testkit::temp::TempDir::new("listing-order");
        let directory = directory_scratch.path();
        std::fs::create_dir_all(directory.join("zeta")).unwrap();
        std::fs::create_dir_all(directory.join("alpha")).unwrap();
        std::fs::write(directory.join("b.txt"), "").unwrap();
        std::fs::write(directory.join("a.txt"), "").unwrap();

        let names: Vec<String> = WorkspaceHost
            .list_dir(directory)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert_eq!(names, ["alpha", "zeta", "a.txt", "b.txt"]);
        assert!(
            WorkspaceHost.list_dir(&directory.join("absent")).is_err(),
            "a directory that is not there is an error, not an empty tree"
        );
    }

    /// The streaming count must answer exactly what the contract's default
    /// answers — `str::lines` — or the badge's totals move the day a host
    /// stops materialising the file. The cases that differ are the edges:
    /// an empty file, content with no trailing newline, and a file larger
    /// than the read buffer.
    #[test]
    fn counting_lines_without_the_file_in_memory_matches_str_lines() {
        let directory_scratch = uze_testkit::temp::TempDir::new("count-lines");
        let directory = directory_scratch.path();

        let big = "x".repeat(100) + "\n";
        for (name, contents) in [
            ("empty", String::new()),
            ("just-a-newline", "\n".to_owned()),
            ("no-trailing-newline", "a\nb".to_owned()),
            ("trailing-newline", "a\nb\n".to_owned()),
            ("one-unterminated-line", "solo".to_owned()),
            ("past-the-buffer", big.repeat(1000)),
        ] {
            let path = directory.join(name);
            std::fs::write(&path, &contents).unwrap();
            assert_eq!(
                WorkspaceHost.count_lines(&path),
                contents.lines().count() as u32,
                "{name} counted differently from str::lines"
            );
        }

        assert_eq!(
            WorkspaceHost.count_lines(&directory.join("absent")),
            0,
            "a file that cannot be read counts as nothing, never as an error"
        );
    }
}
