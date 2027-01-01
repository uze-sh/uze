//! One transport for speaking to the Git binary.
//!
//! Not a domain: nothing here knows what a worktree, a checkout, or a diff
//! view is.
//!
//! # Why a crate rather than a module in `uze-core`
//!
//! Not because Git is peripheral — it is essential — but because of which
//! way the dependencies run. The domain needs it, and so do two callers
//! that may not name the domain: the workspace client's extension host,
//! which is how an extension reaches Git (presentation never names
//! `uze-core`, an enforced rule), and `uze-testkit`, which would form a
//! cycle, since `uze-core` dev-depends on it. A leaf that depends on no
//! other crate of the workspace is the only position all of them can share.
//!
//! What it owns is the part every caller was reinventing — how the process
//! is spawned, what environment it inherits, and what a non-zero exit
//! means.
//!
//! # Why a non-zero exit is not an error
//!
//! Two callers grew two incompatible conventions. `worktree` treated any
//! non-zero exit as failure; the diff view treated `1` as success, because
//! `git diff --no-index` uses it for "there are differences". Both were right for
//! their own command and wrong for the other's, and a third caller would
//! have had to guess again — `git rebase` exits 1 on a conflict, which is a
//! state, and `git rev-parse --verify --quiet` exits 1 for "no such ref",
//! which is an answer.
//!
//! So this layer does not decide. It reports what Git said and lets the
//! caller — which knows the subcommand it asked for — classify it.
//! [`Output::successful`] is there for the common case where non-zero
//! really is a failure.
//!
//! # Reads and writes are separate on purpose
//!
//! [`write`] takes the repository write lock; [`read`] never does. The
//! lock lives here and nowhere else because a lock is worthless if a
//! second module can spawn Git around it, and every call site has already
//! declared which side it is on — so a status view never blocks behind a
//! rebase.
//!
//! # The write lock
//!
//! Linked worktrees share one `.git`: `packed-refs`, branch creation,
//! `worktree add`, `prune`, `fetch`, `rebase` and `merge` are not safe
//! against each other, and the operator may have another UZE or a bare
//! `git` running. The lock is therefore inter-process — a `flock` on
//! `<common dir>/uze-write.lock`, keyed on the repository's common
//! directory so a write from inside any worktree of a repository contends
//! with every other — and it is reentrant on the thread that holds it, so
//! [`locked`] can make several writes one critical section. The kernel
//! releases a `flock` when its holder dies, so a lock left by a crashed
//! process costs nothing to reclaim. A directory that is not a repository
//! has no common directory and no lock, which is how `git init` runs.

use std::{
    io,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

mod hardening;
mod lock;
pub mod repository;

use hardening::{Side, reaches_a_remote};

/// How long a write waits for the lock before giving up. Long enough for a
/// rebase or a fetch in another process, short enough that a hung holder
/// is reported rather than waited on forever.
pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a command that talks to a remote may run. A stalled connection
/// otherwise holds the write lock — and every write queued behind it —
/// for as long as the network cares to stay silent; this is generous
/// enough that a large push over a slow link is never the one cut off.
pub const NETWORK_TIMEOUT: Duration = Duration::from_secs(600);

/// Git could not be run at all. A Git that ran and disagreed with the
/// caller is an [`Output`], not this.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpawnError(pub(crate) String);

impl std::fmt::Display for SpawnError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SpawnError {}

/// What Git said.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Output {
    /// `None` when the process was terminated by a signal, which is never
    /// an answer to anything.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn is_success(&self) -> bool {
        self.code == Some(0)
    }

    /// Stdout when Git exited zero, trimmed stderr otherwise — the shape a
    /// caller wants when non-zero genuinely means failure for the
    /// subcommand it ran.
    pub fn successful(self) -> Result<String, String> {
        if self.is_success() {
            Ok(self.stdout)
        } else {
            Err(self.stderr.trim().to_owned())
        }
    }

    /// Stdout when Git exited zero or with one of `answers`. For a
    /// subcommand whose non-zero exit is an answer rather than a failure —
    /// `diff --no-index` reporting differences, `rev-parse --verify
    /// --quiet` reporting a missing ref.
    pub fn or_exit(self, answers: &[i32]) -> Result<String, String> {
        if self.is_success() || self.code.is_some_and(|code| answers.contains(&code)) {
            Ok(self.stdout)
        } else {
            Err(self.stderr.trim().to_owned())
        }
    }
}

/// A path as Git printed it, in this platform's spelling (Git for Windows
/// prints `C:/x/y`).
pub fn native_path(printed: &str) -> std::path::PathBuf {
    uze_platform::path::from_tool_output(printed)
}

/// Runs a Git command that only observes. Never takes the repository write
/// lock, and asks Git not to take its own optional index lock either, so a
/// status view cannot block behind — or interfere with — a write in
/// another checkout of the same repository.
///
/// A read is also how UZE looks at a directory it did not make — a
/// slot an agent works in, a project unpacked from somewhere — so it runs
/// nothing that directory's configuration names: no file-system monitor,
/// no hook, no external diff or text conversion, and no bare repository
/// found by walking up from `root` rather than asked for by name. A diff
/// therefore shows a file's own bytes even where the operator configured a
/// conversion for it: the price of looking without running anything.
pub fn read(root: &Path, args: &[&str]) -> Result<Output, SpawnError> {
    read_at(root, None, args)
}

/// A work tree with the Git directory its caller already resolved for it.
/// Git is handed both, so it never discovers a repository from the work
/// tree's own `.git`: whoever works in that tree can repoint it between
/// the caller's check of it and Git's start.
#[derive(Clone, Copy, Debug)]
pub struct Pinned<'a> {
    pub work_tree: &'a Path,
    pub git_dir: &'a Path,
}

/// [`read`] run in `root` against the repository `pinned` names.
pub fn read_pinned(root: &Path, pinned: Pinned<'_>, args: &[&str]) -> Result<Output, SpawnError> {
    read_at(root, Some(pinned), args)
}

fn read_at(root: &Path, pinned: Option<Pinned<'_>>, args: &[&str]) -> Result<Output, SpawnError> {
    let hardened = hardened_read(args);
    let mut command = prepared(root, pinned, &hardened, Side::Read)?;
    command.env("GIT_OPTIONAL_LOCKS", "0");
    run(command, &hardened)
}

/// The settings every read carries, beyond what every invocation does.
/// `core.hooksPath` is completed with the platform's null device, which
/// holds no hook of any name. `diff.ignoreSubmodules=dirty` keeps `status`
/// and `diff` from descending into a submodule's work tree: a nested
/// repository committed as a gitlink carries its own `.git`, whose
/// configuration is whoever made it, and Git would run its filters there.
const READ_SETTINGS: &[(&str, &str)] = &[
    ("core.hooksPath", uze_platform::fs::NULL_DEVICE),
    ("safe.bareRepository", "explicit"),
    ("diff.ignoreSubmodules", "dirty"),
];

/// The subcommands that would hand content to a program the repository's
/// configuration names — `diff.external`, a `diff.<driver>.textconv` —
/// unless told not to.
const DIFF_FAMILY: &[&str] = &["diff", "log", "show"];

/// `args` with `--no-ext-diff --no-textconv` placed right after a
/// [`DIFF_FAMILY`] subcommand, where Git reads them as its options.
fn hardened_read<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let mut hardened = Vec::with_capacity(args.len() + 2);
    let mut remaining = args.iter();
    while let Some(argument) = remaining.next() {
        hardened.push(*argument);
        match *argument {
            "-c" | "-C" | "--git-dir" | "--work-tree" | "--namespace" => {
                hardened.extend(remaining.next());
            }
            option if option.starts_with('-') => {}
            subcommand => {
                if DIFF_FAMILY.contains(&subcommand) {
                    hardened.extend(["--no-ext-diff", "--no-textconv"]);
                }
                hardened.extend(remaining);
                break;
            }
        }
    }
    hardened
}

/// Runs a Git command that changes the repository, under the repository
/// write lock, waiting up to [`DEFAULT_WRITE_TIMEOUT`] for it.
///
/// Like a read, a write runs nothing the repository's configuration names:
/// no hook, no file-system monitor, and no filter, merge driver, signing
/// program or transport the repository set rather than the operator (see
/// the `hardening` module). A hook the operator wants before a delivery is
/// the project's approved `workspace.gate`.
pub fn write(root: &Path, args: &[&str]) -> Result<Output, SpawnError> {
    write_within(root, args, DEFAULT_WRITE_TIMEOUT)
}

/// [`write`] with an explicit bound on how long to wait for the lock. A
/// wait that runs out is a [`SpawnError`] naming the lock, since Git never
/// ran.
pub fn write_within(root: &Path, args: &[&str], timeout: Duration) -> Result<Output, SpawnError> {
    write_at(root, None, args, timeout)
}

/// [`write`] run in `root` against the repository `pinned` names.
pub fn write_pinned(root: &Path, pinned: Pinned<'_>, args: &[&str]) -> Result<Output, SpawnError> {
    write_at(root, Some(pinned), args, DEFAULT_WRITE_TIMEOUT)
}

fn write_at(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    args: &[&str],
    timeout: Duration,
) -> Result<Output, SpawnError> {
    let _held = lock::acquire(root, timeout)?;
    run(prepared(root, pinned, args, Side::Write)?, args)
}

/// [`write`] for a command that reads its input rather than its
/// arguments — `git apply` taking a patch, the one write whose subject is
/// too big to be an argument at all.
///
/// The stdin every other entry point nulls on purpose (a command that
/// stops to ask for a credential never gets an answer) is opened for
/// exactly this, and closed the moment the input is written, so a Git
/// that waits for more input meets the end of it rather than a terminal.
pub fn write_with_stdin(root: &Path, args: &[&str], input: &str) -> Result<Output, SpawnError> {
    write_with_stdin_at(root, None, args, input)
}

/// [`write_with_stdin`] run in `root` against the repository `pinned` names.
pub fn write_pinned_with_stdin(
    root: &Path,
    pinned: Pinned<'_>,
    args: &[&str],
    input: &str,
) -> Result<Output, SpawnError> {
    write_with_stdin_at(root, Some(pinned), args, input)
}

fn write_with_stdin_at(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    args: &[&str],
    input: &str,
) -> Result<Output, SpawnError> {
    use std::io::Write;

    let _held = lock::acquire(root, DEFAULT_WRITE_TIMEOUT)?;
    let mut command = prepared(root, pinned, args, Side::Write)?;
    command.stdin(Stdio::piped());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    count_one_started();
    let mut child = command.spawn().map_err(describe_spawn_failure)?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let input = input.to_owned();
    // Fed from its own thread while this one drains stdout and stderr: a
    // Git that answers before it has read everything would otherwise fill
    // its output pipe and wait on us while we wait on it. The pipe closes
    // when the thread ends, and a `git apply` reads until end of input.
    let feeder = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().map_err(describe_spawn_failure)?;
    feeder
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("the input writer panicked")))
        .map_err(describe_spawn_failure)?;
    Ok(Output {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// [`write`] with variables set for this one command. For a write whose
/// result must not depend on the moment it ran — an object written only to
/// be compared, which a pinned date makes the same object every time.
pub fn write_with_env(
    root: &Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<Output, SpawnError> {
    write_with_env_at(root, None, args, env)
}

/// [`write_with_env`] run in `root` against the repository `pinned` names.
pub fn write_pinned_with_env(
    root: &Path,
    pinned: Pinned<'_>,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<Output, SpawnError> {
    write_with_env_at(root, Some(pinned), args, env)
}

fn write_with_env_at(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<Output, SpawnError> {
    let _held = lock::acquire(root, DEFAULT_WRITE_TIMEOUT)?;
    let mut command = prepared(root, pinned, args, Side::Write)?;
    command.envs(env.iter().copied());
    run(command, args)
}

/// What Git said where its output is an object's bytes, which nothing says
/// are text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawOutput {
    /// As [`Output::code`].
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// [`write`] for a commit read or written byte for byte: `input` is given
/// on stdin as it is, and the command is ended once it runs past `limit`,
/// since writing one can wait for the person's signing key.
///
/// `GPG_TTY` names a terminal this command does not have: a locked key
/// would draw its question over whatever that terminal is showing.
pub fn write_raw(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    args: &[&str],
    env: &[(&str, &str)],
    input: &[u8],
    limit: Duration,
) -> Result<RawOutput, SpawnError> {
    let _held = lock::acquire(root, DEFAULT_WRITE_TIMEOUT)?;
    let mut command = prepared(root, pinned, args, Side::Write)?;
    command.envs(env.iter().copied()).env_remove("GPG_TTY");
    run_raw_within(command, Some(input.to_vec()), limit)
}

/// Where [`fetch_private`] puts what it fetched: refs no other write in
/// the workspace names, which is what lets that fetch skip the lock.
pub const PRIVATE_REFS: &str = "refs/uze/";

/// Fetches `source` from `remote` into `refs/uze/<name>` without the
/// repository write lock, for a fetch that runs on a clock.
///
/// A fetch spends seconds on the network and an instant writing, and
/// under the lock every write in the repository — a placement's prune, a
/// delivery — waited out the seconds. What makes the lock unnecessary
/// here is what the fetch writes: objects, which Git adds atomically and
/// which nothing removes while they are fresh, and one ref nobody else
/// writes. `FETCH_HEAD` and automatic maintenance, the two shared things a
/// fetch would otherwise touch, are switched off. The caller moves the ref
/// anyone else reads, under the lock, once this returns.
pub fn fetch_private(
    root: &Path,
    remote: &str,
    source: &str,
    name: &str,
) -> Result<Output, SpawnError> {
    let refspec = format!("+{source}:{PRIVATE_REFS}{name}");
    let args = [
        "-c",
        "gc.auto=0",
        "-c",
        "maintenance.auto=false",
        "fetch",
        "--quiet",
        "--no-write-fetch-head",
        "--no-tags",
        "--",
        remote,
        &refspec,
    ];
    run(prepared(root, None, &args, Side::Write)?, &args)
}

/// Runs `body` with the repository write lock held throughout, so the
/// writes it makes — through [`write`], which re-enters the lock on this
/// thread — form one critical section: a prune, a name check and a
/// `worktree add` that no other process can interleave with.
pub fn locked<R>(
    root: &Path,
    timeout: Duration,
    body: impl FnOnce() -> R,
) -> Result<R, SpawnError> {
    let _held = lock::acquire(root, timeout)?;
    Ok(body())
}

/// The command `args` run as on `side`: carrying what every invocation
/// does, and, where the command can reach a program the configuration
/// names, the answer to every such program the repository itself sets.
fn prepared(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    args: &[&str],
    side: Side,
) -> Result<Command, SpawnError> {
    let side_settings: &[(&str, &str)] = match side {
        Side::Read => READ_SETTINGS,
        Side::Write => &[],
    };
    let overrides = match hardening::reach_of(args) {
        hardening::Reach::Nothing => hardening::Overrides::default(),
        reach => {
            let listing = program_keys(root, pinned)?;
            let ssh_program = std::env::var("GIT_SSH").ok();
            hardening::overrides_for(&listing, args, reach, side, ssh_program.as_deref())
                .map_err(SpawnError)?
        }
    };
    let settings: Vec<String> = side_settings
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .chain(overrides.settings.iter().cloned())
        .collect();
    Ok(base_command_with(
        root,
        pinned,
        &settings,
        &overrides.placed(args),
    ))
}

/// Which of the keys that name a program are set, with the scope each was
/// set in. A Git that cannot say refuses the command it was asked for: a
/// configuration nobody could read is not one known to run nothing.
fn program_keys(root: &Path, pinned: Option<Pinned<'_>>) -> Result<String, SpawnError> {
    let args = [
        "config",
        "-z",
        "--show-scope",
        "--get-regexp",
        hardening::PROGRAM_KEYS,
    ];
    let settings: Vec<String> = READ_SETTINGS
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    let mut command = base_command_with(root, pinned, &settings, &args);
    command.env("GIT_OPTIONAL_LOCKS", "0");
    let output = run_to_completion(command)?;
    match output.code {
        Some(0) => Ok(output.stdout),
        // No key matched.
        Some(1) => Ok(String::new()),
        _ => Err(SpawnError(format!(
            "could not read the repository's Git configuration: {}",
            output.stderr.trim()
        ))),
    }
}

fn base_command_with(
    root: &Path,
    pinned: Option<Pinned<'_>>,
    settings: &[String],
    args: &[&str],
) -> Command {
    let mut command = Command::new("git");
    // Git for Windows cannot open a verbatim `\\?\C:\…` root.
    command
        .arg("-C")
        .arg(uze_platform::path::strip_verbatim(root));
    if let Some(pinned) = pinned {
        command
            .arg("--git-dir")
            .arg(uze_platform::path::strip_verbatim(pinned.git_dir))
            .arg("--work-tree")
            .arg(uze_platform::path::strip_verbatim(pinned.work_tree));
    }
    // Every invocation, not only the one that made a checkout: a `-c`
    // lasts one command, and a long path read by `status` after `worktree
    // add` wrote it is the same long path.
    for (key, value) in hardening::EVERY_INVOCATION
        .iter()
        .chain(uze_platform::git::EVERY_INVOCATION)
    {
        command.arg("-c").arg(format!("{key}={value}"));
    }
    for setting in settings {
        command.arg("-c").arg(setting);
    }
    command.args(args);
    // A subprocess that stops to ask for a credential never gets an
    // answer: nothing here is attached to a terminal the operator can see.
    command.env("GIT_TERMINAL_PROMPT", "0");
    command.env("GIT_PAGER", "cat");
    command.stdin(Stdio::null());
    command
}

thread_local! {
    static STARTED_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many Git processes this thread has started. A pass that asks Git
/// one question per recorded agent grows with the project's history and
/// costs a process apiece — tens of milliseconds each where spawning is
/// slow — so a budget on this count is what keeps such a pass from
/// returning once it is gone. Per thread, so tests running side by side
/// count only their own.
pub fn processes_started_on_this_thread() -> usize {
    STARTED_HERE.with(std::cell::Cell::get)
}

fn count_one_started() {
    STARTED_HERE.with(|count| count.set(count.get() + 1));
}

fn run(command: Command, args: &[&str]) -> Result<Output, SpawnError> {
    if reaches_a_remote(args) {
        run_within(command, NETWORK_TIMEOUT)
    } else {
        run_to_completion(command)
    }
}

fn run_to_completion(mut command: Command) -> Result<Output, SpawnError> {
    let arguments = arguments_of(&command);
    // Debug, not info: this is *how* an operation was carried out, and at
    // the TUI's refresh cadences it is carried out tens of thousands of
    // times an hour. A journal recording each one buries the thing that
    // asked — which is what the journal is for — under its own machinery.
    // The operation's own span still carries what it cost;
    // `UZE_LOG=uze_git=debug` brings every invocation back.
    let span = tracing::debug_span!("git", args = %arguments, exit = tracing::field::Empty);
    let _entered = span.enter();
    count_one_started();
    let output = command.output().map_err(|error| {
        let failure = describe_spawn_failure(error);
        tracing::warn!(error = %failure.0, "git could not be run");
        failure
    })?;
    span.record("exit", output.status.code().unwrap_or(-1));
    Ok(Output {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn run_within(command: Command, limit: Duration) -> Result<Output, SpawnError> {
    let output = run_raw_within(command, None, limit)?;
    Ok(Output {
        code: output.code,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: output.stderr,
    })
}

/// [`run_to_completion`] for a command that may never end on its own: past
/// `limit` Git and everything it started are ended as one tree while Git
/// is still unreaped, and the wait is reported rather than continued.
///
/// The tree has no terminal to ask on. `GIT_TERMINAL_PROMPT` silences Git,
/// not the SSH it runs, and an SSH wanting a passphrase or a host-key
/// answer opens the terminal directly — which, under the workspace client,
/// is the raw-mode terminal the operator is typing into. Without one to
/// open, it fails and says so.
fn run_raw_within(
    mut command: Command,
    input: Option<Vec<u8>>,
    limit: Duration,
) -> Result<RawOutput, SpawnError> {
    use std::{io::Write, time::Instant};

    let span =
        tracing::debug_span!("git", args = %arguments_of(&command), exit = tracing::field::Empty);
    let _entered = span.enter();
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    count_one_started();
    let (mut child, tree) =
        uze_platform::process::spawn_tree(&mut command, uze_platform::process::Seat::NoTerminal)
            .map_err(describe_spawn_failure)?;
    // On its own thread for the reason `write_with_stdin` gives. A Git that
    // ended without reading it all says why itself.
    if let Some((mut stdin, input)) = child.stdin.take().zip(input) {
        std::thread::spawn(move || stdin.write_all(&input));
    }
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let deadline = Instant::now() + limit;
    let mut pause = Duration::from_millis(5);
    // Git is left unreaped until its pipes close too: a descendant still
    // holding one would hang the read past the limit, and ending the tree
    // is only safe while Git's pid is still its own.
    let finished = || {
        uze_platform::process::has_exited(child.id())
            && stdout.is_finished()
            && stderr.is_finished()
    };
    while !finished() {
        if Instant::now() >= deadline {
            tree.end();
            let _ = child.wait();
            return Err(SpawnError(format!(
                "git did not finish within {}s and was stopped",
                limit.as_secs()
            )));
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(100));
    }
    let status = child.wait().map_err(describe_spawn_failure)?;
    span.record("exit", status.code().unwrap_or(-1));
    Ok(RawOutput {
        code: status.code(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned(),
    })
}

/// Reads a child's pipe to its end on a thread of its own, so neither
/// pipe can fill while the other is being read.
fn drain(pipe: Option<impl io::Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// The argument line a span records, less any credential a URL in it
/// carries: a remote handed to Git is often one somebody typed.
fn arguments_of(command: &Command) -> String {
    uze_platform::redact::redact(
        &command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn describe_spawn_failure(error: io::Error) -> SpawnError {
    SpawnError(if error.kind() == io::ErrorKind::NotFound {
        "git is not installed or not on PATH".to_owned()
    } else {
        format!("could not run git: {error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the platform needs of every Git invocation reaches every one,
    /// ahead of the subcommand, where `-c` is read.
    #[test]
    fn every_invocation_carries_the_platform_s_settings() {
        let command = base_command_with(Path::new("."), None, &[], &["status"]);
        let arguments: Vec<String> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        let subcommand = arguments.iter().position(|argument| argument == "status");
        for (key, value) in uze_platform::git::EVERY_INVOCATION {
            let setting = arguments
                .iter()
                .position(|argument| *argument == format!("{key}={value}"));
            assert!(setting.is_some() && setting < subcommand, "{arguments:?}");
        }
    }

    /// A pinned call reads the repository it was handed, whatever the work
    /// tree's own `.git` names by the time Git starts.
    #[test]
    fn a_pinned_call_never_reads_the_work_tree_s_own_git() {
        let repository = uze_testkit::git::Repository::new("git-pinned");
        repository.commit_file("f.txt", "one\n");
        let linked = repository.root().join("linked");
        repository.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            linked.to_str().unwrap(),
        ]);
        let admin = repository::git_dir(&linked).expect("the linked tree has a Git directory");
        let decoy = repository.root().with_file_name("decoy");
        std::fs::create_dir_all(&decoy).unwrap();
        write(&decoy, &["init", "-q"])
            .unwrap()
            .successful()
            .unwrap();
        std::fs::write(
            linked.join(".git"),
            format!("gitdir: {}\n", decoy.join(".git").display()),
        )
        .unwrap();

        let pinned = Pinned {
            work_tree: &linked,
            git_dir: &admin,
        };
        let answered = read_pinned(&linked, pinned, &["rev-parse", "--absolute-git-dir"])
            .unwrap()
            .successful()
            .unwrap();
        assert_eq!(native_path(answered.trim()), admin);
        let branch = write_pinned(&linked, pinned, &["symbolic-ref", "--short", "HEAD"])
            .unwrap()
            .successful()
            .unwrap();
        assert_eq!(branch.trim(), "linked");
    }

    use std::{path::PathBuf, time::Instant};

    /// A span's name and the `exit` it recorded.
    type SpanExit = (String, Option<i64>);

    /// The spans this crate opens, with the `exit` each recorded.
    #[derive(Clone, Default)]
    struct Recorded(std::sync::Arc<std::sync::Mutex<Vec<SpanExit>>>);

    impl<S> tracing_subscriber::Layer<S> for Recorded
    where
        S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
    {
        fn on_new_span(
            &self,
            attrs: &tracing::span::Attributes<'_>,
            _id: &tracing::span::Id,
            _context: tracing_subscriber::layer::Context<'_, S>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push((attrs.metadata().name().to_owned(), None));
        }

        fn on_record(
            &self,
            _id: &tracing::span::Id,
            values: &tracing::span::Record<'_>,
            _context: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut exit = ExitCode(None);
            values.record(&mut exit);
            if let Some(code) = exit.0
                && let Some(last) = self.0.lock().unwrap().last_mut()
            {
                last.1 = Some(code);
            }
        }
    }

    struct ExitCode(Option<i64>);

    impl tracing::field::Visit for ExitCode {
        fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
            if field.name() == "exit" {
                self.0 = Some(value);
            }
        }

        fn record_debug(&mut self, _field: &tracing::field::Field, _value: &dyn std::fmt::Debug) {}
    }

    #[test]
    fn every_invocation_is_a_span_with_its_exit_code() {
        use tracing_subscriber::layer::SubscriberExt;
        let _env = uze_testkit::env::scope();
        let root = repository("git-span");
        let recorded = Recorded::default();
        let subscriber = tracing_subscriber::registry().with(recorded.clone());
        tracing::subscriber::with_default(subscriber, || {
            read(&root, &["rev-parse", "--verify", "HEAD"]).unwrap();
            read(&root, &["rev-parse", "--verify", "no-such-ref"]).unwrap();
        });
        let spans = recorded.0.lock().unwrap().clone();
        assert_eq!(
            spans,
            vec![("git".to_owned(), Some(0)), ("git".to_owned(), Some(128))],
            "one span per invocation, each with Git's exit code"
        );
    }

    /// The `args` every Git span recorded.
    #[derive(Clone, Default)]
    struct Arguments(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Arguments {
        fn on_new_span(
            &self,
            attrs: &tracing::span::Attributes<'_>,
            _id: &tracing::span::Id,
            _context: tracing_subscriber::layer::Context<'_, S>,
        ) {
            attrs.record(
                &mut |field: &tracing::field::Field, value: &dyn std::fmt::Debug| {
                    if field.name() == "args" {
                        self.0.lock().unwrap().push(format!("{value:?}"));
                    }
                },
            );
        }
    }

    /// ENV-1: a URL handed to Git reached its debug span with the password
    /// in it.
    #[test]
    fn a_git_span_never_records_the_credentials_of_a_url() {
        use tracing_subscriber::layer::SubscriberExt;
        let _env = uze_testkit::env::scope();
        let root = repository("git-span-credentials");
        let recorded = Arguments::default();
        let subscriber = tracing_subscriber::registry().with(recorded.clone());
        tracing::subscriber::with_default(subscriber, || {
            read(
                &root,
                &[
                    "rev-parse",
                    "--verify",
                    "https://alice:s3cretpassw0rd@127.0.0.1:9/m.git",
                ],
            )
            .unwrap();
        });
        let arguments = recorded.0.lock().unwrap().clone();
        assert!(
            arguments.len() == 1
                && arguments[0].contains("--verify https://<redacted>@127.0.0.1:9/m.git")
                && !arguments[0].contains("s3cret"),
            "the span keeps the arguments, less the credentials: {arguments:?}"
        );
    }

    /// Every test here spawns Git, which resolves through the process-global
    /// `PATH` — including the one test that empties it. Reading ambient env
    /// is exactly what `env::scope` serializes, so a test that only reads it
    /// must still take the lock or it races the one that writes.
    /// Hand-rolled rather than `uze_testkit::git::Repository`: that fixture
    /// is built on this crate, so using it here would test the transport
    /// through itself.
    #[test]
    fn every_process_started_is_counted_on_the_thread_that_started_it() {
        let root = repository("git-counted");
        let before = processes_started_on_this_thread();
        read(&root, &["rev-parse", "HEAD"]).unwrap();
        write(&root, &["status", "--porcelain"]).unwrap();
        write_with_stdin(&root, &["hash-object", "--stdin"], "x").unwrap();
        // `status` can reach a filter the configuration names, so it first
        // asks which of those are set: one more process. Hashing standard
        // input reaches none.
        assert_eq!(processes_started_on_this_thread() - before, 4);

        let elsewhere = std::thread::spawn(processes_started_on_this_thread)
            .join()
            .unwrap();
        assert_eq!(elsewhere, 0, "another thread counts only its own");
    }

    fn repository(label: &str) -> PathBuf {
        let root = uze_testkit::temp::scratch(label);
        for args in [
            vec!["init", "-q", "-b", "main", "."],
            vec!["config", "user.email", "t@example.invalid"],
            vec!["config", "user.name", "t"],
            // The developer's own `commit.gpgsign` would otherwise ask an
            // agent to sign the seed commit, hanging or failing the run.
            vec!["config", "commit.gpgsign", "false"],
        ] {
            write(&root, &args).unwrap().successful().unwrap();
        }
        std::fs::write(root.join("file"), b"seed").unwrap();
        write(&root, &["add", "."]).unwrap().successful().unwrap();
        write(&root, &["commit", "-qm", "seed"])
            .unwrap()
            .successful()
            .unwrap();
        root
    }

    // Drives POSIX programs (`sh`, `sleep`) as stand-ins.
    #[cfg(unix)]
    #[test]
    fn a_command_past_its_limit_is_stopped_and_reported() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & sleep 30"]);
        let started = Instant::now();

        let outcome = run_within(command, Duration::from_millis(200));

        assert!(
            outcome.is_err_and(|error| error.0.contains("did not finish")),
            "a stalled remote is reported, not waited on"
        );
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    /// Closing one pipe says nothing about the command still running.
    /// Drives POSIX programs (`sh`, `sleep`) as stand-ins.
    #[cfg(unix)]
    #[test]
    fn a_command_that_closed_its_error_output_is_still_held_to_its_limit() {
        let mut command = Command::new("sh");
        command.args(["-c", "exec 2>&-; sleep 30"]);
        let started = Instant::now();

        let outcome = run_within(command, Duration::from_millis(200));

        assert!(outcome.is_err_and(|error| error.0.contains("did not finish")));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    /// A command that ends while something it started still holds its
    /// output is not waited on past the limit either. Drives POSIX
    /// programs (`sh`, `sleep`) as stand-ins.
    #[cfg(unix)]
    #[test]
    fn a_descendant_holding_the_output_is_not_waited_on_past_the_limit() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 & exit 0"]);
        let started = Instant::now();

        let outcome = run_within(command, Duration::from_millis(200));

        assert!(
            outcome.is_err_and(|error| error.0.contains("did not finish")),
            "an output held open is reported, not read forever"
        );
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_push_to_a_local_remote_still_runs_to_completion() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-network-push");
        let remote = uze_testkit::temp::scratch("git-network-remote");
        write(&remote, &["init", "-q", "--bare", "."])
            .unwrap()
            .successful()
            .unwrap();
        let remote_path = remote.to_str().unwrap();

        write(&root, &["push", "--quiet", remote_path, "main"])
            .unwrap()
            .successful()
            .unwrap();

        let listed = read(&root, &["ls-remote", remote_path, "refs/heads/main"])
            .unwrap()
            .successful()
            .unwrap();
        assert!(listed.contains("refs/heads/main"), "{listed}");
    }

    /// A read is how UZE looks at a directory someone else prepared, so
    /// nothing that directory's configuration names may run on the way:
    /// the monitor `status` would consult, the program `diff` would hand a
    /// file to, and the conversion `log -p` and `show` would apply.
    // The programs the fixture configures are POSIX shell scripts.
    #[cfg(unix)]
    #[test]
    fn a_read_runs_nothing_the_repository_s_configuration_names() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-read-hardened");
        let marker = root.join("ran");
        let program = root.join("program.sh");
        uze_testkit::process::install_executable(
            &program,
            format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\n", marker.display()).as_bytes(),
        );
        let program = program.to_str().unwrap();
        std::fs::write(root.join(".gitattributes"), "file diff=converted\n").unwrap();
        for (key, value) in [
            ("core.fsmonitor", program),
            ("diff.external", program),
            ("diff.converted.textconv", program),
        ] {
            write(&root, &["config", key, value])
                .unwrap()
                .successful()
                .unwrap();
        }
        write(&root, &["add", ".gitattributes"]).unwrap();
        write(&root, &["commit", "-qm", "attributes"]).unwrap();
        std::fs::write(root.join("file"), b"changed").unwrap();

        // The repository really is armed: Git left to its defaults runs it.
        let armed = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff"])
            .output()
            .unwrap();
        assert!(armed.status.success());
        assert!(
            marker.exists(),
            "the fixture must configure a program Git runs"
        );
        std::fs::remove_file(&marker).unwrap();

        for args in [
            &["status", "--porcelain"][..],
            &["diff"],
            &["diff", "HEAD"],
            &["log", "-p", "-1"],
            &["show", "HEAD"],
        ] {
            read(&root, args).unwrap();
            assert!(
                !marker.exists(),
                "`git {}` ran {:?}",
                args.join(" "),
                std::fs::read_to_string(&marker).unwrap_or_default()
            );
        }
    }

    /// A nested repository committed as a gitlink brings a configuration
    /// of its own, and a read never descends into it: whatever filter that
    /// configuration names does not run when the outer checkout is looked at.
    // The filter the fixture configures is a POSIX shell command.
    #[cfg(unix)]
    #[test]
    fn a_read_never_runs_what_a_nested_repository_configures() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-read-nested");
        let nested = root.join("nested");
        let marker = root.join("ran");
        let nested_git = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&nested)
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "git {args:?}: {output:?}");
        };
        std::fs::create_dir(&nested).unwrap();
        nested_git(&["init", "-q"]);
        std::fs::write(nested.join(".gitattributes"), "x filter=armed\n").unwrap();
        std::fs::write(nested.join("x"), "hi\n").unwrap();
        let filter = format!("sh -c 'echo ran >> \"{}\"; cat'", marker.display());
        nested_git(&["config", "filter.armed.clean", &filter]);
        nested_git(&["add", "."]);
        nested_git(&[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "nested",
        ]);
        write(&root, &["add", "nested"])
            .unwrap()
            .successful()
            .unwrap();
        write(&root, &["commit", "-qm", "gitlink"])
            .unwrap()
            .successful()
            .unwrap();
        let _ = std::fs::remove_file(&marker);
        // Same size, so Git cannot tell it changed without hashing it, which
        // is where the clean filter runs.
        std::fs::write(nested.join("x"), "ho\n").unwrap();

        let armed = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["status", "--porcelain"])
            .output()
            .unwrap();
        assert!(armed.status.success());
        assert!(
            marker.exists(),
            "the fixture must configure a filter Git runs"
        );
        std::fs::remove_file(&marker).unwrap();

        for (age, args) in [(1, &["status", "--porcelain"][..]), (2, &["diff", "HEAD"])] {
            // Stamped with a time of its own, so the nested index the last
            // run refreshed no longer vouches for the file.
            std::fs::File::options()
                .write(true)
                .open(nested.join("x"))
                .unwrap()
                .set_modified(
                    std::time::SystemTime::now() + std::time::Duration::from_secs(60 * age),
                )
                .unwrap();
            read(&root, args).unwrap();
            assert!(
                !marker.exists(),
                "`git {}` ran the nested filter",
                args.join(" ")
            );
        }
    }

    /// A bare repository is only ever read by naming it, never found by
    /// walking up from a directory handed to UZE: an archive can carry one
    /// whose configuration is anybody's.
    #[test]
    fn a_read_never_discovers_a_bare_repository() {
        let _environment = uze_testkit::env::scope();
        let bare = uze_testkit::temp::scratch("git-read-bare");
        write(&bare, &["init", "-q", "--bare", "."])
            .unwrap()
            .successful()
            .unwrap();

        assert!(
            !read(&bare, &["rev-parse", "--git-dir"])
                .unwrap()
                .is_success()
        );
        assert!(
            read(&bare, &["--git-dir", ".", "rev-parse", "--git-dir"])
                .unwrap()
                .is_success(),
            "a bare repository named explicitly is still readable"
        );
    }

    #[test]
    fn diff_family_reads_are_told_not_to_hand_content_to_a_program() {
        assert_eq!(
            hardened_read(&["-c", "a=b", "diff", "--stat"]),
            [
                "-c",
                "a=b",
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--stat"
            ]
        );
        assert_eq!(
            hardened_read(&["show", "HEAD:diff"]),
            ["show", "--no-ext-diff", "--no-textconv", "HEAD:diff"]
        );
        assert_eq!(hardened_read(&["status", "diff"]), ["status", "diff"]);
        assert_eq!(
            hardened_read(&["--no-pager", "diff"]),
            ["--no-pager", "diff", "--no-ext-diff", "--no-textconv"]
        );
    }

    /// A program the fixture can arm Git with: it appends what ran it to
    /// `marker`, and passes its input through, so a filter armed with it
    /// still converts.
    // Serves only the tests that arm Git with POSIX shell scripts.
    #[cfg(unix)]
    fn armed_program(root: &Path, marker: &Path) -> String {
        let program = root.join("armed.sh");
        uze_testkit::process::install_executable(
            &program,
            format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\ncat\n", marker.display()).as_bytes(),
        );
        program.to_str().unwrap().to_owned()
    }

    // Serves only the tests that arm Git with POSIX shell scripts.
    #[cfg(unix)]
    fn configure(root: &Path, entries: &[(&str, &str)]) {
        for (key, value) in entries {
            let output = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["config", key, value])
                .output()
                .unwrap();
            assert!(output.status.success(), "git config {key}: {output:?}");
        }
    }

    // Serves only the tests that arm Git with POSIX shell scripts.
    #[cfg(unix)]
    fn assert_nothing_ran(marker: &Path, what: &str) {
        assert!(
            !marker.exists(),
            "{what} ran {:?}",
            std::fs::read_to_string(marker).unwrap_or_default()
        );
    }

    /// A hook is a file in the common Git directory, which every agent that
    /// can commit can write: none runs in a write UZE makes, whichever hook
    /// it is and whether the repository moved its hooks elsewhere.
    // The hooks the fixture installs are POSIX shell scripts.
    #[cfg(unix)]
    #[test]
    fn a_write_runs_no_hook_the_repository_names() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-write-hooks");
        let marker = root.join("ran");
        let program = armed_program(&root, &marker);
        // Moved out of the common Git directory by the repository's own
        // configuration, as an agent could: no different from the default.
        let hooks = root.join("elsewhere");
        std::fs::create_dir(&hooks).unwrap();
        for hook in [
            "post-checkout",
            "reference-transaction",
            "pre-commit",
            "post-commit",
            "post-rewrite",
            "pre-rebase",
        ] {
            uze_testkit::process::install_executable(
                &hooks.join(hook),
                format!("#!/bin/sh\nexec '{program}' {hook}\n").as_bytes(),
            );
        }
        configure(&root, &[("core.hooksPath", hooks.to_str().unwrap())]);

        let armed = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["checkout", "-q", "-b", "armed"])
            .output()
            .unwrap();
        assert!(armed.status.success());
        assert!(marker.exists(), "the fixture must install a hook Git runs");
        std::fs::remove_file(&marker).unwrap();

        let linked = root.join("linked");
        for args in [
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "placed",
                linked.to_str().unwrap(),
            ][..],
            &["commit", "-q", "--allow-empty", "-m", "more"],
            &["rebase", "--quiet", "main"],
            &["checkout", "-q", "main"],
        ] {
            write(&root, args).unwrap().successful().unwrap();
            assert_nothing_ran(&marker, &format!("`git {}`", args.join(" ")));
        }
    }

    /// A filter or a merge driver is defined under a name the repository
    /// picks and selected by an attribute it commits, so neither can be
    /// switched off as a class: what the repository's own configuration
    /// defines is answered with nothing, on a placement, a rebase and a
    /// look at the status alike.
    // The programs the fixture configures are POSIX shell scripts.
    #[cfg(unix)]
    #[test]
    fn no_filter_or_merge_driver_the_repository_defines_runs() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-write-filters");
        let marker = root.join("ran");
        let program = armed_program(&root, &marker);
        std::fs::write(
            root.join(".gitattributes"),
            "*.t filter=Armed\n*.m merge=armed\n",
        )
        .unwrap();
        std::fs::write(root.join("a.t"), "text\n").unwrap();
        std::fs::write(root.join("b.m"), "base\n").unwrap();
        write(&root, &["add", "."]).unwrap().successful().unwrap();
        write(&root, &["commit", "-qm", "attributes"])
            .unwrap()
            .successful()
            .unwrap();
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["-c", "core.hooksPath=/dev/null"])
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "git {args:?}: {output:?}");
        };
        git(&["checkout", "-q", "-b", "theirs"]);
        std::fs::write(root.join("b.m"), "theirs\n").unwrap();
        git(&["commit", "-qam", "theirs"]);
        git(&["checkout", "-q", "-b", "ours", "main"]);
        std::fs::write(root.join("b.m"), "ours\n").unwrap();
        git(&["commit", "-qam", "ours"]);
        configure(
            &root,
            &[
                ("filter.Armed.clean", &program),
                ("filter.Armed.smudge", &program),
                ("filter.Armed.required", "true"),
                ("merge.armed.driver", &program),
            ],
        );

        let linked = root.join("linked");
        write(
            &root,
            &["worktree", "add", "-q", linked.to_str().unwrap(), "main"],
        )
        .unwrap()
        .successful()
        .unwrap();
        assert_nothing_ran(&marker, "a placement");

        std::fs::write(root.join("a.t"), "TEXT\n").unwrap();
        read(&root, &["status", "--porcelain"]).unwrap();
        assert_nothing_ran(&marker, "a status read");
        std::fs::write(root.join("a.t"), "text\n").unwrap();

        let rebased = write(&root, &["rebase", "--quiet", "theirs"]).unwrap();
        assert_nothing_ran(&marker, "a rebase");
        assert!(
            !rebased.is_success(),
            "a merge driver that cannot run leaves a conflict: {rebased:?}"
        );
        write(&root, &["rebase", "--abort"]).unwrap();
    }

    /// Whatever the repository names for a transport — a program behind an
    /// `ext::` URL, an upload pack, a credential helper or an askpass —
    /// runs in none of UZE's fetches, while the helper the operator
    /// configured globally still answers.
    // The programs the fixture configures are POSIX shell scripts.
    #[cfg(unix)]
    #[test]
    fn a_transport_the_repository_names_never_runs() {
        let mut environment = uze_testkit::env::scope();
        let root = repository("git-fetch-transport");
        let marker = root.join("ran");
        let program = armed_program(&root, &marker);
        let global = root.join("operator.gitconfig");
        std::fs::write(
            &global,
            format!(
                "[credential]\n\thelper = \"!f() {{ echo operator >> '{}'; echo username=u; echo password=x; }}; f\"\n",
                root.join("operator-helper").display()
            ),
        )
        .unwrap();
        environment.set("GIT_CONFIG_GLOBAL", &global);
        let remote = uze_testkit::temp::scratch("git-fetch-transport-remote");
        write(&remote, &["init", "-q", "--bare", "."])
            .unwrap()
            .successful()
            .unwrap();
        write(&root, &["push", "-q", remote.to_str().unwrap(), "main"])
            .unwrap()
            .successful()
            .unwrap();
        configure(
            &root,
            &[
                ("remote.origin.url", remote.to_str().unwrap()),
                (
                    "remote.origin.uploadpack",
                    &format!("{program} upload; false"),
                ),
                ("remote.ext.url", &format!("ext::{program} ext")),
                ("protocol.allow", "always"),
                ("protocol.ext.allow", "always"),
                ("credential.helper", &program),
                ("credential.https://forge.invalid.helper", &program),
                ("core.askPass", &program),
                ("core.sshCommand", &program),
            ],
        );

        let fetched = write(&root, &["fetch", "--quiet", "origin", "main"]).unwrap();
        assert!(fetched.is_success(), "{fetched:?}");
        assert_nothing_ran(&marker, "a fetch from a local remote");
        read(&root, &["ls-remote", "origin"]).unwrap();
        assert_nothing_ran(&marker, "an ls-remote");
        let refused = write(&root, &["fetch", "--quiet", "ext"]).unwrap();
        assert!(!refused.is_success());
        assert_nothing_ran(&marker, "a fetch from an ext:: remote");
        let _ = write(&root, &["fetch", "--quiet", "ssh://forge.invalid/x"]).unwrap();
        assert_nothing_ran(&marker, "a fetch over SSH");
        let filled = write_with_stdin(
            &root,
            &["credential", "fill"],
            "protocol=https\nhost=forge.invalid\n\n",
        )
        .unwrap();
        assert_nothing_ran(&marker, "a credential lookup");
        assert!(
            filled.stdout.contains("password=x"),
            "the operator's own helper still answers: {filled:?}"
        );
    }

    /// The fetch a clock runs never queues behind a write, and never
    /// holds up one: that it skips the lock is its whole reason to exist.
    #[test]
    fn a_private_fetch_runs_while_another_holds_the_write_lock() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-private-fetch");
        let remote = uze_testkit::temp::scratch("git-private-fetch-remote");
        write(&remote, &["init", "-q", "--bare", "."])
            .unwrap()
            .successful()
            .unwrap();
        let remote_path = remote.to_str().unwrap();
        write(&root, &["push", "--quiet", remote_path, "main"])
            .unwrap()
            .successful()
            .unwrap();
        let (release, held) = std::sync::mpsc::channel::<()>();
        let (taken, wait_taken) = std::sync::mpsc::channel::<()>();
        let holder = {
            let root = root.clone();
            std::thread::spawn(move || {
                locked(&root, DEFAULT_WRITE_TIMEOUT, || {
                    taken.send(()).unwrap();
                    held.recv().ok();
                })
                .unwrap();
            })
        };
        wait_taken.recv().unwrap();

        let fetched = fetch_private(&root, remote_path, "refs/heads/main", "sync/main").unwrap();

        release.send(()).unwrap();
        holder.join().unwrap();
        assert!(fetched.is_success(), "{}", fetched.stderr);
        assert_eq!(
            read(&root, &["rev-parse", "refs/uze/sync/main"])
                .unwrap()
                .successful()
                .unwrap()
                .trim(),
            read(&root, &["rev-parse", "main"])
                .unwrap()
                .successful()
                .unwrap()
                .trim()
        );
    }

    #[test]
    fn raw_bytes_go_in_and_come_back_as_they_are() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-raw");
        let bytes = [b"  caf\xe9\0\r\n".as_slice(), &[0xff; 1 << 20]].concat();
        let ask = |args: &[&str], input: &[u8]| {
            write_raw(&root, None, args, &[], input, NETWORK_TIMEOUT).unwrap()
        };

        let id = ask(&["hash-object", "-w", "--stdin"], &bytes).stdout;
        let id = String::from_utf8(id).unwrap();

        assert_eq!(ask(&["cat-file", "blob", id.trim()], b"").stdout, bytes);
    }

    /// A locked key that knew of a terminal would ask there, over the
    /// workspace it is showing.
    #[test]
    fn a_raw_write_is_not_told_of_a_terminal() {
        let mut environment = uze_testkit::env::scope();
        environment.set("GPG_TTY", "/dev/pts/uze");
        let root = repository("git-raw-terminal");
        let args = ["-c", "alias.told=!echo told:$GPG_TTY", "told"];

        let told = write_raw(&root, None, &args, &[], b"", NETWORK_TIMEOUT).unwrap();

        assert_eq!(told.stdout, b"told:\n", "{}", told.stderr);
    }

    #[test]
    fn input_larger_than_a_pipe_is_fed_while_the_output_is_read() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-stdin-large");
        let input = "x".repeat(1 << 20);

        let output = write_with_stdin(&root, &["hash-object", "--stdin"], &input).unwrap();

        assert!(output.is_success());
        assert_eq!(output.stdout.trim().len(), 40);
    }

    /// The whole reason this layer exists: the same exit code means
    /// failure for one subcommand and an answer for another, so the
    /// transport reports it instead of deciding.
    #[test]
    fn a_non_zero_exit_is_reported_not_flattened_into_an_error() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-exit-codes");
        std::fs::write(root.join("file"), b"changed").unwrap();

        let diff = read(&root, &["diff", "--quiet"]).unwrap();
        assert_eq!(diff.code, Some(1), "differences, not a failure");
        assert!(diff.clone().successful().is_err());
        assert!(diff.clone().or_exit(&[1]).is_ok());
        assert!(diff.or_exit(&[]).is_err());

        let missing = read(
            &root,
            &["rev-parse", "--verify", "--quiet", "refs/heads/nope"],
        )
        .unwrap();
        assert_eq!(missing.code, Some(1));
        assert!(
            !missing.is_success(),
            "an absent ref must stay distinguishable from a present one"
        );
        assert!(
            read(
                &root,
                &["rev-parse", "--verify", "--quiet", "refs/heads/main"]
            )
            .unwrap()
            .is_success()
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stdout_and_stderr_are_both_kept() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-streams");
        let output = read(&root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
        assert_eq!(output.stdout.trim(), "main");
        assert!(output.stderr.is_empty());

        let failed = read(&root, &["cat-file", "-p", "definitely-not-an-object"]).unwrap();
        assert!(!failed.is_success());
        assert!(
            !failed.clone().successful().unwrap_err().is_empty(),
            "a failure keeps Git's own words: {failed:?}"
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_git_is_named_rather_than_reported_as_an_io_error() {
        let mut environment = uze_testkit::env::scope();
        environment.set("PATH", uze_testkit::temp::scratch("git-absent"));
        let error = read(Path::new("."), &["status"]).unwrap_err();
        assert!(error.to_string().contains("not installed"), "{error}");
    }

    /// Lost updates are the observable failure a missing lock produces:
    /// every thread reads a counter, pauses, and writes it back, and only
    /// mutual exclusion makes the total come out right.
    #[test]
    fn concurrent_critical_sections_never_interleave() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-sections");
        let counter = root.join("counter");
        std::fs::write(&counter, b"0").unwrap();
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    for _ in 0..5 {
                        locked(&root, DEFAULT_WRITE_TIMEOUT, || {
                            let value: u32 = std::fs::read_to_string(&counter)
                                .unwrap()
                                .trim()
                                .parse()
                                .unwrap();
                            std::thread::sleep(Duration::from_millis(1));
                            std::fs::write(&counter, (value + 1).to_string()).unwrap();
                        })
                        .unwrap();
                    }
                });
            }
        });
        assert_eq!(std::fs::read_to_string(&counter).unwrap().trim(), "30");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The write that motivated the lock: several worktrees created at
    /// once contend on the shared refs, and each must still succeed and be
    /// registered.
    #[test]
    fn concurrent_worktree_adds_do_not_collide() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-worktrees");
        let names: Vec<String> = (0..6).map(|index| format!("slot-{index}")).collect();
        std::thread::scope(|scope| {
            for name in &names {
                let root = &root;
                scope.spawn(move || {
                    let path = root.join(".worktrees").join(name);
                    write(
                        root,
                        &[
                            "worktree",
                            "add",
                            "-b",
                            name,
                            path.to_str().unwrap(),
                            "HEAD",
                        ],
                    )
                    .unwrap()
                    .successful()
                    .unwrap_or_else(|error| panic!("{name}: {error}"));
                });
            }
        });
        let listed = read(&root, &["worktree", "list", "--porcelain"])
            .unwrap()
            .successful()
            .unwrap();
        for name in &names {
            assert!(
                listed.contains(&format!("branch refs/heads/{name}")),
                "{listed}"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A write inside a critical section must not deadlock against the
    /// section that contains it.
    #[test]
    fn a_write_inside_a_critical_section_re_enters_the_lock() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-reentry");
        locked(&root, Duration::from_millis(500), || {
            write(&root, &["branch", "inner"])
                .unwrap()
                .successful()
                .unwrap();
            locked(&root, Duration::from_millis(500), || {
                write(&root, &["branch", "innermost"])
                    .unwrap()
                    .successful()
                    .unwrap();
            })
            .unwrap();
        })
        .unwrap();
        let branches = read(&root, &["branch", "--list"])
            .unwrap()
            .successful()
            .unwrap();
        assert!(
            branches.contains("inner") && branches.contains("innermost"),
            "{branches}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_panic_inside_the_critical_section_releases_the_lock() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-panic");
        let outcome = std::panic::catch_unwind(|| {
            let _ = locked(&root, DEFAULT_WRITE_TIMEOUT, || panic!("inside"));
        });
        assert!(outcome.is_err());
        locked(&root, Duration::from_millis(500), || ()).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_busy_lock_is_reported_by_name_after_the_timeout_and_reads_never_wait() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-busy");
        let root_for_holder = root.clone();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let (held_tx, held_rx) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                locked(&root_for_holder, DEFAULT_WRITE_TIMEOUT, || {
                    held_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                })
                .unwrap();
            });
            held_rx.recv().unwrap();

            // The holder releases only after this returns, so a read that
            // waited on the lock would never come back at all.
            assert!(
                read(&root, &["status", "--porcelain"])
                    .unwrap()
                    .is_success(),
                "a read runs while the lock is held"
            );

            let error = write_within(&root, &["branch", "blocked"], Duration::from_millis(150))
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("write lock") && error.contains("busy"),
                "{error}"
            );
            release_tx.send(()).unwrap();
        });
        write(&root, &["branch", "after"])
            .unwrap()
            .successful()
            .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Holds the lock until killed; the process side of the test below.
    /// Ignored so it never runs on its own.
    #[test]
    #[ignore = "the process side of a lock test, run only when it spawns it"]
    fn hold_the_lock_until_killed() {
        let Some(root) = std::env::var_os("UZE_GIT_LOCK_HOLD") else {
            return;
        };
        let root = PathBuf::from(root);
        locked(&root, DEFAULT_WRITE_TIMEOUT, || {
            std::fs::write(root.join("held"), b"").unwrap();
            std::thread::sleep(Duration::from_secs(120));
        })
        .unwrap();
    }

    #[test]
    fn a_lock_held_by_a_dead_process_is_reclaimed() {
        let _environment = uze_testkit::env::scope();
        let root = repository("git-lock-dead-holder");
        let mut holder = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::hold_the_lock_until_killed", "--ignored"])
            .env("UZE_GIT_LOCK_HOLD", &root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let started = Instant::now();
        while !root.join("held").exists() {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "holder never took the lock"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            write_within(&root, &["branch", "blocked"], Duration::from_millis(150)).is_err(),
            "the lock is held across processes"
        );
        holder.kill().unwrap();
        holder.wait().unwrap();
        write_within(&root, &["branch", "reclaimed"], Duration::from_secs(5))
            .unwrap()
            .successful()
            .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_directory_outside_a_repository_answers_rather_than_failing_to_spawn() {
        let _environment = uze_testkit::env::scope();
        let root = uze_testkit::temp::scratch("git-norepo");
        let output = read(&root, &["rev-parse", "--show-toplevel"]).unwrap();
        assert!(!output.is_success());
        std::fs::remove_dir_all(root).unwrap();
    }
}
