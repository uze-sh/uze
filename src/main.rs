//! Thin CLI presentation over `UzeApplication`.

mod cli;
// Test-only tooling (see command_performance.rs's module doc): a registry
// plus exhaustiveness tests, never wired into runtime command dispatch.
#[cfg(test)]
mod command_performance;
mod progress;
mod prompt;
mod shim;

use std::{
    io::IsTerminal,
    path::{Path, PathBuf},
};

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum, error::ErrorKind};
use cli::*;
use progress::count;
use uze_application::{Chime, HostEntry, Result, UzeHome, WorkspaceEntry};
use uze_application::{
    UzeApplication,
    application::{
        AddPluginReport, BridgeFate, ContextPlan, ContextReconciliationReport, DoctorReport,
        HarnessContextDelivery, HarnessHealth, MachineStatusReport, MarketplaceRemovalReport,
        MarketplaceSummary, PluginInspection, Portability, ProjectContextStatus, ProjectStatus,
        ProvisionRoute, RemovePluginReport, RemoveProjectPluginReport, RetiredRegionsPlan,
        StatusReport,
    },
};
// `Chime` arrives through the facade's own re-export (see uze-application).

/// Makes `uze … | head` end the way every other command-line tool ends it.
///
/// Rust's runtime ignores `SIGPIPE` so that a write to a closed pipe
/// surfaces as an `io::Error`, but `println!` panics on one — so the
/// ordinary shell idiom of piping a report into `head`, `less` or `grep -q`
/// exited 101 with a panic message. Restoring the default handler makes the
/// process die quietly at the signal instead, which is what the reader on
/// the other end of the pipe expects.
///
/// Called only on the paths that print a report to stdout, never for the
/// whole process: the same binary is the terminal server and the workspace
/// client, both of which write to Unix sockets, and with the default
/// disposition a peer hanging up would kill the server — and every pane it
/// owns — instead of surfacing as the `EPIPE` the runtime handles.
fn die_quietly_on_a_closed_pipe() {
    uze_platform::stdio::die_quietly_on_a_closed_pipe();
}

fn main() {
    // Ahead of everything, the runtime shim included: the confinement
    // helper must reach nothing before it confines itself.
    confine_if_asked();
    // Checked before any `clap` parsing, on `argv[0]` alone: a process
    // invoked as `claude`/`codex`/`opencode` (via the symlink
    // `ensure_runtime_shim` creates at `~/.uze/shims/<name>`) never reaches
    // the ordinary `uze` subcommand grammar at all. `shim::run` diverges —
    // it always either `exec`s the real binary or exits.
    if let Some(name) = shim::detect() {
        shim::run(&name);
    }
    // Read lossily rather than through `args()`, which panics on an
    // argument that is not UTF-8: what to do about one is clap's answer to
    // give, and a replacement character matches none of the words below.
    let args: Vec<String> = argv_lossy();
    // Not for a pane's trampoline, which starts with every pane and has
    // nothing of an update's to tidy: the next `uze` a person runs does.
    let trampoline = matches!(
        args.get(1..3),
        Some([first, second]) if (first == "terminal" && second == "host-pane") || first == "shell"
    );
    if !trampoline {
        uze::self_update::sweep_set_aside();
    }

    // Help is presentation-only, but every public command routes through the
    // same renderer before Clap can emit its unstyled generated help.
    if is_framed(args.get(1..).unwrap_or_default()) {
        progress::open_frame();
    }
    if args.iter().skip(1).any(|argument| argument == "-help") {
        usage_error(Cli::command().error(
            ErrorKind::UnknownArgument,
            "`-help` is not supported; use `help`, `--help`, or `-h`",
        ));
    }
    // `get`, not an index, here and below: a process `exec`d with an empty
    // argv has no element 1, and asking for one panics before clap runs.
    if let Some(retired) = uze::earlier::retired(args.get(1..).unwrap_or_default()) {
        refuse(retired.said, retired.instead);
    }
    if asks_git_of_a_dots(args.get(1..).unwrap_or_default()) {
        refuse(
            "a dots is a Git repository: pull, push or delete it as one, in the directory \
             `uze dots list` names",
            "uze dots list",
        );
    }
    if let Some(add) = add_meant_by_install(args.get(1..).unwrap_or_default()) {
        progress::error(
            "`uze install` installs what this project declares",
            Some(&add),
        );
        std::process::exit(2);
    }
    if let Some(topic) = help_topic(args.get(1..).unwrap_or_default()) {
        die_quietly_on_a_closed_pipe();
        print_help(topic);
        return;
    }

    // Parsed once: the matches name the command's span and become the
    // `Cli` it runs.
    let mut matches = Cli::command()
        .try_get_matches()
        .unwrap_or_else(|error| usage_error(error));
    let leaf = leaf_command_of(&matches, args.get(1..).unwrap_or_default());
    let cli = Cli::from_arg_matches_mut(&mut matches)
        .unwrap_or_else(|error| usage_error(error.format(&mut Cli::command())));
    if let Err(error) = run(cli, &leaf) {
        progress::error(&error.to_string(), hint_for(&error).as_deref());
        // The command was asked for something it is not for, like one
        // clap refuses.
        let usage = matches!(error, uze_application::UzeError::IsAnExtension { .. });
        std::process::exit(if usage { 2 } else { 1 });
    }
    std::process::exit(EXIT_CODE.load(std::sync::atomic::Ordering::Relaxed));
}

/// Whether this invocation is answered to a person at a prompt. An agent's
/// commands are an ABI read by a program, and the TUI and the terminal
/// server own the whole screen, so none of them is framed.
fn is_framed(arguments: &[String]) -> bool {
    let mut words = arguments.iter().filter(|word| !word.starts_with('-'));
    let quiet = arguments
        .iter()
        .any(|word| word == "-q" || word == "--quiet");
    !quiet
        && !matches!(
            (words.next().map(String::as_str), words.next()),
            (Some("agent" | "terminal" | "shell"), _) | (Some("workspace"), None)
        )
}

/// The status a command that succeeded in running still ends with — a
/// report whose answer is "something is wrong" (`uze doctor`) — set where
/// the report is drawn and read once everything, telemetry included, has
/// been let go.
static EXIT_CODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// A command line clap could not read, said the way every other failure
/// is: one `error:` line, whatever clap added beneath it as a tip, and
/// the page that answers it — instead of clap's usage block and its
/// "For more information" line. Help and version pages are not errors
/// and go out as clap drew them.
fn usage_error(error: clap::Error) -> ! {
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        error.exit();
    }
    let rendered = error.to_string();
    let mut lines = rendered
        .lines()
        .filter(|line| !line.starts_with("Usage:") && !line.starts_with("For more information"))
        .map(|line| line.strip_prefix("error: ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    lines = lines.trim().to_owned();
    let path: Vec<String> = argv_lossy()
        .into_iter()
        .skip(1)
        .take_while(|word| !word.starts_with('-'))
        .collect();
    let mut command = Cli::command();
    let mut reached = Vec::new();
    for word in &path {
        let Some(next) = command.find_subcommand(word).cloned() else {
            break;
        };
        reached.push(next.get_name().to_owned());
        command = next;
    }
    let hint = if reached.is_empty() {
        "uze --help".to_owned()
    } else {
        format!("uze {} --help", reached.join(" "))
    };
    progress::error(&lines, Some(&hint));
    std::process::exit(2);
}

/// The command that answers a failure, when one does. Presentation's to
/// say, so it lives beside the line that prints it rather than in the error.
fn hint_for(error: &uze_application::UzeError) -> Option<String> {
    use uze_application::UzeError;
    match error {
        UzeError::UnknownMarketplace(_) => Some("uze market list".to_owned()),
        UzeError::IsAnExtension { .. } => Some("uze workspace".to_owned()),
        UzeError::NoProjectEnvironment { plugin } | UzeError::PluginNotUsedByProject { plugin } => {
            Some(format!("uze remove {plugin} -m"))
        }
        UzeError::UninstallRefused { next, .. } => Some(next.clone()),
        UzeError::Dots { next, .. } => next.clone(),
        UzeError::Upgrade(reason) if reason.starts_with("not upgraded") => {
            Some("curl -fsSL https://uze.sh/i | sh".to_owned())
        }
        _ => None,
    }
}

/// The argument line as text, for the two readers that only present it —
/// the help router and the command span. An argument that is not UTF-8
/// keeps its replacement characters here and reaches `Cli::parse`
/// untouched, so clap is the one that reports it.
fn argv_lossy() -> Vec<String> {
    std::env::args_os()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

/// Whether `argv` asks of a dots what its Git repository already does.
fn asks_git_of_a_dots(argv: &[String]) -> bool {
    matches!(argv, [dots, verb, ..]
        if dots == "dots" && ["pull", "push", "remove"].contains(&verb.as_str()))
}

/// Answers a spelling this build does not take with what to type instead,
/// and ends as a usage error does.
fn refuse(said: &str, instead: &str) -> ! {
    progress::error(said, Some(instead));
    std::process::exit(2);
}

fn run(cli: Cli, leaf: &str) -> Result<()> {
    // Ahead of everything else: one per setup step or gate, it reads no
    // state and writes none, and its exit status is the line's.
    if let Some(Command::Shell { command }) = &cli.command {
        let status = match std::env::current_dir() {
            Ok(cwd) => uze_application::portable_shell::run(command, &cwd),
            Err(error) => {
                eprintln!("uze shell: {error}");
                1
            }
        };
        std::process::exit(status);
    }
    progress::configure(cli.color, cli.quiet);
    if cli.quiet {
        silence_stdout();
    }
    let home = UzeHome::from_env()?;
    // Best-effort: a home this user cannot narrow is reported by whatever
    // writes into it next, with the path that failed.
    let _ = home.keep_private();
    let argv: Vec<String> = argv_lossy().into_iter().skip(1).collect();
    // The two processes that outlive the gesture that started them keep a
    // journal; everything else may write to stderr like any other
    // diagnostic. Neither of these two could use stderr anyway — it is the
    // screen the TUI draws on, and `/dev/null` for the server, which is
    // started detached — but that is not why they have one. They have one
    // because they are where a person is working when something goes
    // wrong, and a switch nobody turned on beforehand is a switch that was
    // off when it mattered.
    let opens_the_tui = matches!(cli.command, Some(Command::Workspace { action: None, .. }))
        && std::env::var_os("UZE_PANE").is_none()
        && std::io::stdout().is_terminal()
        && std::io::stdin().is_terminal();
    let serves_the_terminal = matches!(
        cli.command,
        Some(Command::Terminal {
            action: TerminalAction::Serve { .. }
        })
    );
    let sink = match (opens_the_tui, serves_the_terminal) {
        (true, _) => uze::telemetry::Sink::journal(home.logs_dir(), "uze"),
        (_, true) => uze::telemetry::Sink::journal(home.logs_dir(), "terminal"),
        _ => uze::telemetry::Sink::Stderr,
    };
    let _telemetry = uze::telemetry::init(sink);
    uze::telemetry::register_collector();
    if !opens_the_tui {
        progress::follow_steps(cli.verbose);
    }
    let span = uze::telemetry::command_span(leaf, &argv);
    // A `uze` started by a harness the shim launched — an agent running
    // `uze` inside it — continues the launch's trace.
    uze::telemetry::adopt_parent_from_env(&span);
    let _entered = span.enter();
    let tells =
        cli.command.as_ref().is_some_and(tells_about_releases) && std::io::stderr().is_terminal();
    let result = dispatch(cli, home.clone());
    if let Err(error) = &result {
        tracing::error!(error = %error, "command failed");
    }
    // After the command's own output, on stderr, and only when it worked:
    // a failure's last line is the failure.
    if tells
        && result.is_ok()
        && let Some(version) = uze::self_update::after_command(&home)
    {
        let rows = progress::aligned_rows(vec![
            vec![progress::label("updated to"), version],
            vec![
                progress::label("what's new"),
                uze::self_update::changelog().to_owned(),
            ],
        ]);
        eprintln!("\n{}", progress::for_terminal(&rows));
    }
    result
}

/// `--quiet`: reports go nowhere, while warnings and errors, which are on
/// stderr, still reach the person. Done once at the descriptor rather than
/// at every `println!`, so no report can forget to ask.
fn silence_stdout() {
    uze_platform::stdio::silence_stdout();
}

/// The leaf command path `argv` names, spelled the way a person types it
/// (`agent context inspect`); the first argument when it names no subcommand
/// (a `plugin@marketplace` shorthand), and `help` when there is none.
/// Read from the grammar's matches rather than derived from `Cli`'s
/// variants, so a renamed subcommand renames its span with it.
fn leaf_command_of(matches: &clap::ArgMatches, argv: &[String]) -> String {
    let mut path = Vec::new();
    let mut current = Some(matches);
    while let Some((name, matches)) = current.and_then(clap::ArgMatches::subcommand) {
        path.push(name.to_owned());
        current = Some(matches);
    }
    if !path.is_empty() {
        return path.join(" ");
    }
    argv.iter()
        .find(|argument| !argument.starts_with('-'))
        .cloned()
        .unwrap_or_else(|| "help".to_owned())
}

/// Whether `command` resolves a theme itself and fails with its problem,
/// which said above that error as well would be said twice. Choosing a
/// theme replaces the one that will not load, so its problem is moot too.
fn answers_for_the_active_theme(command: &Option<Command>) -> bool {
    matches!(
        command,
        Some(Command::Config {
            action: ConfigAction::Theme {
                action: Some(
                    ConfigThemeAction::Show { id: None, .. } | ConfigThemeAction::Set { .. }
                )
            }
        })
    )
}

/// Whether this command may bring the home to today's names: no client of
/// an earlier release can be open beside it. Without a workspace, none is.
/// With one, the server is what knows: only a client starting asks it, and
/// only while a record is uncarried, because the answer takes a second. A
/// client that just restarted into this release may still be counted for
/// the instant its connection takes to close, so it asks once more.
fn may_carry_the_home(home: &UzeHome, command: &Option<Command>) -> bool {
    let opens_a_client = matches!(command, Some(Command::Workspace { action: None, .. }))
        && std::env::var_os("UZE_PANE").is_none();
    let resumed = matches!(
        command,
        Some(Command::Workspace {
            action: None,
            resumed: true
        })
    );
    carry_is_safe(
        uze_terminal::workspace_is_running(),
        opens_a_client,
        uze_application::earlier::holds_uncarried_records(home),
        || (0..if resumed { 2 } else { 1 }).any(|_| no_client_is_attached()),
    )
}

fn carry_is_safe(
    workspace_runs: bool,
    opens_a_client: bool,
    uncarried: bool,
    no_client_attached: impl FnOnce() -> bool,
) -> bool {
    !workspace_runs || (opens_a_client && (!uncarried || no_client_attached()))
}

fn no_client_is_attached() -> bool {
    match uze_terminal::usage() {
        Ok(uze_terminal::Usage::NotRunning) => true,
        Ok(uze_terminal::Usage::Running(report)) => report.clients.count == 0,
        _ => false,
    }
}

fn dispatch(cli: Cli, home: UzeHome) -> Result<()> {
    let uncarried = if may_carry_the_home(&home, &cli.command) {
        uze_application::earlier::carry_all(&home)
    } else {
        Vec::new()
    };
    // Before anything is drawn or printed, so the CLI's first line and the
    // TUI's first frame are already in the operator's theme. A theme that
    // will not load reports itself here and is otherwise ignored — see
    // `theme::install`.
    let problems = uze::theme::install(&home);
    if !answers_for_the_active_theme(&cli.command) {
        for problem in problems {
            progress::warn(&problem.to_string());
        }
    }
    for said in uncarried {
        progress::warn(&said);
    }
    // Same moment, same reason: the first keystroke the TUI reads should
    // already mean what the operator said it means.
    for problem in uze::keymap::install(&home) {
        progress::warn(&problem.to_string());
    }
    let verbose = cli.verbose;
    let Some(command) = cli.command else {
        die_quietly_on_a_closed_pipe();
        print_root_help();
        return Ok(());
    };
    if let Command::Workspace { action, resumed } = command {
        return match action {
            None => open_workspace(home, verbose, resumed),
            Some(WorkspaceAction::Stop) => {
                if uze_terminal::stop().map_err(terminal_error)? {
                    progress::success("workspace stopped");
                } else {
                    progress::success("no workspace running");
                }
                Ok(())
            }
            Some(WorkspaceAction::Allow { path }) => {
                allow_project_commands(&UzeApplication::from_env(home)?, &context_path(path))
            }
            Some(WorkspaceAction::Revoke { path }) => {
                revoke_project_commands(&UzeApplication::from_env(home)?, &context_path(path))
            }
        };
    }
    if let Command::Terminal {
        action: TerminalAction::HostPane { group, program },
    } = command
    {
        let refused: uze_terminal::RuntimeError = uze_terminal::host_pane(&group, &program).into();
        return Err(terminal_error(refused));
    }
    if let Command::Terminal {
        action: TerminalAction::Serve { project, palette },
    } = command
    {
        let palette = match palette {
            Some(spelling) => uze_terminal::Palette::from_spelling(&spelling).ok_or_else(|| {
                terminal_error(uze_terminal::RuntimeError::Protocol(format!(
                    "`--palette {spelling}` is not a palette this build wrote"
                )))
            })?,
            None => uze_terminal::Palette::default(),
        };
        // Every pane starts with the workspace's shims first on `PATH`: an
        // agent launched from the menu is started through its shim by path,
        // and this is what keeps one typed into a pane, or started by
        // another program there, going through it too. Nothing outside the
        // workspace is told.
        uze_terminal::put_first_on_pane_path(home.shims_dir());
        // This binary is the server, and the one a pane's program joins its
        // group through (`terminal host-pane`).
        if let Ok(executable) = std::env::current_exe() {
            uze_terminal::host_panes_with(executable);
        }
        return uze_terminal::serve(uze_terminal::SpaceSeat { project }, palette)
            .map_err(terminal_error);
    }
    // Ahead of the application: a check running detached from the command
    // that started it has no business seeding plugins on the way.
    if let Command::Upgrade { background } = command {
        if background {
            uze::self_update::check_now(&home);
            return Ok(());
        }
        return run_upgrade(&home);
    }
    // The same, for the way off the machine: nothing is seeded on it.
    if let Command::Uninstall { yes, purge, force } = command {
        die_quietly_on_a_closed_pipe();
        return run_uninstall(home, yes, purge, force);
    }
    // And for the way back: what it repairs may be what a bootstrap trips
    // over.
    if let Command::Doctor {
        repair: true,
        discard_leftovers,
        format,
    } = command
    {
        die_quietly_on_a_closed_pipe();
        return run_repair(home, format, discard_leftovers);
    }
    die_quietly_on_a_closed_pipe();
    let app = UzeApplication::from_env(home.clone())?;
    // Seed the default marketplace plugins (`plugins/uze`) on every CLI
    // invocation. This makes the Skill globally available without a manual
    // `ensure_default_plugins()` and heals its attachment after a binary update.
    // Best-effort: failures here must not block `doctor`/`list` etc.
    let _ = app.ensure_default_plugins();
    if let Ok(here) = std::env::current_dir() {
        uze_application::application::follow(&home, &here);
    }
    match command {
        Command::Add(add) => add_package(&app, add, verbose)?,
        Command::Install {
            project,
            trust,
            format,
        } => {
            let here = context_path(project.as_ref().map(PathBuf::from));
            if let Some(dots) = app.dots().here(&here)? {
                return install_dots(&app, &dots, trust, format);
            }
            let authority = trust_authority(trust, DeclaredBy::Project);
            let path = install_target(&app, project);
            let report = with_spinner("Installing project environment...", || {
                app.project()
                    .install(&context_path(path), authority.as_ref())
            })?;
            emit(format, &report, render_install);
            if matches!(format, OutputFormat::Text)
                && let uze_application::application::InstallReport::Installed(done) = &report
            {
                follow_up_on_installed(&app, done);
            }
            if let Some(failure) =
                undelivered_failure(report.undelivered()).or_else(|| report.not_in_catalogue())
            {
                return Err(failure);
            }
        }
        Command::Update {
            plugin,
            path,
            trust,
            machine,
            format,
        } => {
            let path = context_path(path);
            let authority = trust_authority(trust, DeclaredBy::at(&app, &path)?);
            let report = with_spinner("Updating...", || {
                app.project()
                    .update(&path, plugin.as_deref(), machine, authority.as_ref())
            })?;
            emit(format, &report, |report| {
                if verbose {
                    render_update_report(report)
                } else {
                    render_update_summary(report)
                }
            });
            if matches!(format, OutputFormat::Text) {
                let gaps = render_requirement_gaps_of(
                    &app,
                    report.outcomes.iter().filter_map(|outcome| {
                        use uze_application::application::UpdateOutcome;
                        match outcome {
                            UpdateOutcome::Moved { plugin, .. }
                            | UpdateOutcome::FollowedLink { plugin, .. } => Some(plugin.as_str()),
                            _ => None,
                        }
                    }),
                );
                print!("{}", progress::for_terminal(&gaps));
            }
            if let Some(failure) =
                undelivered_failure(report.undelivered()).or_else(|| report.not_in_catalogue())
            {
                return Err(failure);
            }
            let blocked: Vec<&str> = report.blocked().collect();
            if !blocked.is_empty() {
                return Err(uze_application::UzeError::LifecycleBlocked(format!(
                    "update of `{}` was blocked by drifted managed state and left as it was; \
                     the report above says what happened to every other package",
                    blocked.join("`, `")
                )));
            }
        }
        Command::Remove {
            plugin,
            machine,
            format,
        } => {
            if machine {
                let report =
                    with_spinner(&format!("Removing {plugin} from this machine..."), || {
                        app.plugins().remove(&plugin)
                    })?;
                emit(format, &report, render_remove);
                if let RemovePluginReport::Blocked { report, plan } = &report {
                    return Err(blocked("removal", &report.package_id, plan));
                }
                return Ok(());
            }
            let current_dir = cwd()?;
            let dots = app.dots().here(&current_dir)?;
            let place = match &dots {
                Some(dots) => format!("the dots {dots}"),
                None => "this project".to_owned(),
            };
            let report = with_spinner(&format!("Removing {plugin} from {place}..."), || {
                app.project().remove(&plugin, &current_dir)
            })?;
            match report {
                RemoveProjectPluginReport::Removed {
                    ref rules,
                    ref still_applies,
                    ..
                } => emit(format, &report, |_| {
                    render_project_remove(&plugin, &place, rules, still_applies.as_deref())
                }),
                // Strictly project-scoped without `-m`, by design (ADR-019):
                // neither of these falls through to machine-level removal.
                // `?` below surfaces `uze_application::UzeError::
                // {NoProjectEnvironment, PluginNotUsedByProject}` through the
                // same `uze: {error}` path every other failure uses.
                RemoveProjectPluginReport::NothingDeclared => {
                    return Err(uze_application::UzeError::NoProjectEnvironment { plugin });
                }
                RemoveProjectPluginReport::NotDeclared { .. } if dots.is_some() => {
                    return Err(uze_application::UzeError::Dots {
                        reason: format!("`{plugin}` is not declared by {place}"),
                        next: Some(format!("uze remove {plugin} -m")),
                    });
                }
                RemoveProjectPluginReport::NotDeclared { .. } => {
                    return Err(uze_application::UzeError::PluginNotUsedByProject { plugin });
                }
            }
        }
        Command::Inspect {
            plugin,
            harness,
            format,
        } => {
            let report = app.plugins().inspect_on(&plugin, harness.as_deref())?;
            emit(format, &report, |report| render_inspection(report, verbose));
        }
        Command::Status {
            path,
            machine,
            format,
        } => {
            let root = context_path(path);
            // No project here is an answer, not a fault: the machine read
            // model — what is installed, from where, and its freshness —
            // instead of the project's own report with the project absent.
            // `-m` states the machine read model even inside a project.
            if !machine {
                if let Some(dots) = app.dots().here(&root)? {
                    emit(format, &app.dots().status(&dots)?, render_dots_status);
                    return Ok(());
                }
                match app.health().project_status(&root) {
                    Ok(status) => {
                        emit(format, &status, render_status);
                        return Ok(());
                    }
                    Err(uze_application::UzeError::NoProject { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
            let asked = if machine {
                MachineAsked::Explicitly
            } else {
                MachineAsked::NoProjectHere
            };
            emit(format, &app.health().machine_status()?, |report| {
                render_machine_status(report, asked)
            });
        }
        Command::Agent { action } => run_agent(&app, action)?,
        Command::Config { action } => run_config(&app, &home, action, verbose)?,
        Command::Market { action } => run_market(&app, action)?,
        Command::Dots { action } => run_dots(&app, action)?,
        Command::Doctor { format, .. } => {
            let spinner = progress::spinner("Running diagnostics");
            let mut report = app.health().report();
            // The terminal runtime is this binary's to ask about its own
            // endpoint, not the application's.
            if let Some(stale) =
                uze_application::application::TerminalEndpoint::stale(&WorkspaceEndpoint)
            {
                report
                    .health
                    .push(uze_application::application::HealthFinding::stale_endpoint(
                        &stale,
                    ));
            }
            // The keyboard is this binary's, not the application's: what the
            // installed extensions' keys meet is asked of the keymap in force.
            report.machine_concerns.extend(
                uze::keymap::extension_collisions(&app)
                    .into_iter()
                    .map(|detail| uze_application::application::MachineConcern {
                        subject: "keys".to_owned(),
                        detail,
                    }),
            );
            spinner.finish_and_clear();
            emit(format, &report, render_doctor);
            // A failure fails the command, so a script or CI can ask; a
            // warning does not, or every freshly set-up machine would.
            if !doctor_findings(&report).problems.is_empty() {
                EXIT_CODE.store(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
        Command::Usage { format } => report_usage(&app, format)?,
        Command::Setup { arguments } => run_setup_command(&app, &home, &arguments, verbose)?,
        Command::External(args) => run_shorthand(&app, args, verbose)?,
        Command::Workspace { .. } | Command::Terminal { .. } | Command::Shell { .. } => {
            unreachable!("workspace commands return before application setup")
        }
        Command::Confine { .. } => {
            unreachable!("the confinement helper is answered before the command line is parsed")
        }
        Command::Upgrade { .. } => {
            unreachable!("the release check returns before application setup")
        }
        Command::Uninstall { .. } => {
            unreachable!("uninstall returns before application setup")
        }
    }
    Ok(())
}

/// Whether a command ends by saying what it knows about releases. Not the
/// surfaces whose reader is not a person at a prompt — an agent, a hook, the
/// terminal server — and not the TUI, which says it in its own sidebar.
fn tells_about_releases(command: &Command) -> bool {
    !matches!(
        command,
        Command::Agent { .. }
            | Command::Workspace { .. }
            | Command::Terminal { .. }
            | Command::Shell { .. }
            | Command::Confine { .. }
            | Command::Upgrade { .. }
            | Command::Uninstall { .. }
    )
}

fn run_upgrade(home: &UzeHome) -> Result<()> {
    use uze::self_update::Upgrade;
    let outcome = with_spinner("Checking for a new release", || {
        uze::self_update::upgrade(home).map_err(uze_application::UzeError::Upgrade)
    })?;
    match outcome {
        Upgrade::Current(version) => progress::success(&format!("uze {version} is the latest")),
        Upgrade::Replaced { from, to } => {
            print!(
                "{}",
                progress::change_report(
                    "upgrade",
                    &progress::change(
                        progress::Change::Updated,
                        "uze",
                        Some(&format!("{from}..{to}"))
                    ),
                    "upgraded",
                )
            );
            println!(
                "{}",
                progress::label(format!("open workspaces keep {from} until restarted"))
            );
        }
        Upgrade::NotInstalled {
            running,
            placed,
            latest,
        } => {
            let running =
                running.map_or_else(|| "this uze".to_owned(), |path| path.display().to_string());
            let reason = match placed {
                Some(placed) => format!(
                    "the install script placed uze at {}, but the uze that ran is {running}",
                    placed.display()
                ),
                None => format!("{running} was not placed by the install script"),
            };
            return Err(uze_application::UzeError::Upgrade(format!(
                "not upgraded to {latest}: {reason}; update it the way it was installed, or \
                 install the release with the script"
            )));
        }
    }
    Ok(())
}

/// The workspace launches agents through harnesses set up for it, so what
/// this machine has is settled before the first frame
/// ([`set_up_before_opening`]) rather than left to a pane that never
/// starts.
#[tracing::instrument(name = "tui.open_workspace", skip_all)]
fn open_workspace(home: UzeHome, verbose: bool, resumed: bool) -> Result<()> {
    // Started inside one of the running client's own panes: a client
    // inside a client is never what that means. Open a space for this
    // directory in the uze already running, and leave.
    if std::env::var_os("UZE_PANE").is_some() {
        let project = uze_application::project_root_of(&cwd()?);
        // Home is where a shell starts, not a project somebody chose: a
        // launch there opens nothing, here as on a first launch.
        if uze_platform::home::is_home(&project) {
            println!("Already running. Start it in a project to open that project's space.");
            return Ok(());
        }
        let label = uze_terminal::open_space(uze_terminal::SpaceSeat {
            project: project.clone(),
        })
        .map_err(terminal_error)?;
        println!(
            "opened space `{label}` for {} in the running uze",
            project.display()
        );
        return Ok(());
    }
    if std::io::stdout().is_terminal() && std::io::stdin().is_terminal() {
        // Seeding default marketplace plugins happens inside the TUI's own
        // startup worker (see `ui::spawn_startup`), off the
        // terminal-takeover path — running it here, synchronously, before
        // the alternate screen is even entered, left the terminal looking
        // frozen for however long harness detection took.
        set_up_before_opening(&home, verbose, resumed)?;
    }
    match uze::ui::run(home.clone(), resumed)? {
        uze::ui::Ended::Quit => Ok(()),
        // Only once the terminal is the shell's again: the release that
        // takes this process's place enters it afresh.
        uze::ui::Ended::Restart => Err(uze_application::UzeError::Upgrade(
            uze::self_update::restart(&home),
        )),
    }
}

/// The machine-checkable half of ADR-019's soundness argument for
/// `<plugin>@<market>` shorthand dispatch (`docs/adr/019-explicit-project-
/// machine-boundary-in-cli-command-grammar.md`): a first argument is
/// classified as shorthand iff it contains `@`, which is sound only as
/// long as no built-in command name — at any nesting level — ever
/// contains `@` itself. This walks `clap`'s own generated command tree
/// (not a hand-maintained list) so the guarantee cannot silently rot as
/// commands are added.
#[cfg(test)]
mod carry_gate_tests {
    use super::carry_is_safe;

    #[test]
    fn the_home_is_carried_only_with_no_client_that_may_read_its_earlier_names() {
        assert!(carry_is_safe(false, false, true, || panic!(
            "no server to ask"
        )));
        assert!(
            !carry_is_safe(true, false, true, || panic!("only a client starting asks")),
            "a command beside a running workspace leaves it"
        );
        assert!(carry_is_safe(true, true, true, || true), "the restart");
        assert!(
            !carry_is_safe(true, true, true, || false),
            "a second client beside one still open"
        );
        assert!(
            carry_is_safe(true, true, false, || panic!("nothing left to move")),
            "what is left after the records moved goes without asking"
        );
    }
}

#[cfg(test)]
mod grammar_tests {
    use clap::CommandFactory;

    use super::Cli;

    fn leaf_and_group_names(command: &clap::Command, out: &mut Vec<String>) {
        for sub in command.get_subcommands() {
            out.push(sub.get_name().to_owned());
            leaf_and_group_names(sub, out);
        }
    }

    #[test]
    fn no_command_or_subcommand_name_anywhere_in_the_tree_contains_at() {
        let mut names = Vec::new();
        leaf_and_group_names(&Cli::command(), &mut names);
        assert!(
            !names.is_empty(),
            "sanity: the command tree must not be empty"
        );
        let offenders: Vec<&String> = names.iter().filter(|name| name.contains('@')).collect();
        assert!(
            offenders.is_empty(),
            "a built-in command name contains '@', which would make it \
             ambiguous with <plugin>@<market> shorthand: {offenders:?}"
        );
    }

    /// `command_performance::current_leaf_commands` already proves this
    /// indirectly (its own exhaustiveness test would fail if `external`
    /// leaked in as a real leaf), but this asserts it directly: the
    /// shorthand's `External` variant must never surface as a named,
    /// discoverable subcommand — it exists only as `clap`'s fallback.
    #[test]
    fn external_subcommand_is_not_a_named_leaf() {
        let mut names = Vec::new();
        leaf_and_group_names(&Cli::command(), &mut names);
        assert!(
            !names.iter().any(|name| name == "external"),
            "the shorthand fallback must never appear as a discoverable command name"
        );
    }

    /// Every name on record is lowercase, so every argument that names a
    /// plugin, a marketplace or an alias is forgiven the case it was typed
    /// in before anything resolves. A `name@marketplace` spec is not here:
    /// it is lowercased where it is parsed.
    #[test]
    fn every_typed_name_argument_arrives_lowercase() {
        use clap::Parser;
        for argv in [
            vec!["add", "-m", "x@y", "--alias", "MiXeD"],
            vec!["update", "MiXeD"],
            vec!["remove", "MiXeD"],
            vec!["inspect", "MiXeD"],
            vec!["market", "remove", "MiXeD"],
            vec!["market", "link", "MiXeD", "/checkout"],
            vec!["market", "unlink", "MiXeD"],
            vec!["market", "inspect", "MiXeD"],
            vec!["agent", "plugin", "create", "x", "--market", "MiXeD"],
        ] {
            let parsed = Cli::try_parse_from(std::iter::once("uze").chain(argv.iter().copied()))
                .unwrap_or_else(|error| panic!("{argv:?}: {error}"));
            let parsed = format!("{parsed:?}");
            assert!(
                parsed.contains("mixed") && !parsed.contains("MiXeD"),
                "{argv:?} kept the typed case: {parsed}"
            );
        }
        let shorthand =
            super::ShorthandArgs::try_parse_from(["uze", "x@y", "--alias", "MiXeD"]).unwrap();
        assert_eq!(shorthand.add.alias.as_deref(), Some("mixed"));
    }

    /// Context lives on the agent's surface and nowhere else. A root
    /// `context` would put the same three verbs in front of a person who
    /// is served by `status` and `install`, and the audience split is the
    /// whole of why they moved.
    #[test]
    fn context_is_reached_only_through_the_agent_surface() {
        let command = Cli::command();
        assert!(
            command
                .get_subcommands()
                .all(|sub| sub.get_name() != "context"),
            "`context` must not be a root command"
        );
        let agent = command
            .get_subcommands()
            .find(|sub| sub.get_name() == "agent")
            .expect("the agent surface must exist");
        assert!(
            agent
                .get_subcommands()
                .any(|sub| sub.get_name() == "context"),
            "`agent context` must exist"
        );
        assert!(
            agent.is_hide_set(),
            "the agent surface is documented in the projected instructions, not in `uze --help`"
        );
    }
}

/// What `uze status` — the one context surface a person is expected to
/// read — must keep saying. The three verbs it replaced now answer to an
/// agent, so anything a person needs about the project's context has to
/// be legible here or nowhere.
#[cfg(test)]
mod status_output_tests {
    use uze_application::application::{
        DeclaredPlugins, EnvironmentDrift, HarnessContextDelivery, InstructionsFile, Portability,
        ProjectStatus, StatusHarness, StatusReport,
    };

    use super::{render_status, status_next_step};

    fn report(instructions: InstructionsFile, portability: Portability) -> ProjectStatus {
        let report = StatusReport {
            root: std::path::PathBuf::from("/project"),
            instructions,
            portability,
            harnesses: Vec::new(),
            packages_installed: 0,
            declared_plugins: DeclaredPlugins::Absent,
            drift: EnvironmentDrift::default(),
            issues: Vec::new(),
            held_back: Vec::new(),
            memory: Default::default(),
            rules: None,
            plugin_rules: Default::default(),
        };
        ProjectStatus {
            report,
            steps_not_spelled_here: Vec::new(),
            dots: None,
            steps_only_in_sh: Vec::new(),
            commands_awaiting_approval: None,
            extensions: Vec::new(),
        }
    }

    fn present() -> InstructionsFile {
        InstructionsFile {
            path: std::path::PathBuf::from("/project/AGENTS.md"),
            exists: true,
        }
    }

    fn absent() -> InstructionsFile {
        InstructionsFile {
            path: std::path::PathBuf::from("/project/AGENTS.md"),
            exists: false,
        }
    }

    fn not_running(not_portable: Option<&str>) -> ProjectStatus {
        let mut status = report(present(), Portability::Portable);
        status.steps_not_spelled_here =
            vec![uze_application::application::services::StepNotSpelledHere {
                step: uze_application::PolicyStep::Gate,
                command: "make 2>&1 | cat".to_owned(),
                platform: "windows",
                not_portable: not_portable.map(str::to_owned),
            }];
        status
    }

    #[test]
    fn a_command_with_no_spelling_here_names_the_spelling_it_lacks() {
        let text = render_status(&not_running(None));
        assert!(
            text.contains("gate `make 2>&1 | cat` has no `windows` spelling"),
            "{text}"
        );
        assert!(
            text.contains("every delivery from here is refused"),
            "{text}"
        );
        assert!(!text.contains("not portable"), "{text}");
    }

    #[test]
    fn a_line_that_is_not_portable_says_why_and_what_to_write() {
        let text = render_status(&not_running(Some("`2>&1` at column 6: a program's stderr")));
        assert!(text.contains("not portable: `2>&1` at column 6"), "{text}");
        assert!(
            text.contains("spell it under `posix` and `windows`"),
            "{text}"
        );
    }

    #[test]
    fn a_line_only_sh_runs_is_a_note_that_says_why() {
        let mut status = report(present(), Portability::Portable);
        status.steps_only_in_sh = vec![uze_application::application::services::StepOnlyInSh {
            step: uze_application::PolicyStep::Setup,
            command: "head -1 VERSION".to_owned(),
            not_portable: "`-1` at column 6: the portable `head` does not implement `-1`"
                .to_owned(),
        }];
        let text = render_status(&status);
        assert!(
            text.contains("setup `head -1 VERSION` runs only where `sh` does: `-1` at column 6"),
            "{text}"
        );
        assert!(
            text.contains("spell it under `posix` and `windows`"),
            "{text}"
        );
        assert_eq!(status_next_step(&status), None, "a note owes no step");
    }

    #[test]
    fn the_coverage_section_names_the_file_it_is_about() {
        let text = render_status(&report(present(), Portability::Portable));
        assert!(text.contains("AGENTS.md"), "{text}");
        assert!(text.contains("present"), "{text}");
        assert!(!text.contains("managed by UZE"), "{text}");
    }

    #[test]
    fn an_absent_file_is_the_finding_rather_than_a_silent_gap() {
        let text = render_status(&report(absent(), Portability::NoContext));
        assert!(text.contains("absent"), "{text}");
    }

    #[test]
    fn a_vendor_locked_project_is_owed_a_decision_never_a_command() {
        let step = status_next_step(&report(
            absent(),
            Portability::VendorLocked {
                files: vec![std::path::PathBuf::from("/project/CLAUDE.md")],
            },
        ))
        .expect("a vendor-locked project is owed something");
        assert!(!step.contains("uze "), "{step}");
        assert!(step.contains("AGENTS.md"), "{step}");
    }

    #[test]
    fn a_region_an_earlier_release_wrote_is_owed_the_command_that_removes_it() {
        let mut status = report(present(), Portability::Portable);
        status.report.drift.stale_projection = true;
        let step = status_next_step(&status).expect("a retired region is owed a command");
        assert_eq!(step, "uze install");
    }

    fn with_rules(
        rules: Vec<uze_application::application::RuleSummary>,
        not_rules: Vec<uze_application::application::NotARuleSummary>,
        directory_present: bool,
    ) -> ProjectStatus {
        let mut status = report(present(), Portability::Portable);
        status.report.rules = Some(uze_application::application::RulesReport {
            root: std::path::PathBuf::from("/project"),
            directory: ".agents/rules",
            present: directory_present,
            rules,
            not_rules,
            manifest: None,
            handed: Default::default(),
        });
        status
    }

    fn with_manifest(unreadable: Option<&str>, inherits: bool) -> ProjectStatus {
        let mut status = with_rules(
            vec![summary(".agents/rules/a.md", "always_on")],
            Vec::new(),
            true,
        );
        status.report.rules.as_mut().unwrap().manifest =
            Some(uze_application::application::ManifestSummary {
                path: ".agents/rules.json",
                unreadable: unreadable.map(str::to_owned),
                inherits,
            });
        status
    }

    #[test]
    fn a_manifest_that_does_not_parse_is_reported_and_needs_attention() {
        let status = with_manifest(Some("it is not JSON: EOF while parsing"), false);
        let text = crate::progress::unpainted(&render_status(&status));
        assert!(
            text.contains(".agents/rules.json: registers nothing, it is not JSON"),
            "{text}"
        );
        assert!(text.contains(".agents/rules.json does not parse"), "{text}");
    }

    #[test]
    fn a_manifest_that_inherits_is_reported_and_still_ready() {
        let status = with_manifest(None, true);
        let text = crate::progress::unpainted(&render_status(&status));
        assert!(
            text.contains(".agents/rules.json: `inherits` is not followed"),
            "{text}"
        );
        assert!(text.contains("ready"), "{text}");
    }

    fn summary(path: &str, trigger: &'static str) -> uze_application::application::RuleSummary {
        uze_application::application::RuleSummary {
            path: path.to_owned(),
            trigger,
            patterns: Vec::new(),
            description: None,
            plugin: None,
        }
    }

    #[test]
    fn rules_are_counted_by_trigger() {
        let status = with_rules(
            vec![
                summary(".agents/rules/a.md", "glob"),
                summary(".agents/rules/b.md", "glob"),
                summary(".agents/rules/c.md", "always_on"),
            ],
            Vec::new(),
            true,
        );
        let text = crate::progress::unpainted(&render_status(&status));
        assert!(text.contains("Rules"), "{text}");
        assert!(
            text.contains(".agents/rules   3 rules · 1 always_on · 2 glob"),
            "{text}"
        );
        assert!(
            text.contains("ready"),
            "a clean set leaves the project ready: {text}"
        );
    }

    #[test]
    fn a_plugins_rules_are_counted_apart_from_the_projects_own() {
        let copy = |rule: &str, trigger| uze_application::application::RuleSummary {
            plugin: Some("acme-conventions@acme".to_owned()),
            ..summary(
                &format!(".agents/rules/acme-conventions@acme/{rule}"),
                trigger,
            )
        };
        let mut status = with_rules(
            vec![
                summary(".agents/rules/a.md", "glob"),
                summary(".agents/rules/b.md", "always_on"),
                copy("one.md", "glob"),
                copy("two.md", "glob"),
                copy("three.md", "always_on"),
            ],
            Vec::new(),
            true,
        );
        status.report.plugin_rules = uze_application::application::PluginRulesReport {
            plugins: vec![uze_application::application::PluginRulesStatus {
                plugin: "acme-conventions@acme".to_owned(),
                rules: Some(3),
                files: vec![uze_application::application::RuleCopyFinding {
                    path: ".agents/rules/acme-conventions@acme/two.md".to_owned(),
                    state: "drifted",
                }],
                unverified: None,
            }],
            undeclared: Vec::new(),
        };
        let text = crate::progress::unpainted(&render_status(&status));
        assert!(
            text.contains(".agents/rules           2 rules · 1 always_on · 1 glob"),
            "{text}"
        );
        assert!(
            text.contains("acme-conventions@acme   3 rules · ! 1 file not current"),
            "{text}"
        );
        assert!(
            text.contains(".agents/rules/acme-conventions@acme/two.md: differs from the installed acme-conventions@acme; delete it and `uze install` writes it again"),
            "the drifted file is named: {text}"
        );
        assert!(
            text.contains("1 plugin rule file out of step with the installed plugin"),
            "the headline says the project needs attention: {text}"
        );
    }

    #[test]
    fn a_file_that_is_not_a_rule_is_named_with_its_reason() {
        let status = with_rules(
            vec![summary(".agents/rules/ui.md", "glob")],
            vec![uze_application::application::NotARuleSummary {
                path: ".agents/rules/notes.md".to_owned(),
                reason: "has no frontmatter, so no `trigger`".to_owned(),
            }],
            true,
        );
        let text = crate::progress::unpainted(&render_status(&status));
        assert!(
            text.contains(".agents/rules/notes.md: has no frontmatter, so no `trigger`"),
            "{text}"
        );
        assert!(
            text.contains("1 file in .agents/rules not delivered"),
            "the headline says the project needs attention: {text}"
        );
    }

    #[test]
    fn each_installed_harness_says_how_the_rules_reach_it() {
        let mut status = with_rules(
            vec![summary(".agents/rules/ui.md", "glob")],
            Vec::new(),
            true,
        );
        let route = |route: &'static str, reason: &str| {
            Some(uze_application::application::StatusRulesRoute {
                route,
                in_part_with_the_launch: false,
                reason: reason.to_owned(),
            })
        };
        status.report.harnesses = vec![
            StatusHarness {
                rules: route("native", "reads .agents/rules itself"),
                ..harness("antigravity", "Antigravity")
            },
            StatusHarness {
                rules: route("engine", "the rules engine"),
                ..harness("claude", "Claude Code")
            },
            StatusHarness {
                rules: route("unsupported", "the engine is `sh`"),
                ..harness("codex", "Codex")
            },
            harness("opencode", "OpenCode"),
        ];
        let text = crate::progress::unpainted(&render_status(&status));
        let rules = &text[text.find("Rules").expect("a rules section")..];
        assert!(
            rules.contains("Antigravity") && rules.contains("native"),
            "{rules}"
        );
        assert!(rules.contains("through the rules engine"), "{rules}");
        assert!(
            rules.contains("not delivered: the engine is `sh`"),
            "{rules}"
        );
        assert!(
            !rules
                .lines()
                .take(6)
                .any(|line| line.starts_with("OpenCode")),
            "a harness that is not installed gets no route row: {rules}"
        );
    }

    /// What a checkout is handed from outside is counted by who it is from,
    /// what is left out is named, and a harness that takes part of it with a
    /// launch says so only where there is such a part.
    #[test]
    fn rules_from_outside_the_checkout_are_counted_and_those_left_out_named() {
        use uze_application::application::{HandedFrom, LeftOut, LeftOutBecause, StatusRulesRoute};
        let mut status = with_rules(Vec::new(), Vec::new(), false);
        let needs_the_launch = "the rest comes with the launch";
        status.report.harnesses = vec![StatusHarness {
            rules: Some(StatusRulesRoute {
                route: "native",
                in_part_with_the_launch: true,
                reason: needs_the_launch.to_owned(),
            }),
            ..harness("keeper", "The Keeper")
        }];
        let left_out = |status: &mut ProjectStatus, plugin: &str, because| {
            status.report.rules.as_mut().unwrap().handed.left_out = vec![LeftOut {
                plugin: plugin.to_owned(),
                because,
            }];
            crate::progress::unpainted(&render_status(status))
        };

        let rules_of = |text: &str| text[text.find("Rules").unwrap()..].to_owned();

        let alone = left_out(&mut status, "web@acme", LeftOutBecause::NobodyAddedIt);
        assert!(
            alone.contains("web@acme: its rules do not reach this project; `uze add web@acme -m`"),
            "{alone}"
        );
        assert!(!alone.contains(needs_the_launch), "{alone}");

        status.report.rules.as_mut().unwrap().handed.from = vec![HandedFrom {
            name: "payments".to_owned(),
            rules: vec![
                summary("/dots/payments/.agents/rules/a.md", "always_on"),
                summary("/dots/payments/.agents/rules/b.md", "glob"),
            ],
        }];
        let inside = left_out(&mut status, "mine@acme", LeftOutBecause::NotOfTheDots);
        assert!(
            inside.contains("payments        2 rules · 1 always_on · 1 glob"),
            "{inside}"
        );
        assert!(
            inside
                .contains("mine@acme: its rules are left out, since the dots does not declare it"),
            "{inside}"
        );
        assert!(
            inside.contains(&format!("· {needs_the_launch}"))
                && rules_of(&inside).contains("✓ native"),
            "{inside}"
        );

        status.report.harnesses[0].agent_context = Some("signed out".to_owned());
        let stopped = crate::progress::unpainted(&render_status(&status));
        assert!(
            stopped.contains("! only in part") && !rules_of(&stopped).contains("✓ native"),
            "{stopped}"
        );
    }

    #[test]
    fn what_stops_every_rule_from_outside_is_said_in_one_line() {
        use uze_application::application::HandedStopped;
        let mut status = with_rules(Vec::new(), Vec::new(), false);
        for (stopped, said) in [
            (
                HandedStopped::UnreadableRecord,
                "! no rule of a dots or a plugin reaches this project; `uze doctor` says why\n",
            ),
            (
                HandedStopped::HeldBy(vec![
                    "`back` of `acme`".to_owned(),
                    "`back` of `billing`".to_owned(),
                ]),
                "! this clone is `back` of `acme` and `back` of `billing`, so no rule of a dots \
                 or a plugin reaches it; take it out of one `dots.yaml`\n",
            ),
        ] {
            let rules = status.report.rules.as_mut().unwrap();
            rules.handed.stopped = Some(stopped);
            let checked = crate::progress::unpainted(&crate::cli::render_rules_check(rules));
            assert!(checked.contains(said), "{checked}");
            let text = crate::progress::unpainted(&render_status(&status));
            assert!(text.contains(said), "{text}");
        }
    }

    #[test]
    fn a_checkout_without_rules_has_no_rules_section() {
        let text =
            crate::progress::unpainted(&render_status(&with_rules(Vec::new(), Vec::new(), false)));
        assert!(!text.contains("Rules"), "{text}");
    }

    #[test]
    fn a_healthy_project_is_owed_nothing() {
        assert!(status_next_step(&report(present(), Portability::Portable)).is_none());
    }

    fn fact(
        name: &str,
        scope: uze_application::application::memory::MemoryScope,
        origin: &str,
    ) -> uze_application::application::memory::Entry {
        uze_application::application::memory::Entry {
            name: name.to_owned(),
            description: format!("what {name} says"),
            kind: uze_application::application::memory::Kind::Project,
            scope,
            origin: origin.to_owned(),
            source: None,
            path: std::path::PathBuf::from(format!("/memory/{name}.md")),
            updated: None,
            writable: origin == "uze",
            proposed: false,
            cites: Vec::new(),
            missing: Vec::new(),
        }
    }

    fn harness(integration: &str, display_name: &str) -> StatusHarness {
        StatusHarness {
            integration: integration.to_owned(),
            display_name: display_name.to_owned(),
            context: Some(HarnessContextDelivery::Native),
            context_unread: None,
            agent_context: None,
            outdated: None,
            rules: None,
        }
    }

    /// Fifty facts listed one per line buried every other finding: status
    /// counts each scope by who keeps it, and names only what waits on the
    /// operator.
    #[test]
    fn memory_is_counted_per_scope_and_never_listed() {
        use uze_application::application::memory::{MemoryScope, UnreadableFact};
        let mut status = report(present(), Portability::Portable);
        status.report.harnesses = vec![harness("keeper", "The Keeper")];
        status.report.memory.entries = vec![
            fact("first", MemoryScope::Project, "keeper"),
            fact("second", MemoryScope::Project, "keeper"),
            fact("third", MemoryScope::Project, "uze"),
        ];
        let mut proposal = fact("proposed-rule", MemoryScope::Machine, "uze");
        proposal.proposed = true;
        status.report.memory.proposals = vec![proposal];
        status.report.memory.unreadable = vec![UnreadableFact {
            path: std::path::PathBuf::from("/memory/broken.md"),
            reason: "no front matter".to_owned(),
        }];

        let rendered = super::progress::unpainted(&render_status(&status));
        let line = |label: &str| {
            rendered
                .lines()
                .skip_while(|line| line.trim() != "Memory")
                .find(|line| line.trim_start().starts_with(label))
                .unwrap_or_else(|| panic!("no {label} line: {rendered}"))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(line("project"), "project 3 facts · 2 The Keeper · 1 uze");
        assert_eq!(line("machine"), "machine none");
        assert!(rendered.contains("proposed-rule"), "{rendered}");
        assert!(rendered.contains("/memory/proposed-rule.md"), "{rendered}");
        assert!(
            rendered.contains("/memory/broken.md: no front matter"),
            "{rendered}"
        );
        for listed in ["first", "second", "third", "what first says"] {
            assert!(!rendered.contains(listed), "{listed}: {rendered}");
        }
    }

    /// Every section that lists one thing per row starts its values in one
    /// column, a mark included.
    #[test]
    fn the_sections_of_status_share_one_value_column() {
        use uze_application::application::memory::MemoryScope;
        let mut status = report(present(), Portability::Portable);
        status.report.memory.entries = vec![fact("first", MemoryScope::Project, "uze")];

        let rendered = super::progress::unpainted(&render_status(&status));
        let value_at = |label: &str| {
            let line = rendered
                .lines()
                .find(|line| line.starts_with(&format!("  {label}")))
                .unwrap_or_else(|| panic!("no {label} line: {rendered}"));
            let gap = line
                .chars()
                .skip(2 + label.len())
                .take_while(|c| c.is_whitespace())
                .count();
            2 + label.len() + gap
        };
        assert_eq!(value_at("AGENTS.md"), value_at("project"), "{rendered}");
    }

    /// What concerns one harness is carried on it, and read back as the
    /// line it always was.
    #[test]
    fn a_harness_finding_reads_as_its_own_line() {
        let mut status = report(present(), Portability::Portable);
        let mut keeper = harness("keeper", "The Keeper");
        keeper.context_unread = Some("the project is not trusted".to_owned());
        keeper.agent_context = Some("no channel".to_owned());
        let mut idle = harness("idle", "Idle");
        idle.context = None;
        status.report.harnesses = vec![keeper, idle];

        let rendered = super::progress::unpainted(&render_status(&status));
        assert!(
            rendered.contains("! The Keeper: the project is not trusted"),
            "{rendered}"
        );
        assert!(rendered.contains("· The Keeper: no channel"), "{rendered}");
        assert!(rendered.contains("context needs reconciling"), "{rendered}");
        assert!(!rendered.contains("Idle"), "{rendered}");
        assert_eq!(status_next_step(&status), Some("uze install"));
    }

    /// A person who runs `uze status` and nothing else learns the workspace
    /// will not run the project's commands, and the verb that answers it.
    #[test]
    fn commands_awaiting_approval_are_owed_the_verb_that_approves_them() {
        let project = uze_testkit::temp::scratch("status-awaiting-approval");
        std::fs::write(
            project.join("agents.yaml"),
            "workspace:\n  gate: make test\n",
        )
        .unwrap();
        let home = super::UzeHome::at(project.join(".uze-home"));
        let mut status = report(present(), Portability::Portable);
        status.commands_awaiting_approval = super::UzeApplication::new(home, Vec::new())
            .workspace()
            .commands_awaiting_approval(&project);
        assert!(status.commands_awaiting_approval.is_some());

        assert_eq!(status_next_step(&status), Some("uze workspace allow"));
        let rendered = super::progress::unpainted(&render_status(&status));
        assert!(rendered.contains("1 command in agents.yaml"), "{rendered}");
        assert!(rendered.contains("approve"), "{rendered}");
    }
}

#[cfg(test)]
mod root_help_tests {
    use clap::CommandFactory;

    use super::{Cli, ROOT_COMMANDS, visible_subcommands};

    #[test]
    fn every_visible_command_is_listed_once_in_the_root_help() {
        let listed: Vec<&str> = ROOT_COMMANDS
            .iter()
            .flat_map(|(_, commands)| commands.iter().map(|(name, _, _)| *name))
            .collect();
        let mut visible: Vec<String> = visible_subcommands(&Cli::command())
            .map(|command| command.get_name().to_owned())
            .filter(|name| name != "help")
            .collect();
        visible.sort();
        let mut sorted = listed.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted, visible,
            "the root help lists exactly the visible commands"
        );
    }

    #[test]
    fn every_root_help_row_fits_an_80_column_terminal() {
        let name = ROOT_COMMANDS
            .iter()
            .flat_map(|(_, commands)| commands.iter())
            .map(|(name, _, _)| name.len())
            .max()
            .unwrap_or_default();
        let example = ROOT_COMMANDS
            .iter()
            .flat_map(|(_, commands)| commands.iter())
            .map(|(_, example, _)| example.len())
            .max()
            .unwrap_or_default();
        for (command, _, line) in ROOT_COMMANDS
            .iter()
            .flat_map(|(_, commands)| commands.iter())
        {
            let width = 2 + name + 2 + example + 2 + line.chars().count();
            assert!(width <= 80, "`{command}` is {width} columns wide");
        }
    }
}
