//! The runtime delivery for Claude Code — projecting a project's
//! `.agents/skills/` and `.agents/agents/` into the session via
//! `--add-dir`, entirely outside the project's own working tree. Claude
//! Code is the one harness that reads none of `.agents/` itself; see
//! `project_resource_projection` and `ClaudeIntegration::runtime_contribution`.
//! `AGENTS.md` is not projected: Claude Code reads it natively wherever the
//! project has no `CLAUDE.md` of its own (measured on 2.1.305, beside the
//! agent's own `--add-dir` `CLAUDE.md`).
//!
//! Which project this is, and which of those resources it actually has,
//! is `uze_core::project_context`'s single answer — never an upward walk of
//! this module's own.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use uze_core::{
    harness_runtime::{self, HarnessRuntimeContribution, RuntimeContext},
    project_context::{self, AgentsDirectoryResource, ProjectContext},
};

/// The vendor-documented (but undocumented-in-`--help`, empirically
/// confirmed) environment variable that makes
/// Claude Code treat a `--add-dir` directory's `CLAUDE.md` as loaded
/// instructions rather than only granting tool/file access to it.
pub(super) const RUNTIME_PROJECTION_ENV_VAR: &str = "CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD";
pub(super) const ADD_DIR_FLAG: &str = "--add-dir";
pub(super) const SETTINGS_FLAG: &str = "--settings";

/// Builds (or refreshes) `$UZE_HOME/runtime/projects/<id>/claude-code/`
/// with the project's `.agents/` resources linked in, entirely outside the
/// project's own working tree. Returns `Ok(None)` when `ctx.cwd` is not
/// inside a project carrying any portable context at all — that is not an
/// error, it is the correct passthrough case. Every fallible step returns `Err`
/// with a short, human-readable reason instead of a typed `UzeError`,
/// because the only thing the caller (`runtime_contribution`) ever does
/// with it is fold it into a fail-open passthrough note.
pub(super) fn claude_runtime_projection(
    ctx: &RuntimeContext,
) -> std::result::Result<Option<PathBuf>, String> {
    let context = project_context::resolve(ctx.cwd);
    if !context.has_any() {
        return Ok(None);
    }
    let runtime_dir = harness_runtime::prepare_projection(ctx.home, "claude-code", &context.root)
        .map_err(|error| error.to_string())?;

    for resource in AgentsDirectoryResource::ALL {
        project_resource_projection(&context, &runtime_dir, resource.directory_name())?;
    }

    Ok(Some(runtime_dir))
}

/// The project authors `.agents/`; UZE reads it and never writes into the
/// repository. Codex 0.158, OpenCode 2.0.18 and Antigravity 1.2.12 read
/// `./.agents/skills` on their own (Antigravity also `./.agents/agents`,
/// and Codex is handed those through its own launcher);
/// Claude Code 2.1.283 reads neither: its project roots are `.claude/skills`
/// and `.claude/agents`, and its binary names `.agents/skills` only in
/// `claude import`. It does discover both `.claude/` roots inside any
/// `--add-dir` target.
/// So each `.agents/<resource>/` is mirrored at
/// `<runtime_dir>/.claude/<resource>` as one directory link per resource.
/// A linked root is enough here: Claude follows it for Skills and agents
/// alike, and nothing is copied, so a Skill's supporting files stay beside
/// its `SKILL.md` exactly as the project wrote them. Linked as written, an
/// agent is named by Claude from its own `name`, else its file: the
/// logical name, which is the label every harness gives a project agent.
/// Measured without the launcher (neither reaches the model) and with it
/// (both do): the Lab's `context-project-skill-reaches-model` and
/// `context-project-agent-reaches-model`.
fn project_resource_projection(
    context: &ProjectContext,
    runtime_dir: &Path,
    resource: &str,
) -> std::result::Result<(), String> {
    let project_source = context
        .agents_directory
        .as_ref()
        .map(|directory| directory.join(resource));
    let projected = runtime_dir.join(".claude").join(resource);

    let Some(project_source) = project_source.filter(|path| path.is_dir()) else {
        // Nothing to project — remove a stale link left over from a
        // project that used to have `.agents/<resource>/` but no longer
        // does, so a dangling reference never lingers silently. `NotFound`
        // is tolerated: a concurrent projection may have already removed
        // it between the `is_symlink` check and this call.
        if projected.is_symlink() {
            match uze_platform::fs::remove_link(&projected) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        return Ok(());
    };

    let already_current = fs::read_link(&projected).is_ok_and(|target| target == project_source);
    if already_current {
        return Ok(());
    }

    let parent = projected
        .parent()
        .ok_or_else(|| format!("projected {resource} path has no parent directory"))?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;

    // Link into place through a unique temp name and an atomic `rename`,
    // never remove-then-symlink: two concurrent projections (a support
    // refresh racing a real shim launch, or two attached sessions) can both
    // pass the `already_current` check above and collide on `symlink`
    // (EEXIST), which degrades the whole contribution to passthrough — the
    // support popup then reports the harness as unavailable, and a real
    // launch drops `--add-dir` along with `AGENTS.md`. `rename` replaces
    // the previous link atomically and both writers converge on the same
    // target either way. Same nonce pattern `write_atomic` uses.
    let temporary = uze_core::persistence::temporary_path(&projected, parent);
    uze_core::persistence::create_symlink(&project_source, &temporary).map_err(|error| {
        let _ = uze_platform::fs::remove_link(&temporary);
        error.to_string()
    })?;
    if let Err(error) = uze_platform::fs::rename_link_over(&temporary, &projected) {
        let _ = uze_platform::fs::remove_link(&temporary);
        // Where the move is not atomic (Windows) a concurrent projection
        // can win it; every writer links the same source, so its link
        // standing there is this one's outcome too.
        let converged = fs::read_link(&projected).is_ok_and(|target| target == project_source);
        if !converged {
            return Err(error.to_string());
        }
    }
    Ok(())
}

/// Pure read-only predicate backing `runtime_contribution_would_activate`:
/// whether the project carries any portable context is the only condition
/// deciding whether `claude_runtime_projection` produces a contribution —
/// the writes that follow are idempotent refreshes, not part of it. Kept
/// separate so a status computation (the agent-support popup) never
/// touches the projection directory, which is exactly where the
/// launch-path races lived.
pub(super) fn projection_would_activate(ctx: &RuntimeContext) -> bool {
    project_context::resolve(ctx.cwd).has_any()
}

/// Builds the `HarnessRuntimeContribution` from a `claude_runtime_projection`
/// outcome — the mapping shared by `ClaudeIntegration::runtime_contribution`.
pub(super) fn runtime_contribution(ctx: &RuntimeContext) -> HarnessRuntimeContribution {
    match claude_runtime_projection(ctx) {
        Ok(Some(runtime_dir)) => HarnessRuntimeContribution {
            extra_args: vec![OsString::from(ADD_DIR_FLAG), runtime_dir.into_os_string()],
            extra_env: Vec::new(),
            note: None,
        },
        Ok(None) => HarnessRuntimeContribution::passthrough(),
        Err(reason) => HarnessRuntimeContribution::passthrough_with_note(reason),
    }
}

/// Claude's hook events and the report each makes, with `--hook-input`
/// reading the tool's name, path and call id from the JSON Claude hands a
/// hook on stdin. `Notification` reports only under
/// [`APPROVAL_NOTIFICATION`].
const REPORTED: &[(&str, &str)] = &[
    ("SessionStart", "session.started"),
    ("UserPromptSubmit", "turn.started"),
    ("Stop", "turn.finished"),
    ("PreToolUse", "tool.started"),
    ("PostToolUse", "tool.finished"),
    ("Notification", "approval.asked"),
];

/// The notification type of a permission prompt, as a `Notification`
/// hook's matcher names it: Claude also notifies an idle prompt, an
/// authentication and dialogs, none of which asks for an approval.
const APPROVAL_NOTIFICATION: &str = "permission_prompt";

/// The events [`reporter`] makes Claude report.
pub(super) const REPORTED_EVENTS: &[&str] = &[
    "session.started",
    "turn.started",
    "turn.finished",
    "tool.started",
    "tool.finished",
    "approval.asked",
];

/// A settings file of hooks running `uze agent report`, in the agent's own
/// directory, named by `--settings` on this launch alone: Claude merges it
/// with the operator's settings and runs it only in this session.
pub(super) fn reporter(
    ctx: &uze_core::integration::ReporterContext,
) -> Option<uze_core::integration::ContextContribution> {
    let uze = shell_quoted(&ctx.uze.to_string_lossy());
    let hooks: serde_json::Map<String, serde_json::Value> = REPORTED
        .iter()
        .map(|(hook, event)| {
            let mut entry = serde_json::json!({
                "hooks": [{
                    "type": "command",
                    "command": format!("{uze} agent report {event} --hook-input"),
                    "timeout": 5,
                }],
            });
            if hook.ends_with("ToolUse") {
                entry["matcher"] = serde_json::json!("*");
            } else if *hook == "Notification" {
                entry["matcher"] = serde_json::json!(APPROVAL_NOTIFICATION);
            }
            ((*hook).to_owned(), serde_json::json!([entry]))
        })
        .collect();
    let settings = serde_json::json!({ "hooks": hooks });
    let file = ctx.dir.join("reporter-settings.json");
    crate::shared::agent_context::write_private(
        &file,
        &serde_json::to_string_pretty(&settings).ok()?,
    )
    .ok()?;
    Some(uze_core::integration::ContextContribution {
        args: vec![OsString::from(SETTINGS_FLAG), file.into_os_string()],
        env: Vec::new(),
    })
}

/// `text` as one word for the shell Claude runs a hook's command in.
fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The agent's context as a `CLAUDE.md` inline in its own directory, added
/// to the launch. Inline rather than an `@import`, because an import from
/// outside the working directory raises Claude's one-time approval dialog.
/// The variable is set whether or not the project has portable context:
/// without it Claude reads none of an added directory's `CLAUDE.md`.
pub(super) fn agent_context(
    ctx: &uze_core::integration::AgentContext,
) -> uze_core::Result<uze_core::integration::ContextContribution> {
    crate::shared::agent_context::write_private(&ctx.dir.join("CLAUDE.md"), ctx.text)?;
    Ok(uze_core::integration::ContextContribution {
        args: vec![OsString::from(ADD_DIR_FLAG), ctx.dir.as_os_str().to_owned()],
        env: vec![(
            OsString::from(RUNTIME_PROJECTION_ENV_VAR),
            OsString::from("1"),
        )],
    })
}

#[cfg(test)]
mod runtime_projection_tests {
    use std::path::PathBuf;
    use uze_core::path::Canonical as _;

    use uze_core::harness_runtime::{self, RuntimeContext};
    use uze_core::home::UzeHome;
    use uze_core::integration::IntegrationPort;

    use crate::claude::ClaudeIntegration;

    #[test]
    fn no_agents_md_is_pure_passthrough() {
        let root = uze_testkit::temp::scratch("no-agents-md");
        // A `.git` boundary inside the scratch root: discovery must stop at
        // the first `.git` it finds walking up, so the test's outcome can
        // never depend on what else happens to live above the shared temp
        // dir (e.g. a stray `AGENTS.md` in `/tmp` from unrelated tooling).
        uze_testkit::git::mark_repository(&root);
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &root,
            home: &home,
        };
        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.is_passthrough());
        assert!(contribution.note.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Claude Code reads `AGENTS.md` itself, so the projection carries no
    /// import of it: one would load the same instructions twice.
    #[test]
    fn agents_md_is_left_to_claude_and_the_project_working_tree_stays_untouched() {
        let root = uze_testkit::temp::scratch("with-agents-md");
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary content\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };

        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.note.is_none(), "{:?}", contribution.note);
        assert!(contribution.extra_env.is_empty());
        assert_eq!(
            contribution.extra_args[0],
            std::ffi::OsString::from("--add-dir")
        );
        let runtime_dir = PathBuf::from(&contribution.extra_args[1]);
        assert!(runtime_dir.starts_with(home.runtime_dir()));

        assert!(!runtime_dir.join("CLAUDE.md").exists());

        // The project's own working tree must never gain a file from this.
        let project_entries: Vec<_> = std::fs::read_dir(&project)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(project_entries, vec![std::ffi::OsString::from("AGENTS.md")]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn repeated_projection_for_the_same_project_is_idempotent() {
        let root = uze_testkit::temp::scratch("idempotent");
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("AGENTS.md"), "v1\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());

        let first = integration.runtime_contribution(&ctx);
        let second = integration.runtime_contribution(&ctx);
        assert_eq!(first, second, "same project must yield the same plan");

        // Same project id both times: no second project directory was
        // created under the runtime tree's `projects` tenant.
        let entries: Vec<_> = std::fs::read_dir(home.runtime_projects_dir())
            .unwrap()
            .collect();
        assert_eq!(entries.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_path_containing_spaces_is_handled_safely() {
        let root = uze_testkit::temp::scratch("spaces");
        let project = root.join("a project with spaces");
        std::fs::create_dir_all(project.join(".agents").join("skills")).unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };

        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.note.is_none(), "{:?}", contribution.note);
        let runtime_dir = PathBuf::from(&contribution.extra_args[1]);
        let projected_skills =
            std::fs::read_link(runtime_dir.join(".claude").join("skills")).unwrap();
        assert!(projected_skills.starts_with(project.canonical().unwrap()));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unwritable_runtime_dir_falls_open_to_passthrough_with_a_note() {
        let root = uze_testkit::temp::scratch("unwritable");
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));

        // Occupy the exact path the projection needs as a *file* instead of
        // a directory, so `create_dir_all` fails deterministically without
        // needing real permission games.
        let agents_md = project.join("AGENTS.md").canonical().unwrap();
        let project_id = harness_runtime::project_id_for(agents_md.parent().unwrap());
        let blocked_path = home.runtime_projection_dir("claude-code", &project_id);
        std::fs::create_dir_all(blocked_path.parent().unwrap()).unwrap();
        std::fs::write(&blocked_path, b"not a directory").unwrap();

        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.is_passthrough());
        assert!(contribution.note.is_some(), "expected a fail-open note");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_skills_and_agents_are_symlinked_into_the_runtime_dir() {
        let root = uze_testkit::temp::scratch("skills");
        let project = root.join("project");
        let skills_dir = project.join(".agents").join("skills").join("demo-skill");
        let agents_dir = project.join(".agents").join("agents");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::create_dir_all(&agents_dir).unwrap();
        std::fs::write(skills_dir.join("SKILL.md"), "canary skill\n").unwrap();
        std::fs::write(agents_dir.join("reviewer.md"), "canary agent\n").unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };

        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.note.is_none(), "{:?}", contribution.note);
        let runtime_dir = PathBuf::from(&contribution.extra_args[1]);

        let projected_skills = runtime_dir.join(".claude").join("skills");
        assert!(projected_skills.is_symlink());
        assert_eq!(
            std::fs::read_link(&projected_skills).unwrap(),
            project.join(".agents").join("skills").canonical().unwrap()
        );
        let skill_body =
            std::fs::read_to_string(projected_skills.join("demo-skill").join("SKILL.md")).unwrap();
        assert_eq!(skill_body, "canary skill\n");

        let projected_agents = runtime_dir.join(".claude").join("agents");
        assert!(projected_agents.is_symlink());
        assert_eq!(
            std::fs::read_link(&projected_agents).unwrap(),
            project.join(".agents").join("agents").canonical().unwrap()
        );
        let agent_body = std::fs::read_to_string(projected_agents.join("reviewer.md")).unwrap();
        assert_eq!(agent_body, "canary agent\n");

        // The project's own working tree must never gain a file from this.
        let project_entries = std::fs::read_dir(&project)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            project_entries,
            [".agents", "AGENTS.md"]
                .into_iter()
                .map(std::ffi::OsString::from)
                .collect::<std::collections::BTreeSet<_>>()
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn no_project_agents_directory_projects_no_symlinks() {
        let root = uze_testkit::temp::scratch("no-agents-dir");
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };

        let contribution = ClaudeIntegration::new(root.join("claude-home"), home.clone())
            .runtime_contribution(&ctx);
        assert!(contribution.note.is_none(), "{:?}", contribution.note);
        let runtime_dir = PathBuf::from(&contribution.extra_args[1]);
        assert!(!runtime_dir.join(".claude").join("skills").exists());
        assert!(!runtime_dir.join(".claude").join("agents").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_removed_project_agents_directory_drops_stale_symlinks() {
        let root = uze_testkit::temp::scratch("removed-agents-dir");
        let project = root.join("project");
        let skills_dir = project.join(".agents").join("skills").join("demo-skill");
        let agents_dir = project.join(".agents").join("agents");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::create_dir_all(&agents_dir).unwrap();
        std::fs::write(skills_dir.join("SKILL.md"), "canary skill\n").unwrap();
        std::fs::write(agents_dir.join("reviewer.md"), "canary agent\n").unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());

        let first = integration.runtime_contribution(&ctx);
        let runtime_dir = PathBuf::from(&first.extra_args[1]);
        let projected_skills = runtime_dir.join(".claude").join("skills");
        let projected_agents = runtime_dir.join(".claude").join("agents");
        assert!(projected_skills.is_symlink());
        assert!(projected_agents.is_symlink());

        std::fs::remove_dir_all(project.join(".agents")).unwrap();
        let second = integration.runtime_contribution(&ctx);
        assert!(second.note.is_none(), "{:?}", second.note);
        assert!(!projected_skills.exists() && !projected_skills.is_symlink());
        assert!(!projected_agents.exists() && !projected_agents.is_symlink());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn status_projection_predicate_is_read_only_and_agrees() {
        let root = uze_testkit::temp::scratch("status-read-only");
        let project = root.join("project");
        let skills_dir = project.join(".agents").join("skills");
        std::fs::create_dir_all(&skills_dir).unwrap();
        // A `.git` boundary pins the resolved project root to `project`
        // itself, so nothing above the shared temp directory can change
        // what this test resolves.
        uze_testkit::git::mark_repository(&project);
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());

        // The status predicate agrees with the real contribution's decision
        // for a healthy project...
        assert!(integration.runtime_contribution_would_activate(&ctx));

        // ...but a status *read* performs no writes: no projection
        // directory, no links — nothing the popup does may
        // ever touch the runtime tree (that was the launch-path race
        // source: status recomputation writing the projection). The
        // read-only assertion must come before the real contribution,
        // which is allowed — and expected — to write.
        let runtime_dir =
            home.runtime_projection_dir("claude-code", &harness_runtime::project_id_for(&project));
        assert!(!runtime_dir.exists());
        assert!(!integration.runtime_contribution(&ctx).is_passthrough());

        // Losing AGENTS.md does not switch the projection off: `.agents/`
        // is delivered on its own terms, so the Skills this project has
        // keep reaching the session.
        std::fs::remove_file(project.join("AGENTS.md")).unwrap();
        assert!(integration.runtime_contribution_would_activate(&ctx));
        assert!(!integration.runtime_contribution(&ctx).is_passthrough());
        assert!(runtime_dir.join(".claude").join("skills").is_symlink());

        // Nothing portable left at all → inactive, matching the real
        // contribution's passthrough.
        std::fs::remove_dir_all(project.join(".agents")).unwrap();
        assert!(!integration.runtime_contribution_would_activate(&ctx));
        assert!(integration.runtime_contribution(&ctx).is_passthrough());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn concurrent_projection_calls_never_degrade_to_passthrough() {
        // The TUI refreshes agent support from a background thread on every
        // dropdown open and at attach, a real `claude` launch through the
        // shim projects at the same time, and a second attached session
        // adds a third concurrent writer — all racing this projection's
        // first-ever creation for a project. The old remove-then-symlink
        // sequence made the losers collide on `symlink` with EEXIST and
        // fall back to passthrough (popup shows "unavailable", launch loses
        // `--add-dir`). The barrier starts every racer from the raw,
        // unprojected state, which is exactly that window.
        let root = uze_testkit::temp::scratch("concurrent-projection");
        let project = root.join("project");
        let skills_dir = project.join(".agents").join("skills").join("demo-skill");
        let agents_dir = project.join(".agents").join("agents");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::create_dir_all(&agents_dir).unwrap();
        std::fs::write(skills_dir.join("SKILL.md"), "canary skill\n").unwrap();
        std::fs::write(agents_dir.join("reviewer.md"), "canary agent\n").unwrap();
        std::fs::write(project.join("AGENTS.md"), "canary\n").unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());

        let racers = 8;
        let barrier = std::sync::Barrier::new(racers);
        let contributions: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..racers)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        integration.runtime_contribution(&ctx)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect()
        });

        for contribution in &contributions {
            assert!(
                !contribution.is_passthrough(),
                "a racing projection must never degrade to passthrough: {contribution:?}"
            );
            assert!(
                contribution.note.is_none(),
                "a racing projection must not fail open with a note: {contribution:?}"
            );
        }

        // Every racer converged on one consistent projection: both links
        // intact and pointing at the project, no temp names left behind.
        let runtime_dir = PathBuf::from(&contributions[0].extra_args[1]);
        let projected_skills = runtime_dir.join(".claude").join("skills");
        let projected_agents = runtime_dir.join(".claude").join("agents");
        let expected_skills = project.join(".agents").join("skills").canonical().unwrap();
        let expected_agents = project.join(".agents").join("agents").canonical().unwrap();
        assert_eq!(
            std::fs::read_link(&projected_skills).unwrap(),
            expected_skills
        );
        assert_eq!(
            std::fs::read_link(&projected_agents).unwrap(),
            expected_agents
        );
        let projected_entries: Vec<_> = std::fs::read_dir(runtime_dir.join(".claude"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        let mut projected_entries = projected_entries;
        projected_entries.sort();
        assert_eq!(
            projected_entries,
            ["agents", "skills"]
                .into_iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>()
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod agent_context_tests {
    use std::ffi::OsString;

    use uze_core::home::UzeHome;
    use uze_core::integration::{AgentContext, IntegrationPort};

    use crate::claude::ClaudeIntegration;

    /// The launch's instructions reach Claude as a `CLAUDE.md` in a
    /// directory the launch adds, which Claude reads only with the
    /// variable set.
    #[test]
    fn an_agents_context_reaches_claude_as_an_added_directorys_instructions() {
        let root = uze_testkit::temp::scratch("claude-agent-context");
        let dir = root.join("agent");
        std::fs::create_dir_all(&dir).unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());

        let contribution = integration
            .deliver_context(
                &home,
                &AgentContext {
                    dir: &dir,
                    file: &dir.join("context.md"),
                    text: "hello agent",
                    instructions: "hello agent",
                    notes: None,
                    checkout: &root,
                    link: &root.join("link"),
                    launch: "launch",
                    session: None,
                    rules: None,
                },
            )
            .unwrap();

        assert_eq!(
            std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap(),
            "hello agent"
        );
        let add_dir = contribution
            .args
            .iter()
            .position(|arg| arg == "--add-dir")
            .expect("the directory is added to the launch");
        assert_eq!(contribution.args[add_dir + 1], dir.as_os_str());
        assert!(contribution.env.contains(&(
            OsString::from("CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD"),
            OsString::from("1")
        )));
        let _ = std::fs::remove_dir_all(&root);
    }
}

// Symbolic links and modes as Unix has them.
#[cfg(all(test, unix))]
mod stale_projection_tests {
    use std::path::{Path, PathBuf};
    use uze_core::path::Canonical as _;

    use uze_core::harness_runtime::RuntimeContext;
    use uze_core::home::UzeHome;
    use uze_core::integration::IntegrationPort;

    use crate::claude::ClaudeIntegration;

    fn project_with_skills(root: &Path) -> PathBuf {
        let project = root.join("project");
        std::fs::create_dir_all(project.join(".agents/skills/demo")).unwrap();
        std::fs::create_dir_all(project.join(".agents/agents")).unwrap();
        uze_testkit::git::mark_repository(&project);
        project
    }

    /// A link an earlier layout or someone else left pointing elsewhere is
    /// put back on the project's own `.agents/skills`.
    #[test]
    fn a_projected_link_pointing_elsewhere_is_pointed_back_at_the_project() {
        let root = uze_testkit::temp::scratch("claude-projection-elsewhere");
        let project = project_with_skills(&root);
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let home = UzeHome::at(root.join("uze-home"));
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let runtime_dir = PathBuf::from(&integration.runtime_contribution(&ctx).extra_args[1]);
        let projected = runtime_dir.join(".claude/skills");
        std::fs::remove_file(&projected).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &projected).unwrap();

        let contribution = integration.runtime_contribution(&ctx);

        assert!(contribution.note.is_none(), "{:?}", contribution.note);
        assert_eq!(
            std::fs::read_link(&projected).unwrap(),
            project.join(".agents/skills").canonical().unwrap()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A stale link that cannot be taken out is a reason the launch is
    /// told about, never silently left dangling.
    #[test]
    fn a_stale_link_that_cannot_be_removed_is_reported() {
        use std::os::unix::fs::PermissionsExt as _;

        let root = uze_testkit::temp::scratch("claude-projection-stale");
        let project = project_with_skills(&root);
        let home = UzeHome::at(root.join("uze-home"));
        let integration = ClaudeIntegration::new(root.join("claude-home"), home.clone());
        let ctx = RuntimeContext {
            cwd: &project,
            home: &home,
        };
        let runtime_dir = PathBuf::from(&integration.runtime_contribution(&ctx).extra_args[1]);
        let claude_dir = runtime_dir.join(".claude");
        std::fs::remove_dir_all(project.join(".agents/skills")).unwrap();
        std::fs::set_permissions(&claude_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let enforced = std::fs::write(claude_dir.join("probe"), "").is_err();

        let contribution = enforced.then(|| integration.runtime_contribution(&ctx));

        std::fs::set_permissions(&claude_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Permissions bind nothing for a privileged account, so there is
        // nothing to prove there.
        if let Some(contribution) = contribution {
            assert!(contribution.is_passthrough());
            assert!(contribution.note.is_some(), "the failure is reported");
            assert!(claude_dir.join("skills").is_symlink());
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod reporter_tests {
    use super::*;

    #[test]
    fn the_reporter_is_this_launchs_settings_file_of_hooks() {
        let dir = uze_testkit::temp::scratch("claude-reporter");
        let contribution = reporter(&uze_core::integration::ReporterContext {
            uze: std::path::Path::new("/opt/it's/uze"),
            dir: &dir,
        })
        .expect("a reporter");
        assert_eq!(contribution.args[0], "--settings");
        let settings: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&contribution.args[1]).unwrap()).unwrap();
        let command = settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(
            command,
            "'/opt/it'\\''s/uze' agent report turn.started --hook-input"
        );
        assert_eq!(settings["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(
            settings["hooks"]["Notification"][0]["matcher"], "permission_prompt",
            "only a permission prompt is an approval asked; an idle prompt is none"
        );
        assert!(settings["hooks"]["Stop"].is_array());
        let _ = std::fs::remove_dir_all(dir);
    }
}
