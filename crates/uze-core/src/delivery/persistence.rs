//! Core small, local-only durability primitives for UZE-owned state.
//!
//! They intentionally do not attempt distributed transactions with vendor
//! CLIs. A confirmed external side effect is recorded immediately by the
//! caller, while these helpers keep registry and ledger replacement atomic.
//!
//! # What UZE keeps, and what losing it costs
//!
//! Everything UZE persists belongs to exactly one tier, and the tier is
//! decided by what deleting it costs — never by which module happened to
//! write it:
//!
//! - **bytes** (`store/`) — the installed packages.
//! - **record** (`state/`) — what UZE was told or decided: intent and
//!   ownership. Nothing else on the machine knows it, so removing it costs
//!   the operator. Only this tier declares a shape.
//! - **generated** (`runtime/`, `shims/`) — what UZE produced for another
//!   program to read. Removing it costs nothing; it is produced again.
//! - **remembered** (`cache/`) — what UZE observed and kept to go faster.
//!   Removing it costs nothing; it is observed again.
//!
//! A thing must not sit in a tier that claims a different cost than it has.
//! Generated content used to live at `state/attachments/`, one letter from
//! `attachments.json` — the ledger that says who owns what inside it — so
//! the directory read as authoritative while every byte in it was
//! reproducible. An operator deciding what was safe to delete had no way to
//! tell the two apart, and the answer is opposite for each.
//!
//! # Reading a record another build wrote
//!
//! That rule lives in [`crate::document`], because the terminal runtime
//! holds the workspace and depends on nothing of UZE's — and a durability
//! rule written in two places is the failure it exists to end. In short:
//! a shape this build knows is **carried across, silently**; setting a
//! record aside is the floor beneath that, not the policy; recovery has a
//! direction, so a record from a newer build is never taken; the shape is
//! read *before* the record; and a record with no shape at all is shape 1.
//!
//! A new document declares its tier by where [`crate::home::UzeHome`] puts
//! it, and — if it is a record — its shape and its ladder by implementing
//! [`crate::document::Shaped`]. Nothing else is needed, and nothing else is
//! allowed: every path UZE owns is named in the map, which
//! `every_path_uze_owns_is_named_in_the_map` fails the build over.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use crate::{Result, UzeError, home::UzeHome};

/// Creates `link` pointing at `target`, or reports that this platform
/// grants UZE no symbolic links to own.
pub fn create_symlink(target: &Path, link: &Path) -> Result<()> {
    uze_platform::fs::symlink(target, link).map_err(|source| {
        if source.kind() == std::io::ErrorKind::Unsupported {
            UzeError::SymlinkUnsupported(link.to_path_buf())
        } else {
            UzeError::Write {
                path: link.to_path_buf(),
                source,
            }
        }
    })
}

pub fn write_atomic(path: &Path, payload: &[u8]) -> Result<()> {
    replace_atomically(path, payload, Mode::Umask, Durability::Synced)
}

/// [`write_atomic`] for a record only its owner may read: the file is
/// created owner-only, so no reader ever finds it published with the
/// umask's mode in between.
pub fn write_atomic_private(path: &Path, payload: &[u8]) -> Result<()> {
    replace_atomically(path, payload, Mode::Private, Durability::Synced)
}

/// [`write_atomic`] for what UZE generates or remembers (`runtime/`,
/// `cache/`): a reader still sees the old file or the new one, never half
/// of either, but nothing waits for the disk. Losing such a file to a
/// crash costs nothing — it is produced or observed again — while the two
/// syncs are most of what the write costs on a slow filesystem.
pub fn write_atomic_unsynced(path: &Path, payload: &[u8]) -> Result<()> {
    replace_atomically(path, payload, Mode::Umask, Durability::Unsynced)
}

/// What mode a replacement is published with.
enum Mode {
    /// Whatever the umask gives a new file.
    Umask,
    /// The mode of the file it replaces.
    Kept(fs::Permissions),
    /// This user's alone.
    Private,
}

/// Whether a replacement waits for the disk before and after it is
/// published.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Durability {
    Synced,
    Unsynced,
}

/// Replaces a file a person owns — an rc file, `AGENTS.md`, `agents.yaml` —
/// without undoing what they chose about it.
///
/// A rename publishes a new inode, so a plain [`write_atomic`] would turn a
/// dotfile manager's symlink into a regular file beside the real one, and
/// an rc file kept at `0600` because it holds a token into one the umask
/// makes readable. The write goes through the link to the file it names,
/// and the new file carries the old one's permissions.
pub fn write_atomic_preserving(path: &Path, payload: &[u8]) -> Result<()> {
    let destination = resolve_symlinks(path)?;
    let permissions = fs::metadata(&destination)
        .ok()
        .map(|metadata| metadata.permissions());
    replace_atomically(
        &destination,
        payload,
        permissions.map_or(Mode::Umask, Mode::Kept),
        Durability::Synced,
    )
}

/// [`write_atomic_preserving`] for a file a project keeps, which may be a
/// link only to somewhere inside `root`.
///
/// A project's files arrive with a clone, so a link among them is the
/// repository's choice, not the operator's: an `AGENTS.md` committed as a
/// link to `../../.bashrc` would otherwise have UZE write a plugin's text
/// into a file nobody asked it to touch. A machine file (an rc file, a
/// harness's own config) keeps following its link wherever it goes; this
/// one is refused, before anything is written, with
/// [`UzeError::ProjectFileEscapes`].
pub fn write_atomic_within(root: &Path, path: &Path, payload: &[u8]) -> Result<()> {
    let destination = contained_destination(root, path)?;
    let permissions = fs::metadata(&destination)
        .ok()
        .map(|metadata| metadata.permissions());
    replace_atomically(
        &destination,
        payload,
        permissions.map_or(Mode::Umask, Mode::Kept),
        Durability::Synced,
    )
}

/// Where a write to the project file `path` lands, refused when that is
/// outside `root`.
pub fn contained_destination(root: &Path, path: &Path) -> Result<PathBuf> {
    let destination = uze_platform::path::resolved(path).map_err(UzeError::write(path))?;
    let root = uze_platform::path::resolved(root).map_err(UzeError::read(root))?;
    if uze_platform::path::is_within(&destination, &root) {
        Ok(destination)
    } else {
        Err(UzeError::ProjectFileEscapes {
            path: path.to_path_buf(),
            target: destination,
        })
    }
}

/// Replaces the directory at `destination` with the one `build` writes,
/// in a single rename, so a reader sees the previous tree or the new one
/// and never a mix: Claude Code reads a directory-marketplace plugin live
/// from its source, and a tree removed and written again in place was a
/// half-written plugin for the length of the write.
///
/// `build` fills a staging directory beside the destination (the same
/// filesystem, so the rename cannot cross devices). A failed build leaves
/// the destination as it was and removes what it staged. What occupies
/// `destination` must be a directory or nothing; anything else is not a
/// tree UZE generated. Staging left by a process that died is removed by
/// the next build of the same destination.
pub fn replace_dir(destination: &Path, build: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parent = destination
        .parent()
        .expect("a generated directory has a parent");
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a generated directory has a UTF-8 name");
    fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
    remove_abandoned_swaps(parent, name);
    let staging = swap_path(parent, name, "staging");
    fs::create_dir(&staging).map_err(UzeError::write(&staging))?;
    let result = build(&staging).and_then(|()| swap_in(&staging, destination, parent, name));
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn swap_in(staging: &Path, destination: &Path, parent: &Path, name: &str) -> Result<()> {
    let write_error = |source| UzeError::Write {
        path: destination.to_path_buf(),
        source,
    };
    match fs::symlink_metadata(destination) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            uze_platform::fs::rename(staging, destination).map_err(write_error)?;
        }
        Err(error) => return Err(write_error(error)),
        Ok(metadata) if !metadata.is_dir() => {
            return Err(UzeError::ManagedEntryConflict(destination.to_path_buf()));
        }
        Ok(_) => {
            if uze_platform::fs::exchange(staging, destination).is_ok() {
                // `staging` now holds the previous tree.
                let _ = fs::remove_dir_all(staging);
            } else {
                let retired = swap_path(parent, name, "retired");
                uze_platform::fs::rename(destination, &retired).map_err(write_error)?;
                if let Err(error) = uze_platform::fs::rename(staging, destination) {
                    let _ = uze_platform::fs::rename(&retired, destination);
                    return Err(write_error(error));
                }
                let _ = fs::remove_dir_all(&retired);
            }
        }
    }
    uze_platform::fs::sync_directory(parent);
    Ok(())
}

/// A hidden sibling of `name` owned by this process: hidden, because it sits
/// inside a harness's discovery root for as long as the build takes.
pub(crate) fn swap_path(parent: &Path, name: &str, role: &str) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    parent.join(format!(
        ".{name}.uze-{role}-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Removes the staging and retired siblings of `name` whose process is
/// gone. One that belongs to a live process is its build in progress.
fn remove_abandoned_swaps(parent: &Path, name: &str) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let prefix = format!(".{name}.uze-");
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(rest) = file_name.to_str().and_then(|n| n.strip_prefix(&prefix)) else {
            continue;
        };
        let pid = rest
            .split_once('-')
            .and_then(|(_, rest)| rest.split('-').next())
            .and_then(|pid| pid.parse::<u32>().ok());
        if pid.is_some_and(|pid| !process_is_alive(pid)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Alive unless the platform says plainly that nothing runs at `pid`: a pid
/// it will not answer for may be somebody's live staging, and is left alone.
fn process_is_alive(pid: u32) -> bool {
    uze_platform::process::alive(pid) != Some(false)
}

/// Where `path` ends up once every symbolic link on the way is followed,
/// including one that dangles: a link to a file not yet created is still
/// the operator saying where that file lives.
fn resolve_symlinks(path: &Path) -> Result<PathBuf> {
    const MAX_HOPS: usize = 40;
    let mut current = path.to_path_buf();
    for _ in 0..MAX_HOPS {
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let target = fs::read_link(&current).map_err(UzeError::write(&current))?;
                current = match current.parent() {
                    Some(parent) if target.is_relative() => parent.join(target),
                    _ => target,
                };
            }
            _ => return Ok(current),
        }
    }
    Err(UzeError::Write {
        path: path.to_path_buf(),
        source: std::io::Error::other("too many levels of symbolic links"),
    })
}

fn replace_atomically(
    path: &Path,
    payload: &[u8],
    mode: Mode,
    durability: Durability,
) -> Result<()> {
    let _span =
        tracing::debug_span!("persistence.write", path = %path.display(), bytes = payload.len())
            .entered();
    let parent = path.parent().expect("UZE state paths have a parent");
    fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
    let temporary = temporary_path(path, parent);
    // Opened outside the fallible block on purpose: the cleanup below
    // removes `temporary`, and this call may only remove a file it created
    // itself.
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    if matches!(mode, Mode::Private) {
        uze_platform::fs::private_file(&mut options);
    }
    let mut file = options
        .open(&temporary)
        .map_err(UzeError::write(&temporary))?;
    let result = (|| {
        if let Mode::Kept(permissions) = mode {
            file.set_permissions(permissions)
                .map_err(UzeError::write(&temporary))?;
        }
        file.write_all(payload)
            .map_err(UzeError::write(&temporary))?;
        if durability == Durability::Synced {
            file.sync_all().map_err(UzeError::write(&temporary))?;
        }
        uze_platform::fs::rename(&temporary, path).map_err(UzeError::write(path))?;
        if durability == Durability::Synced {
            uze_platform::fs::sync_directory(parent);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// A name no other `write_atomic` can be using, for the file `path` is
/// published from by rename.
///
/// The clock alone does not separate two writes of one process — a TUI
/// refresh, a shim launch and a second attached session project the same
/// file concurrently, and the nanosecond they read can be the same one — so
/// a process-wide sequence separates them. Two callers on one temporary name
/// is not a near-miss: the loser of `create_new` deletes the file the winner
/// is about to rename, and the winner fails with a bare `No such file or
/// directory`.
///
/// Public for whatever else publishes into place by rename — a link a
/// harness launch projects — so there is one such name, not two to keep
/// unique.
pub fn temporary_path(path: &Path, parent: &Path) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    // A clock set before the epoch only costs the nonce: the pid and the
    // sequence already make the name unique.
    let nonce = uze_platform::clock::since_epoch().as_nanos();
    parent.join(format!(
        ".{}.{}.{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("state"),
        std::process::id(),
        nonce,
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Process-wide mutation guard for one UZE home.
///
/// The lock is an `flock` on a permanent file, exactly as the workspace's
/// task store (`uze_workspace::task::locked`) holds its own document: the
/// file always exists and is never unlinked, and what is held is the kernel's advisory
/// lock on this process's open descriptor. That is what makes it both
/// atomic and self-releasing — `Drop` does not run on `^C`, on `SIGKILL` or
/// on an abort, and nothing in UZE installs a signal handler to make it, but
/// the kernel closes every descriptor of a process that dies however it
/// dies. An interrupted `uze install` therefore leaves no debris to reclaim,
/// and there is no window in which two acquirers can both judge a holder
/// dead and both take the lock.
///
/// The holder's pid is still written into the file, for one reason only: to
/// name who is blocking in the error message. Nothing decides anything by
/// it, which also keeps the guard out of the PID-namespace hole a
/// bind-mounted `$UZE_HOME` in a container opens, and out of PID reuse.
pub struct MutationLock {
    _lock: FileLock,
}

impl MutationLock {
    pub fn acquire(home: &UzeHome) -> Result<Self> {
        home.ensure_layout()?;
        let path = home.mutation_lock_path();
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(UzeError::write(&path))?;
        match try_lock_exclusive_briefly(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                // Read rather than trusted: the pid is display only, and a
                // holder that has not written its own yet simply goes
                // unnamed.
                return Err(UzeError::MutationInProgress {
                    pid: recorded_pid(&path),
                    path,
                });
            }
            Err(source) => return Err(UzeError::Write { path, source }),
        }
        // Only now that the lock is held, so no reader can see a half-written
        // pid belonging to nobody. A failed write costs the next contender a
        // name, never the lock itself. No fsync: the question the pid answers
        // is who to go and look at, and no process outlives the page cache.
        let _ = file.set_len(0);
        let _ = writeln!(file, "pid={}", std::process::id());
        let lock = Self {
            _lock: FileLock { file },
        };
        // Every mutation passes here, so this is where a machine still on
        // the layout before `sources/` is carried across: once, held.
        crate::package::earlier::carry_into_sources(home)?;
        Ok(lock)
    }
}

fn recorded_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path)
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("pid=")?.trim().parse().ok())
}

/// How long a contended lock is retried before it is reported as held.
///
/// A holder killed outright never unlocks, and a child it was spawning may
/// carry a copy of the descriptor until its `exec` closes it. A genuine
/// holder is another UZE process that keeps the lock for the whole command,
/// which this budget never masks. A guard that was dropped needs no grace:
/// see [`FileLock`].
const CONTENTION_GRACE: Duration = Duration::from_millis(25);
const CONTENTION_POLL: Duration = Duration::from_millis(2);

fn try_lock_exclusive_briefly(file: &File) -> std::io::Result<()> {
    let deadline = Instant::now() + CONTENTION_GRACE;
    loop {
        match try_lock_exclusive(file) {
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(CONTENTION_POLL);
            }
            outcome => return outcome,
        }
    }
}

/// An exclusive lock on a file `UzeHome` names, held for one
/// read-modify-write of something two processes rewrite. Releasing it is
/// dropping this; a process that dies releases it with its descriptors.
pub struct FileLock {
    file: File,
}

/// Unlocked rather than left to the close: a `flock` belongs to the open
/// file description, and a `fork` on any thread copies every descriptor into
/// the child until its `exec` closes them. Closing ours alone leaves the lock
/// held by that child for as long as a loaded machine keeps it from running;
/// unlocking ends it through every copy.
impl Drop for FileLock {
    fn drop(&mut self) {
        uze_platform::lock::unlock(&self.file);
    }
}

impl FileLock {
    /// Waits up to `patience` for the lock at `path`, asking again every
    /// `retry`. Waiting longer is [`UzeError::MutationInProgress`], never a
    /// write without it.
    pub fn acquire(path: &Path, patience: Duration, retry: Duration) -> Result<Self> {
        let parent = path.parent().expect("UZE state paths have a parent");
        fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
        // Readable or writable, not append-only: Windows refuses to lock a
        // handle that may only append.
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(UzeError::write(path))?;
        let started = Instant::now();
        while let Err(error) = try_lock_exclusive(&file) {
            if error.kind() != std::io::ErrorKind::WouldBlock {
                return Err(UzeError::Write {
                    path: path.to_path_buf(),
                    source: error,
                });
            }
            if started.elapsed() >= patience {
                // `flock` names no holder, so the pid is genuinely unknown
                // here rather than merely unread.
                return Err(UzeError::MutationInProgress {
                    path: path.to_path_buf(),
                    pid: None,
                });
            }
            std::thread::sleep(retry);
        }
        Ok(Self { file })
    }
}

/// Takes an exclusive advisory lock on `file` without waiting: a held lock
/// is `WouldBlock`, and the lock lasts as long as the file stays open.
pub fn try_lock_exclusive(file: &File) -> std::io::Result<()> {
    uze_platform::lock::try_lock(file, uze_platform::lock::Mode::Exclusive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mutation_leaves_a_record_where_the_floor_release_reads_it() {
        let home = UzeHome::at(uze_testkit::temp::scratch("mutation-no-carry").join("uze"));
        fs::create_dir_all(home.state_dir()).unwrap();
        fs::write(home.retired_release_path(), "{}").unwrap();

        let _held = MutationLock::acquire(&home).unwrap();

        assert!(home.retired_release_path().is_file());
    }

    fn siblings(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_replaced_directory_holds_only_the_new_tree() {
        let root = uze_testkit::temp::scratch("replace-dir");
        let destination = root.join("flow@market");
        fs::create_dir_all(destination.join("skills/old")).unwrap();
        fs::write(destination.join("skills/old/SKILL.md"), "old").unwrap();

        replace_dir(&destination, |staging| {
            fs::create_dir_all(staging.join("skills/new")).unwrap();
            fs::write(staging.join("skills/new/SKILL.md"), "new").unwrap();
            Ok(())
        })
        .unwrap();

        assert!(!destination.join("skills/old").exists());
        assert_eq!(
            fs::read_to_string(destination.join("skills/new/SKILL.md")).unwrap(),
            "new"
        );
        assert_eq!(siblings(&root), ["flow@market"]);
    }

    #[test]
    fn a_failed_build_keeps_the_previous_tree_and_leaves_no_staging() {
        let root = uze_testkit::temp::scratch("replace-dir-failure");
        let destination = root.join("flow@market");
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("plugin.json"), "{}").unwrap();

        let outcome = replace_dir(&destination, |staging| {
            fs::write(staging.join("partial"), "x").unwrap();
            Err(UzeError::ExposureUnavailable("refused".to_owned()))
        });

        assert!(outcome.is_err());
        assert_eq!(
            fs::read_to_string(destination.join("plugin.json")).unwrap(),
            "{}"
        );
        assert_eq!(siblings(&root), ["flow@market"]);
    }

    #[test]
    fn a_directory_is_created_when_nothing_was_there() {
        let root = uze_testkit::temp::scratch("replace-dir-fresh");
        let destination = root
            .join("skills")
            .join(crate::path::file_name_for("flow:review"));
        replace_dir(&destination, |staging| {
            fs::write(staging.join("SKILL.md"), "body").unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(destination.join("SKILL.md")).unwrap(),
            "body"
        );
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn something_other_than_a_directory_is_never_replaced() {
        let root = uze_testkit::temp::scratch("replace-dir-conflict");
        fs::create_dir_all(root.join("elsewhere")).unwrap();
        let destination = root.join(crate::path::file_name_for("flow:review"));
        std::os::unix::fs::symlink(root.join("elsewhere"), &destination).unwrap();

        let outcome = replace_dir(&destination, |_| Ok(()));

        assert!(matches!(outcome, Err(UzeError::ManagedEntryConflict(_))));
        assert!(destination.is_symlink());
        assert_eq!(siblings(&root), ["elsewhere", "flow:review"]);
    }

    #[test]
    fn staging_left_by_a_dead_process_is_removed_and_a_live_one_kept() {
        let root = uze_testkit::temp::scratch("replace-dir-abandoned");
        let dead = root.join(format!(".flow.uze-staging-{}-0", u32::MAX / 2));
        let live = root.join(format!(".flow.uze-staging-{}-99", std::process::id()));
        fs::create_dir_all(&dead).unwrap();
        fs::create_dir_all(&live).unwrap();

        replace_dir(&root.join("flow"), |_| Ok(())).unwrap();

        assert!(!dead.exists());
        assert!(live.exists());
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_preserving_write_goes_through_a_symlink_and_keeps_the_mode() {
        use std::os::unix::fs::PermissionsExt;

        let root = uze_testkit::temp::scratch("preserving-write");
        let dotfiles = root.join("dotfiles");
        fs::create_dir_all(&dotfiles).unwrap();
        let real = dotfiles.join("zshrc");
        fs::write(&real, "export TOKEN=secret\n").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        let link = root.join(".zshrc");
        std::os::unix::fs::symlink("dotfiles/zshrc", &link).unwrap();

        write_atomic_preserving(&link, b"export TOKEN=secret\nexport PATH=x\n").unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(&real).unwrap(),
            "export TOKEN=secret\nexport PATH=x\n"
        );
        assert_eq!(
            fs::metadata(&real).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = fs::remove_dir_all(root);
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_preserving_write_through_a_dangling_symlink_creates_its_target() {
        let root = uze_testkit::temp::scratch("preserving-dangling");
        fs::create_dir_all(root.join("dotfiles")).unwrap();
        let link = root.join("AGENTS.md");
        std::os::unix::fs::symlink(root.join("dotfiles/AGENTS.md"), &link).unwrap();

        write_atomic_preserving(&link, b"hello").unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(root.join("dotfiles/AGENTS.md")).unwrap(), b"hello");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_private_write_publishes_the_payload() {
        let root = uze_testkit::temp::scratch("write-private");
        let path = root.join("state").join("token.json");
        write_atomic_private(&path, b"secret").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"secret");
        let _ = fs::remove_dir_all(root);
    }

    /// Only a platform that grants no links reads as one: any other failure
    /// is the write that failed.
    // Unix always grants a link, so a refusal here is the write failing;
    // Windows without developer mode would answer any link as unsupported.
    #[cfg(unix)]
    #[test]
    fn a_link_that_cannot_be_written_is_a_write_error() {
        let root = uze_testkit::temp::scratch("symlink-write-error");
        let outcome = create_symlink(&root.join("target"), &root.join("absent").join("link"));
        assert!(
            matches!(outcome, Err(UzeError::Write { .. })),
            "{outcome:?}"
        );
    }

    #[test]
    fn lock_blocks_a_concurrent_mutation_attempt() {
        let root = uze_testkit::temp::scratch("lock");
        let home = UzeHome::at(&root);
        let first = MutationLock::acquire(&home).unwrap();
        // `flock` is held by the open descriptor, not by the process, so a
        // second acquirer in this very process is refused exactly as another
        // process would be — and is told whose lock it is.
        assert!(matches!(
            MutationLock::acquire(&home),
            Err(UzeError::MutationInProgress { pid: Some(pid), .. }) if pid == std::process::id()
        ));
        drop(first);
        MutationLock::acquire(&home).unwrap();
        let _ = fs::remove_dir_all(root);
    }

    /// A child between its `fork` and its `exec` carries a copy of every
    /// descriptor of this process, and close-on-exec has not fired yet. One
    /// forked while a guard was held must not keep the lock past the guard.
    // Forks a process, as only Unix does.
    #[cfg(unix)]
    #[test]
    fn a_dropped_guard_is_free_while_a_child_forked_under_it_has_not_execed() {
        use std::os::fd::AsRawFd;
        use std::os::unix::process::CommandExt;

        let root = uze_testkit::temp::scratch("lock-forked");
        let home = UzeHome::at(&root);
        let file_lock = root.join("record.lock");
        let (mut forked, says_forked) = std::io::pipe().unwrap();
        let (may_exec, lets_exec) = std::io::pipe().unwrap();

        let mutation = MutationLock::acquire(&home).unwrap();
        let record = FileLock::acquire(&file_lock, Duration::ZERO, Duration::ZERO).unwrap();
        let (says, waits, lets) = (
            says_forked.as_raw_fd(),
            may_exec.as_raw_fd(),
            lets_exec.as_raw_fd(),
        );
        let mut command = std::process::Command::new("true");
        // SAFETY: only `write`, `close` and `read`, all async-signal-safe.
        unsafe {
            command.pre_exec(move || {
                let mut byte = 0u8;
                libc::write(says, (&raw const byte).cast(), 1);
                // The child's own copy of the writing end, without which the
                // read below would never see it closed.
                libc::close(lets);
                libc::read(waits, (&raw mut byte).cast(), 1);
                Ok(())
            });
        }
        let (mutation_again, record_again) = std::thread::scope(|scope| {
            let child = scope.spawn(move || command.status());
            std::io::Read::read_exact(&mut forked, &mut [0u8; 1]).unwrap();
            drop(mutation);
            drop(record);
            let answers = (
                MutationLock::acquire(&home).map(drop),
                FileLock::acquire(&file_lock, Duration::ZERO, Duration::ZERO).map(drop),
            );
            drop(lets_exec);
            assert!(child.join().unwrap().unwrap().success());
            answers
        });

        mutation_again.expect("the mutation lock its guard let go of");
        record_again.expect("the file lock its guard let go of");
        let _ = fs::remove_dir_all(root);
    }

    /// A lock file left on disk by an interrupted run is not a lock: the
    /// file is permanent and never unlinked, so the only thing that blocks
    /// is a descriptor somebody still holds. A stale file must therefore
    /// never be the end of mutating this home.
    #[test]
    fn a_lock_file_nobody_holds_is_not_a_lock() {
        let root = uze_testkit::temp::scratch("lock-stale");
        let home = UzeHome::at(&root);
        home.ensure_layout().unwrap();
        let path = home.state_dir().join("mutation.lock");
        fs::write(&path, b"pid=999999\n").unwrap();

        let taken = MutationLock::acquire(&home).expect("a lock file nobody holds is free");
        assert_eq!(
            recorded_pid(&path),
            Some(std::process::id()),
            "the lock names whoever actually holds it now"
        );
        drop(taken);
        assert!(path.exists(), "the lock file is permanent");
        let _ = fs::remove_dir_all(root);
    }

    /// A lock file that never received its pid names nobody, and a lock
    /// naming nobody still has to be acquirable — and refusable.
    #[test]
    fn a_lock_with_no_recorded_holder_still_answers() {
        let root = uze_testkit::temp::scratch("lock-headless");
        let home = UzeHome::at(&root);
        home.ensure_layout().unwrap();
        fs::write(home.state_dir().join("mutation.lock"), b"").unwrap();

        let held = MutationLock::acquire(&home).expect("a lock naming nobody is free");
        drop(held);
        let _ = fs::remove_dir_all(root);
    }

    /// The race the reclaim-and-recreate dance lost: two acquirers both
    /// judging a stale file's holder dead both unlinked it and both
    /// re-created it, so both believed they held the lock — two concurrent
    /// `uze install` runs rewriting the Store, the ledger and every harness
    /// config at once (reproduced 5/200), while 190/200 of the ordinary
    /// case was misreported as `No such file or directory`.
    ///
    /// `flock` is held per open file description, so two threads opening the
    /// file separately race exactly as two processes do.
    #[test]
    fn two_acquirers_racing_on_a_stale_lock_never_both_win() {
        const TRIALS: usize = 200;

        let root = uze_testkit::temp::scratch("lock-race");
        let home = UzeHome::at(&root);
        home.ensure_layout().unwrap();
        let path = home.state_dir().join("mutation.lock");

        for trial in 0..TRIALS {
            fs::write(&path, b"pid=999999\n").unwrap();
            let start = std::sync::Barrier::new(2);
            let (won, refused) = std::thread::scope(|scope| {
                let one = scope.spawn(|| {
                    start.wait();
                    MutationLock::acquire(&home)
                });
                let two = scope.spawn(|| {
                    start.wait();
                    MutationLock::acquire(&home)
                });
                // Both held until both have answered: a winner that released
                // before its rival asked would make the rival's success mean
                // nothing.
                let outcomes = [one.join().unwrap(), two.join().unwrap()];
                (
                    outcomes.iter().filter(|outcome| outcome.is_ok()).count(),
                    outcomes
                        .iter()
                        .filter(|outcome| {
                            matches!(outcome, Err(UzeError::MutationInProgress { .. }))
                        })
                        .count(),
                )
            });
            assert_eq!(
                won, 1,
                "trial {trial}: {won} acquirers believed they held the lock"
            );
            assert_eq!(
                refused, 1,
                "trial {trial}: the loser was told something other than \
                 \"another mutation is in progress\""
            );
        }
        let _ = fs::remove_dir_all(root);
    }

    /// The case `Drop` cannot cover: a holder killed outright. The kernel
    /// closes its descriptors, so the lock is free for the next process with
    /// nothing to reclaim and nobody to ask about a pid.
    // Signals a process, as only Unix does.
    #[cfg(unix)]
    #[test]
    fn a_holder_killed_outright_releases_the_lock() {
        use std::os::fd::AsRawFd;

        let root = uze_testkit::temp::scratch("lock-killed");
        let home = UzeHome::at(&root);
        home.ensure_layout().unwrap();
        let path = home.state_dir().join("mutation.lock");

        // A real second process holding the real lock. It inherits an open
        // descriptor and takes the `flock` itself; only raw syscalls run in
        // the child, since after `fork` in a threaded process nothing else
        // is safe to call.
        let held = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .unwrap();
        let mut took = [0 as libc::c_int; 2];
        assert_eq!(unsafe { libc::pipe(took.as_mut_ptr()) }, 0);
        let highest_descriptor = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) }.clamp(256, 65_536);
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork failed");
        if child == 0 {
            unsafe {
                // No `exec` follows, so `O_CLOEXEC` never fires: without this
                // the child would keep every lock the other tests of this
                // process hold at the instant of the fork, for as long as it
                // lives.
                for descriptor in 3..highest_descriptor as libc::c_int {
                    if descriptor != held.as_raw_fd() && descriptor != took[1] {
                        libc::close(descriptor);
                    }
                }
                let answer = [u8::from(libc::flock(held.as_raw_fd(), libc::LOCK_EX) == 0)];
                libc::write(took[1], answer.as_ptr().cast(), 1);
                loop {
                    libc::pause();
                }
            }
        }
        // Killed and reaped however this test ends: a failed assertion
        // below would otherwise leave the child holding the lock forever.
        struct Holder(libc::pid_t);
        impl Drop for Holder {
            fn drop(&mut self) {
                unsafe {
                    libc::kill(self.0, libc::SIGKILL);
                    libc::waitpid(self.0, std::ptr::null_mut(), 0);
                }
            }
        }
        let holder = Holder(child);
        unsafe { libc::close(took[1]) };
        let mut answer = [0u8; 1];
        assert_eq!(
            unsafe { libc::read(took[0], answer.as_mut_ptr().cast(), 1) },
            1
        );
        assert_eq!(answer[0], 1, "the child never took the lock");
        // The child's descriptor is a dup of this one; the lock outlives our
        // close and dies with the child.
        drop(held);
        unsafe { libc::close(took[0]) };

        assert!(matches!(
            MutationLock::acquire(&home),
            Err(UzeError::MutationInProgress { .. })
        ));

        drop(holder);
        MutationLock::acquire(&home).expect("a killed holder's lock is free");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn write_atomic_creates_parent_and_is_idempotent() {
        let root = uze_testkit::temp::scratch("write-atomic");
        let path = root.join("a/b/state.json");
        write_atomic(&path, b"first").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        // No temp files left behind.
        assert!(
            !fs::read_dir(root.join("a/b")).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
        );

        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        let _ = fs::remove_dir_all(root);
    }

    /// A temporary name must carry a discriminator the clock does not
    /// supply. Two callers reading the same nanosecond is the whole failure
    /// — one deletes the file the other is about to rename — and it is a
    /// race no test can schedule on demand, so what is asserted here is the
    /// part that makes it impossible: consecutive names differ in a field
    /// that is not the timestamp.
    #[test]
    fn every_temporary_is_a_name_of_its_own() {
        let root = uze_testkit::temp::scratch("write-atomic-naming");
        let path = root.join("state.json");

        // `.state.json.<pid>.<nanos>.<sequence>.tmp`
        let sequence_of = |name: &Path| {
            name.file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".tmp"))
                .and_then(|name| name.rsplit('.').next())
                .expect("a temporary name ends in `.<sequence>.tmp`")
                .to_owned()
        };
        let first = temporary_path(&path, &root);
        let second = temporary_path(&path, &root);

        assert_ne!(
            sequence_of(&first),
            sequence_of(&second),
            "two temporaries told apart by the clock alone: {first:?} vs {second:?}"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// Two writers of one file are a normal moment, not an edge case: a
    /// TUI refresh, a shim launch and a second attached session all project
    /// the same `CLAUDE.md`. Each must end with the whole payload of *some*
    /// writer and an error from none — the failure this guards is a writer
    /// deleting the temporary of another and losing the rename to a bare
    /// `No such file or directory`.
    #[test]
    fn concurrent_writers_of_one_path_all_succeed() {
        let root = uze_testkit::temp::scratch("write-atomic-concurrent");
        let path = root.join("state.json");
        let payloads: Vec<Vec<u8>> = (0..8).map(|writer| vec![b'a' + writer; 4096]).collect();

        std::thread::scope(|scope| {
            for payload in &payloads {
                let path = &path;
                scope.spawn(move || {
                    write_atomic(path, payload).expect("a racing write must not fail")
                });
            }
        });

        // Whole, never a mix of two writers: `rename` is what publishes.
        let written = fs::read(&path).unwrap();
        assert!(
            payloads.contains(&written),
            "the published file must be one writer's payload in full"
        );
        assert!(
            !fs::read_dir(&root).unwrap().any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")),
            "no temporary may outlive its writer"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mutation_lock_is_released_on_drop_and_allows_reacquire() {
        let root = uze_testkit::temp::scratch("lock-drop");
        let home = UzeHome::at(&root);
        {
            let _guard = MutationLock::acquire(&home).unwrap();
            assert!(home.state_dir().join("mutation.lock").exists());
        }
        // Dropped — the file stays (it is the lock's permanent home) and a
        // new acquire must succeed on it.
        assert!(home.state_dir().join("mutation.lock").exists());
        MutationLock::acquire(&home).unwrap();
        let _ = fs::remove_dir_all(root);
    }
}
