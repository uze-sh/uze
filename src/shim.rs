//! PATH shim entry point.
//!
//! This is the part of `uze` that runs when the binary is invoked under a
//! shim symlink name (`~/.uze/shims/<name>`, e.g. `claude`, `codex`,
//! `opencode`) rather than as `uze` itself — see
//! `UzeApplication::ensure_runtime_shim`, which is what creates that
//! symlink at `~/.uze/shims/<name>` as an ordinary part of
//! `uze setup <harness>`, for whichever integrations opt in. Which names
//! count is the registry's answer, never this file's.
//!
//! Deliberately thin, and deliberately generic: every vendor-specific
//! decision comes from `IntegrationPort::runtime_contribution`. This file
//! only detects the invocation, resolves the real binary, asks the matching
//! integration what to add, and `exec`s — no `UzeApplication`, no Store
//! scan, no marketplace refresh, no network. Those are exactly the costs
//! kept out of this hot path.
//!
//! `RUNTIME INFRASTRUCTURE`, not `CONTEXT DELIVERY POLICY` — this file
//! decides nothing about what a launch carries; it only launches whatever
//! the integration decided.

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
};

use uze_core::{
    UzeHome,
    harness_runtime::{self, HarnessRuntimeContribution, RuntimeContext},
};

use uze_application::{
    Asker,
    application::{CarriedFiles, follow, launch_rules, memory},
};
use uze_integrations::registry::IntegrationRegistry;
use uze_terminal::launch;
use uze_workspace::{continuity, conversation::Claim};

/// `None` when this process was not invoked through one of the registry's
/// shim names — the ordinary `uze <subcommand>` path in `main()` continues
/// unchanged, including a direct `uze` invocation.
pub fn detect() -> Option<String> {
    let argv0 = env::args_os().next()?;
    let name = uze_platform::executable::invoked_name(&argv0)?;
    // Asked by every `uze` there is, and answered without building the
    // registry when the name is UZE's own, which no harness is.
    if name == "uze" {
        return None;
    }
    let home = UzeHome::from_env().ok()?;
    let registry = IntegrationRegistry::builtin(&home).ok()?;
    registry
        .shim_names()
        .contains(&name.as_str())
        .then_some(name)
}

/// Diverges. On success this replaces the process image (`exec`) and never
/// returns to `main()`; on an unrecoverable failure (no real executable
/// found at all — nothing left to fail open *to*) it prints one line to
/// stderr and exits non-zero. Every other failure mode falls open to a
/// plain launch of the real binary — see the inline handling below.
pub fn run(shim_name: &str) -> ! {
    let original_args: Vec<OsString> = env::args_os().skip(1).collect();
    let home = match UzeHome::from_env() {
        Ok(home) => home,
        // `$HOME` itself is missing — there is no reliable `shims_dir` to
        // exclude, so a bare PATH search here could resolve back to this
        // very shim. This is the one case where "just try anyway" is less
        // safe than a clear, immediate error.
        Err(error) => die(&format!(
            "cannot resolve UZE_HOME/HOME ({error}); refusing to guess at a real `{shim_name}` \
             to avoid a possible shim loop"
        )),
    };
    // Journaled, not printed: stderr here is the pane the harness is about
    // to draw on, and what this decides — which conversation an agent came
    // back to, and why — is the first thing asked when one did not.
    let telemetry =
        uze::telemetry::init(uze::telemetry::Sink::journal(home.logs_dir(), "launcher"));
    let span = tracing::info_span!("shim", harness = shim_name);
    let _entered = span.enter();

    let bypass = env::var_os("UZE_BYPASS").is_some_and(|value| value != "0");

    // Reaching this line at all already means the shim symlink exists —
    // that is the entire opt-in signal (see
    // `IntegrationPort::supports_runtime_integration`'s doc comment). No
    // separate enabled/disabled state to read.
    let registry = match IntegrationRegistry::builtin(&home) {
        Ok(registry) => registry,
        Err(error) => die(&format!(
            "cannot compose the integration registry ({error}); refusing to guess at a real \
             `{shim_name}` to avoid a possible shim loop"
        )),
    };
    let integration = registry.by_shim_name(shim_name);

    // Resolve the real binary under the invoked name first, falling back to
    // any alternate names the integration declares (e.g. OpenCode's v2
    // installer names its binary `opencode2`, not `opencode`) — this is what
    // lets the shim dispatch to a differently-named real executable without
    // a physical alias file ever being created outside `$UZE_HOME`.
    let mut candidates = vec![shim_name];
    let mut install_locations = Vec::new();
    if let Some(integration) = &integration {
        candidates.extend(integration.runtime_executable_aliases());
        install_locations = integration.install_locations();
    }
    let executable = match harness_runtime::resolve_harness_executable(
        &candidates,
        &home.shims_dir(),
        &install_locations,
    ) {
        Some(path) => path,
        None => die(&format!(
            "no real `{shim_name}` executable found on PATH outside {} — is it installed?",
            home.shims_dir().display()
        )),
    };

    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let directories_in = |arguments: &[OsString]| -> Vec<PathBuf> {
        integration
            .iter()
            .flat_map(|integration| integration.directories_named_by(arguments))
            .map(|named| cwd.join(named))
            .filter(|named| named.is_dir())
            .collect()
    };
    let start_only_if_agreed = |directory: &Path| {
        // A plain `git pull` in a dots runs nothing of UZE's, and what belongs
        // to it is read from the record from here on.
        follow(&home, directory);
        if let Err(reason) = agreed_to_what_it_loads(&home, &registry, shim_name, directory) {
            eprintln!("uze: {reason}");
            std::process::exit(1);
        }
    };
    // Ahead of the bypass: that leaves out what UZE composes, and this is
    // about what the harness loads by itself.
    start_only_if_agreed(&cwd);
    for named in directories_in(&original_args) {
        start_only_if_agreed(&named);
    }
    if bypass {
        // Bypassed means composed of nothing, the agent's overrides
        // included; an agent that has some hears they were left out, since
        // its operator chose them and would otherwise look for them.
        if original_args.is_empty()
            && let Some(integration) = &integration
            && let Some((id, key)) = owned_identity()
            && let Some(note) = continuity::overrides_left_behind(
                &home,
                Claim {
                    id: &id,
                    key: &key,
                    cwd: &cwd,
                },
                *integration,
                "uze is bypassed",
            )
        {
            eprintln!("uze: {}.", uze_core::authored::inert(&note));
        }
        exec_or_die(
            &executable,
            &original_args,
            &HarnessRuntimeContribution::passthrough(),
            shim_name,
            telemetry,
        );
    }

    let mut contribution = match &integration {
        Some(integration) => integration.runtime_contribution(&RuntimeContext {
            cwd: &cwd,
            home: &home,
        }),
        None => HarnessRuntimeContribution::passthrough(),
    };

    if let Some(note) = &contribution.note {
        eprintln!(
            "uze: runtime projection unavailable ({}); launching {shim_name} without \
             portable context.",
            uze_core::authored::inert(note)
        );
    }

    // Only a launch the caller composed nothing of, and only one this
    // shim owns the identity of. The first is the cheapest rule that
    // keeps every promise: the harness's own session arguments win
    // because UZE never competes with them, a prompt on the command line
    // still starts what was asked for, and a resume spelled as a subcommand
    // is only ever prepended where nothing sits in front of it to break.
    if original_args.is_empty()
        && let Some(integration) = &integration
        && let Some((id, key)) = owned_identity()
    {
        let integrations: Vec<&dyn uze_core::integration::IntegrationPort> =
            registry.iter().collect();
        let session = continuity::plan_with(
            &home,
            Claim {
                id: &id,
                key: &key,
                cwd: &cwd,
            },
            *integration,
            continuity::Gathered {
                sections: &|ask| memory::context_sections(&home, ask, *integration, &integrations),
                rules: &|checkout| launch_rules(&home, checkout),
            },
        );
        let memory_off =
            (session.owned && harness_memory_off(&home) && !integration.writes_own_memory())
                .then(|| integration.memory_off())
                .flatten();
        if let Some(note) =
            session.compose(&mut contribution, memory_off, integration.flag_catalog())
        {
            eprintln!("uze: {}.", uze_core::authored::inert(&note));
        }
    }

    // An override of the agent's may name one as well.
    for named in directories_in(&contribution.extra_args) {
        start_only_if_agreed(&named);
    }

    exec_or_die(
        &executable,
        &original_args,
        &contribution,
        shim_name,
        telemetry,
    );
}

/// Whether the person agreed to what the harness would load as its own
/// configuration from `directory` in a dots, asked here when they did not.
/// It came with a repository somebody else may write to, so it starts
/// nothing unseen. An agent cannot answer, and neither can a launch with no
/// terminal. The reason it does not start, otherwise.
fn agreed_to_what_it_loads(
    home: &UzeHome,
    registry: &IntegrationRegistry,
    shim_name: &str,
    directory: &Path,
) -> std::result::Result<(), String> {
    let integrations: Vec<&dyn uze_core::integration::IntegrationPort> = registry.iter().collect();
    let said =
        |error: uze_core::UzeError| uze_core::authored::inert(&error.to_string()).into_owned();
    let Some(carried) = CarriedFiles::awaiting(home, &integrations, directory).map_err(said)?
    else {
        return Ok(());
    };
    let dots = carried.dots().to_owned();
    eprintln!(
        "\n{}{}\n",
        crate::progress::report_title(
            &format!("The dots {dots}"),
            Some("brings files an agent loads as its own configuration"),
        ),
        crate::cli::carried_rows(&carried.files)
    );
    if !can_agree(uze::asker::asker(), crate::prompt::interactive()) {
        return Err(format!(
            "not started: only you can agree to these files. Run {shim_name} in {} from a shell \
             of the workspace, and it asks",
            crate::progress::path(directory)
        ));
    }
    if crate::prompt::confirm(&format!("Start {shim_name} with these files?"), false) != Some(true)
    {
        return Err("not started".to_owned());
    }
    carried.agree(home).map_err(said)
}

/// Whether whoever started this launch may answer for the person: an agent may
/// not, with a terminal or without one.
fn can_agree(asker: Asker, at_a_terminal: bool) -> bool {
    asker == Asker::Operator && at_a_terminal
}

/// Whether the operator asked, in `config.toml`'s `[memory] native`, for
/// a harness's own memory to be off in the agents the workspace launches.
/// Anything but `off` keeps it as the operator configured it.
fn harness_memory_off(home: &uze_core::UzeHome) -> bool {
    uze_core::earlier::memory_native_setting(home).is_some_and(|setting| setting.trim() == "off")
}

/// The agent identity this launch owns, and the key it was issued, if it
/// carries one.
///
/// An identity has an owner: the process whose pid `UZE_SHIM_PID` names,
/// stamped by this shim at `exec`. Before any shim runs there is no owner,
/// and the first shim to read an identity with none takes it. A shim that
/// finds an owner other than itself is running inside that owner's launch
/// — a harness started by a harness, or by a person typing in its pane —
/// and treats the identity as absent: an ordinary invocation, which never
/// resumes the enclosing agent's conversation. The variable cannot simply
/// be removed for descendants, because the harness's own children — `uze
/// agent work name` among them — are the ones that need it.
fn owned_identity() -> Option<(String, String)> {
    let id = env::var(launch::AGENT_IDENTITY_VARIABLE).ok()?;
    if id.is_empty() {
        return None;
    }
    let key = env::var(launch::AGENT_KEY_VARIABLE).unwrap_or_default();
    let owner = env::var(launch::SHIM_PID_VARIABLE).ok();
    let own_pid = std::process::id().to_string();
    match owner {
        None => Some((id, key)),
        Some(pid) if pid == own_pid => Some((id, key)),
        Some(_) => None,
    }
}

/// Exact argv passthrough: `contribution.extra_args` are prepended before
/// the caller's original argv (argv[1..] as this process received it,
/// untouched — never reparsed). Environment additions are applied on top of
/// the inherited environment; nothing is cleared. On Unix this replaces the
/// process image via `exec`, so the real binary inherits this process's
/// stdin/stdout/stderr, controlling terminal, and pid directly — PTY,
/// signals (Ctrl+C), and exit code all fall out of that for free, which is
/// exactly why `exec` is used instead of spawn-and-wait.
///
/// `UZE_SHIM_NAME` and `UZE_SHIM_PID` are stamped unconditionally (even
/// under `UZE_BYPASS`, which only skips `contribution` — this is identity
/// bookkeeping, not runtime projection): the persistent terminal workspace
/// (`uze-terminal`) reads them back from the launched process's live
/// environment to recognize an agent pane, since a harness is free to
/// overwrite its own `comm` (e.g. Claude Code sets its process title to its
/// version string) in a way that erases the name a person actually typed.
/// The pid is what keeps the name attached to the one process it is about:
/// every descendant inherits the variables, and without it a plain shell
/// running under an agent would answer with that agent's identity.
fn exec_or_die(
    executable: &Path,
    original_args: &[OsString],
    contribution: &HarnessRuntimeContribution,
    shim_name: &str,
    telemetry: uze::telemetry::Telemetry,
) -> ! {
    let mut command = std::process::Command::new(executable);
    command.args(&contribution.extra_args);
    command.args(original_args);
    command.env(launch::SHIM_NAME_VARIABLE, shim_name);
    // Who the name is about — `exec` keeps this pid, so the stamp names the
    // very process that will carry it, and the agent identity it inherited
    // (if any) is owned by it from here on.
    command.env(launch::SHIM_PID_VARIABLE, std::process::id().to_string());
    for (key, value) in &contribution.extra_env {
        command.env(key, value);
    }
    // The harness inherits this launch's trace, and hands it on to every
    // process it starts — a `uze` among them adopts it. Flushed here
    // because `exec` never returns to drop anything.
    uze::telemetry::inject_into(&mut command);
    tracing::info!(executable = %executable.display(), "exec");
    telemetry.finish();
    run_replacing_process(command, executable)
}

fn run_replacing_process(mut command: std::process::Command, executable: &Path) -> ! {
    let error = uze_platform::process::run_in_place(&mut command);
    die(&format!(
        "failed to exec `{}`: {error}",
        executable.display()
    ));
}

fn die(message: &str) -> ! {
    eprintln!("uze: {}", uze_core::authored::inert(message));
    std::process::exit(127);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_person_at_a_terminal_agrees_to_what_a_dots_brings() {
        assert!(can_agree(Asker::Operator, true));
        assert!(!can_agree(Asker::Operator, false));
        assert!(!can_agree(Asker::AgentPane, true));
        assert!(!can_agree(Asker::AgentPane, false));
    }
}
