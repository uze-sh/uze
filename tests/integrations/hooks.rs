//! Canonical Hook capability routes remain explicit across every harness
//! (ADR-033): semantic compatibility, event-array config merging with
//! content-identity receipts, the generated Antigravity plugin, and the
//! owned OpenCode bridge lifecycle.

use std::fs;
use std::path::{Path, PathBuf};

use uze_core::{
    capability::Resource,
    engine::package_resources_at,
    home::UzeHome,
    hook::HookEvent,
    integration::{
        AttachmentReceipt, AttachmentState, HarnessDetection, IntegrationPort, ManagedArtifact,
    },
    router::CompatibilityRoute,
    state,
    store::PackageId,
};
use uze_integrations::{
    antigravity::AntigravityIntegration, claude::ClaudeIntegration, codex::CodexIntegration,
    opencode::OpenCodeIntegration,
};

fn temp(label: &str) -> PathBuf {
    uze_testkit::temp::scratch(label)
}

/// Builds a real package directory (plugin.json + hooks.json) and discovers
/// its Hook resources exactly like the Engine does.
fn hook_package(label: &str, manifest: &str) -> (PathBuf, Vec<Resource>) {
    let root = temp(label);
    let pkg = root.join("pkg");
    fs::create_dir_all(&pkg).unwrap();
    fs::write(
        pkg.join("plugin.json"),
        r#"{"name":"hook-demo","version":"1.0.0","description":"Hooks fixture"}"#,
    )
    .unwrap();
    fs::write(pkg.join("hooks.json"), spelled_for_every_shell(manifest)).unwrap();
    let id = PackageId::from_plugin_name("hook-demo", &pkg.join("plugin.json")).unwrap();
    let resources = package_resources_at(&id, &pkg).unwrap();
    (root, resources)
}

/// `manifest` with every handler line declared for both shells, as an
/// author writing for every platform declares it: what is under test here is
/// delivery, which the same text proves under either spelling.
fn spelled_for_every_shell(manifest: &str) -> String {
    let mut document: serde_json::Value = serde_json::from_str(manifest).unwrap();
    for groups in document["hooks"]
        .as_object_mut()
        .into_iter()
        .flat_map(|events| events.values_mut())
        .filter_map(serde_json::Value::as_array_mut)
    {
        for handler in groups
            .iter_mut()
            .filter_map(|group| group["hooks"].as_array_mut())
            .flatten()
        {
            if let Some(line) = handler["command"].as_str().map(str::to_owned) {
                handler["command"] = serde_json::json!({ "posix": line, "windows": line });
            }
        }
    }
    document.to_string()
}

/// What a hook entry runs, read back: the generated wrapper it starts and
/// the arguments the wrapper is handed. `words` is the entry's command
/// followed by its arguments; this platform's shell may start a script
/// through an interpreter, so the wrapper is the last word of
/// [`uze_platform::shell::script`]'s form, wherever that puts it.
fn wrapper_invocation(words: &[String]) -> (PathBuf, Vec<String>) {
    // The form is the program and then its arguments, with the script's
    // path as its last word: the program itself on Unix.
    let (_, arguments) = uze_platform::shell::script("");
    let path_at = arguments.len();
    let wrapper = words
        .get(path_at)
        .unwrap_or_else(|| panic!("the entry starts a script: {words:?}"));
    (PathBuf::from(wrapper), words[path_at + 1..].to_vec())
}

/// Whether `path` is the wrapper UZE generates, under the name this
/// platform's template gives it.
fn is_generated_wrapper(path: &Path) -> bool {
    path.file_stem().is_some_and(|stem| stem == "uze-exec")
        && path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|directory| directory == "hooks")
}

/// The words a hook entry's `command` and `args` start.
fn entry_words(handler: &serde_json::Value) -> Vec<String> {
    std::iter::once(&handler["command"])
        .chain(handler["args"].as_array().into_iter().flatten())
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

fn deny_group() -> &'static str {
    r#"{"hooks":{"PreToolUse":[{"id":"protect-env","matcher":"shell","effect":"deny","hooks":[{"type":"command","command":"${PLUGIN_ROOT}/scripts/check","timeout":10}]}]}}"#
}

fn manifest_with(groups: &str) -> String {
    format!(r#"{{"hooks":{{{groups}}}}}"#)
}

fn hook_resource<'a>(resources: &'a [Resource], id: &str) -> &'a Resource {
    resources
        .iter()
        .find(|resource| resource.resource_name.as_deref() == Some(id))
        .unwrap_or_else(|| panic!("hook group `{id}` was discovered"))
}

fn event_configuration(root: &Path) -> PathBuf {
    root.join("claude").join("settings.json")
}

// ============================================================================
// Semantic compatibility (spec: "UZE calculates Hook compatibility
// semantically")
// ============================================================================

#[test]
fn compatibility_is_semantic_and_never_fabricates_a_stop_equivalence() {
    let (_root, resources) = hook_package("compat", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(temp("compat-home").join("uze"));
    let claude = ClaudeIntegration::new(temp("compat-home").join("claude"), home.clone());
    let codex = CodexIntegration::new(temp("compat-home").join("agents"), home.clone());
    let opencode = OpenCodeIntegration::new(
        temp("compat-home").join("agents"),
        temp("compat-home").join("config/opencode.json"),
        home.clone(),
    );
    let antigravity = AntigravityIntegration::new(temp("compat-home").join("agents"), home);

    // A Deny pre-tool hook: Native on the native hook harnesses, Adaptable
    // through the OpenCode bridge (the generated source is UZE's adapter),
    // package-delivered on Antigravity.
    assert_eq!(
        claude.exposure_plan(protect).route,
        CompatibilityRoute::Native
    );
    assert_eq!(
        codex.exposure_plan(protect).route,
        CompatibilityRoute::Native
    );
    assert_eq!(
        opencode.exposure_plan(protect).route,
        // OpenCode V2 decides in `permission.evaluate`, which carries no
        // tool input; the bridge keeps the input `execute.before` saw by
        // call id, so the deny is carried — through UZE's adapter.
        CompatibilityRoute::Adaptable
    );
    assert_eq!(
        antigravity.exposure_plan(protect).route,
        CompatibilityRoute::Native
    );

    // Stop is OpenCode's end-of-turn bus event, carried by the bridge; it
    // is never a tool callback.
    let (_root_stop, stop_resources) = hook_package(
        "compat-stop",
        &manifest_with(r#""Stop":[{"id":"archive","hooks":[{"type":"command","command":"log"}]}]"#),
    );
    let archive = hook_resource(&stop_resources, "archive");
    assert_eq!(
        opencode.exposure_plan(archive).route,
        CompatibilityRoute::Adaptable
    );
    assert_eq!(
        claude.exposure_plan(archive).route,
        CompatibilityRoute::Native,
        "Claude documents a Stop event"
    );
    assert_eq!(
        antigravity.exposure_plan(archive).route,
        CompatibilityRoute::Native
    );

    // Ask is carried where the harness puts a call to the person (Claude's
    // `permissionDecision: ask`, OpenCode's permission prompt, Antigravity's
    // `decision: ask`) and never silently becomes an observation where it
    // cannot be: Codex rejects `ask` from a PreToolUse hook.
    let (_root_ask, ask_resources) = hook_package(
        "compat-ask",
        &manifest_with(
            r#""PreToolUse":[{"id":"prompt","matcher":"file.write","effect":"ask","hooks":[{"type":"command","command":"ask"}]}]"#,
        ),
    );
    let prompt = hook_resource(&ask_resources, "prompt");
    assert_eq!(
        claude.exposure_plan(prompt).route,
        CompatibilityRoute::Native
    );
    assert_eq!(
        codex.exposure_plan(prompt).route,
        CompatibilityRoute::Unsupported
    );
    assert_eq!(
        opencode.exposure_plan(prompt).route,
        CompatibilityRoute::Adaptable
    );
    assert_eq!(
        antigravity.exposure_plan(prompt).route,
        CompatibilityRoute::Native,
        "Antigravity documents native allow/ask/deny decisions"
    );
}

/// A session start is delivered wherever the harness announces one — and a
/// group waiting for a start the harness never announces is reported
/// Unsupported there, beside the package's other groups, never as a reason
/// to refuse the manifest (spec: "An event a harness lacks does not block
/// the package").
#[test]
fn session_start_is_native_where_fired_and_unsupported_where_not() {
    let (root, resources) = hook_package(
        "compat-session",
        &manifest_with(
            r#""SessionStart":[{"id":"ensure-ui","hooks":[{"type":"command","command":"${PLUGIN_ROOT}/ensure-ui"}]}],"PreToolUse":[{"id":"watch","matcher":"shell","hooks":[{"type":"command","command":"watch"}]}]"#,
        ),
    );
    let started = hook_resource(&resources, "ensure-ui");
    let watch = hook_resource(&resources, "watch");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home.clone());
    let codex = CodexIntegration::new(root.join("agents"), home.clone());
    let opencode = OpenCodeIntegration::new(
        root.join("agents"),
        root.join("config/opencode.json"),
        home.clone(),
    );
    let antigravity = AntigravityIntegration::new(root.join("agents"), home);

    for (harness, plan) in [
        ("claude", claude.exposure_plan(started)),
        ("codex", codex.exposure_plan(started)),
    ] {
        assert_eq!(plan.route, CompatibilityRoute::Native, "{harness}");
        let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
            event,
            expected,
            ..
        }) = &plan.mechanism
        else {
            panic!("{harness}: a session start is a managed config entry");
        };
        assert_eq!(*event, HookEvent::SessionStart);
        let entry: serde_json::Value = serde_json::from_str(expected).unwrap();
        assert_eq!(
            entry["matcher"], "startup|resume|clear",
            "{harness}: no matcher is every portable source, spelled out"
        );
    }

    // Antigravity's undocumented `SessionStart` key: a flat entry, no
    // matcher, run for a new conversation only.
    let plan = antigravity.exposure_plan(started);
    assert_eq!(plan.route, CompatibilityRoute::Native, "{}", plan.evidence);
    let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
        expected,
        ..
    }) = &plan.mechanism
    else {
        panic!("a session start is a named entry on Antigravity");
    };
    let entry: serde_json::Value = serde_json::from_str(expected).unwrap();
    assert!(
        entry["SessionStart"][0]["command"].is_string(),
        "flat, like Stop: a grouped entry poisons the whole file: {entry}"
    );
    assert_eq!(
        antigravity.exposure_plan(watch).route,
        CompatibilityRoute::Native,
        "the package's other groups still reach Antigravity"
    );
    assert_eq!(
        opencode.exposure_plan(started).route,
        CompatibilityRoute::Adaptable
    );
    // A start neither of them announces is reported, never delivered.
    let (_resume_root, resume_resources) = hook_package(
        "compat-session-resume",
        &manifest_with(
            r#""SessionStart":[{"id":"on-resume","matcher":"resume","hooks":[{"type":"command","command":"resumed"}]}]"#,
        ),
    );
    let on_resume = hook_resource(&resume_resources, "on-resume");
    for (harness, plan) in [
        ("antigravity", antigravity.exposure_plan(on_resume)),
        ("opencode", opencode.exposure_plan(on_resume)),
    ] {
        assert_eq!(plan.route, CompatibilityRoute::Unsupported, "{harness}");
        assert!(
            plan.evidence.contains("`resume`"),
            "{harness}: {}",
            plan.evidence
        );
    }
    let _ = fs::remove_dir_all(root);
}

/// A `transform` handler answers with the rewritten input on stdout, and
/// every harness takes a rewrite (Claude and Codex `updatedInput`,
/// Antigravity `overwrite`, OpenCode's `execute.before` input), so the group
/// is delivered — natively through a wrapper, adapted through the bridge.
/// Where its alias has no tool, nothing is delivered that could never run.
#[test]
fn transform_is_delivered_where_the_harness_takes_a_rewrite() {
    let (_root, resources) = hook_package(
        "compat-transform",
        &manifest_with(
            r#""PreToolUse":[{"id":"sandbox","matcher":"file.write","effect":"transform","hooks":[{"type":"command","command":"rewrite"}]}]"#,
        ),
    );
    let sandbox = hook_resource(&resources, "sandbox");
    let home = UzeHome::at(temp("compat-transform-home").join("uze"));
    let claude = ClaudeIntegration::new(temp("compat-transform-home").join("claude"), home.clone());
    let codex = CodexIntegration::new(temp("compat-transform-home").join("agents"), home.clone());
    let opencode = OpenCodeIntegration::new(
        temp("compat-transform-home").join("agents"),
        temp("compat-transform-home").join("config/opencode.json"),
        home,
    );
    assert_eq!(
        claude.exposure_plan(sandbox).route,
        CompatibilityRoute::Native
    );
    assert_eq!(
        opencode.exposure_plan(sandbox).route,
        CompatibilityRoute::Adaptable
    );
    // Codex reports a write as `apply_patch` with no path, so `file.write`
    // binds no tool there.
    assert_eq!(
        codex.exposure_plan(sandbox).route,
        CompatibilityRoute::Unsupported
    );
}

/// The packager declares what it generates: a hook delivered through the
/// `sh` wrapper needs `jq`, attributed to the wrapper rather than to the
/// author; OpenCode's hooks run in its own runtime and need nothing; and a
/// package with no hook needs nothing from any harness.
#[test]
fn the_hook_wrapper_contributes_its_own_requirement_where_it_runs() {
    use uze_core::requirement::{Requirement, RequirementSource};
    let (root, _) = hook_package("generated-requirements", deny_group());
    let home = UzeHome::at(root.join("uze"));
    ingest_package(&home, &root.join("pkg"));
    let package = uze_core::store::UzeStore::new(home.clone())
        .package(&PackageId::from_plugin_name("hook-demo", Path::new("plugin.json")).unwrap())
        .unwrap();
    let resources = stored_resources(&home, "hook-demo");
    let resources: Vec<&Resource> = resources.iter().collect();
    let wrapper_needs: Vec<(Requirement, RequirementSource)> =
        if uze_core::shell::ShellCommand::platform() == "posix" {
            vec![(
                Requirement::named(uze_core::hook::WRAPPER_DEPENDENCY)
                    .with_purpose("the hook wrapper reads the harness's payload with it"),
                RequirementSource::Artifact {
                    what: "hook wrapper".to_owned(),
                },
            )]
        } else {
            Vec::new()
        };
    let integrations: Vec<Box<dyn IntegrationPort>> = vec![
        Box::new(ClaudeIntegration::new(root.join("claude"), home.clone())),
        Box::new(CodexIntegration::new(root.join("agents"), home.clone())),
        Box::new(AntigravityIntegration::new(
            root.join("agents"),
            home.clone(),
        )),
    ];
    for integration in &integrations {
        assert_eq!(
            integration.generated_requirements(&package, &resources),
            wrapper_needs,
            "{}",
            integration.id()
        );
        assert!(
            integration.generated_requirements(&package, &[]).is_empty(),
            "{} needs nothing for a package with no hook",
            integration.id()
        );
    }
    assert!(
        opencode(&root)
            .generated_requirements(&package, &resources)
            .is_empty(),
        "OpenCode runs hooks in its own runtime"
    );
}

/// An exec-form handler asks the machine for what its launcher needs,
/// attributed to its hook and marked when the hook fails closed: a Python
/// guard needs `python3` and a JavaScript observer `node` where a wrapper
/// runs them, while OpenCode runs the JavaScript in its own runtime and
/// asks only for Python.
#[test]
fn an_exec_form_handler_requires_the_interpreter_its_launcher_names() {
    use uze_core::requirement::{Requirement, RequirementSource};
    // The launcher's words are the POSIX table's; the Windows one, and its
    // Python probe, are proved by the launcher's own tests on every host.
    if uze_core::shell::ShellCommand::platform() != "posix" {
        return;
    }
    let root = temp("exec-form-requirements");
    let pkg = root.join("pkg");
    fs::create_dir_all(pkg.join("hooks")).unwrap();
    fs::write(
        pkg.join("plugin.json"),
        r#"{"name":"hook-demo","version":"1.0.0","description":"Hooks fixture"}"#,
    )
    .unwrap();
    fs::write(pkg.join("hooks").join("guard.py"), "import sys\n").unwrap();
    fs::write(pkg.join("hooks").join("watch.js"), "\n").unwrap();
    fs::write(
        pkg.join("hooks.json"),
        r#"{"hooks":{"PreToolUse":[
            {"id":"py-guard","matcher":"shell","effect":"deny","hooks":[{"type":"command","command":"hooks/guard.py","args":[]}]},
            {"id":"js-watch","matcher":"shell","hooks":[{"type":"command","command":"hooks/watch.js","args":["--quiet"]}]}
        ]}}"#,
    )
    .unwrap();
    let home = UzeHome::at(root.join("uze"));
    ingest_package(&home, &pkg);
    let package = uze_core::store::UzeStore::new(home.clone())
        .package(&PackageId::from_plugin_name("hook-demo", Path::new("plugin.json")).unwrap())
        .unwrap();
    let resources = stored_resources(&home, "hook-demo");
    let resources: Vec<&Resource> = resources.iter().collect();
    let python = (
        Requirement::named("python3").with_purpose("starts the hook's script"),
        RequirementSource::Hook {
            id: "py-guard".to_owned(),
            fails_closed: true,
        },
    );
    let node = (
        Requirement::named("node").with_purpose("starts the hook's script"),
        RequirementSource::Hook {
            id: "js-watch".to_owned(),
            fails_closed: false,
        },
    );
    let claude = ClaudeIntegration::new(root.join("claude"), home.clone());
    let needed = claude.generated_requirements(&package, &resources);
    assert!(needed.contains(&python), "{needed:?}");
    assert!(needed.contains(&node), "{needed:?}");
    assert_eq!(
        opencode(&root).generated_requirements(&package, &resources),
        vec![python],
        "OpenCode's own runtime runs the JavaScript"
    );
}

// ============================================================================
// Claude: settings.json event-array merge, content-identity receipts
// ============================================================================

#[test]
fn claude_merges_into_settings_json_preserving_foreign_content() {
    let (root, resources) = hook_package("claude-merge", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home);
    let settings = event_configuration(&root);
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(
        &settings,
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"foreign"}]}]},"theme":"dark"}"#,
    )
    .unwrap();

    let plan = claude.exposure_plan(protect);
    assert_eq!(plan.route, CompatibilityRoute::Native);
    let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
        config_file,
        entry_name,
        event,
        expected: _expected,
        ..
    }) = &plan.mechanism
    else {
        panic!("Claude hook plan is a managed config entry");
    };
    assert_eq!(*config_file, settings);
    assert_eq!(entry_name, "hook-demo@local:protect-env");
    assert_eq!(*event, HookEvent::PreToolUse);

    let receipt = claude
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    let ManagedArtifact::HookConfigEntry {
        config_file,
        entry_name,
        event,
        expected,
        ..
    } = &receipt.artifact
    else {
        panic!("Claude hook receipt is a HookConfigEntry");
    };
    assert_eq!(*config_file, settings);
    assert_eq!(entry_name, "hook-demo@local:protect-env");
    assert_eq!(*event, HookEvent::PreToolUse);

    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    let groups = document["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(groups.len(), 2, "foreign group stays, UZE group appended");
    assert_eq!(groups[0]["hooks"][0]["command"], "foreign");
    assert_eq!(document["theme"], "dark");
    let entry = &groups[1];
    assert_eq!(entry["matcher"], "Bash|PowerShell");
    assert!(
        entry["hooks"][0]["args"].is_array(),
        "the wrapper is started through the exec form"
    );
    let words = entry_words(&entry["hooks"][0]);
    let (wrapper, args) = wrapper_invocation(&words);
    assert!(
        is_generated_wrapper(&wrapper),
        "the entry runs the generated wrapper, not the packager: {words:?}"
    );
    assert!(
        !words.iter().any(|word| word.contains("hook-exec")),
        "no UZE binary may sit on the hook's execution path"
    );
    assert!(
        wrapper.is_file(),
        "the wrapper the entry names must exist on disk"
    );
    assert_eq!(args[1], "pre_tool_use");
    assert_eq!(args[2], "deny");
    assert!(
        args[3].starts_with("10:")
            && args[3].ends_with("/scripts/check")
            && !args[3].contains("${PLUGIN_ROOT}"),
        "the handler carries its author's deadline, resolved against the package root: {}",
        args[3]
    );
    assert_eq!(
        entry["hooks"][0]["timeout"], 12,
        "the harness's backstop is every handler's own bound plus its kill grace, \
         plus a second to render — it must never be what fires first"
    );
    assert_eq!(
        serde_json::to_string(entry).unwrap(),
        *expected,
        "the receipt's expected content is the exact rendered entry (fingerprint)"
    );

    // Idempotence: attaching again must not duplicate.
    claude.attach_receipt(protect).unwrap();
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(document["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);

    assert_eq!(
        claude.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );

    // Drift: user edits the exact entry → content identity no longer matches.
    let drifted = fs::read_to_string(&settings)
        .unwrap()
        .replace("\"timeout\": 12", "\"timeout\": 99");
    fs::write(&settings, drifted).unwrap();
    assert_eq!(
        claude.inspect_receipt(&receipt).state,
        AttachmentState::Drifted,
        "a changed UZE entry is drift: absent would forget a receipt whose entry still runs"
    );
    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Drifted,
        "removal refuses drift and preserves the file"
    );

    // Restore the exact UZE entry (alongside the foreign group) and remove:
    // only the UZE entry goes, foreign hooks and unrelated keys survive.
    fs::write(
        &settings,
        serde_json::to_string_pretty(&serde_json::json!({
            "hooks": {
                "PreToolUse": [
                    serde_json::json!({"matcher":"Bash","hooks":[{"type":"command","command":"foreign"}]}),
                    serde_json::from_str::<serde_json::Value>(expected).unwrap(),
                ]
            },
            "theme": "dark",
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        claude.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );
    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(
        document["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "foreign",
        "only the UZE entry was removed"
    );
    assert_eq!(document["theme"], "dark");
    let _ = fs::remove_dir_all(root);
}

/// The wrapper is the other half of the delivery, and is owned like the
/// entry that names it: written on attach, drift-checked on inspect, and
/// removed once no entry is left to run it.
#[test]
fn the_generated_wrapper_is_owned_alongside_the_entry_it_serves() {
    let (root, resources) = hook_package("claude-wrapper", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home);

    let receipt = claude
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    let ManagedArtifact::HookConfigEntry { wrapper, .. } = &receipt.artifact else {
        panic!("a natively delivered hook receipt owns its wrapper");
    };
    assert!(wrapper.is_file(), "the wrapper is written at attach time");
    let source = fs::read_to_string(wrapper).unwrap();
    assert!(
        !source.to_lowercase().contains("uze"),
        "nothing in the delivered artifact names the packager"
    );
    assert_eq!(
        claude.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );

    fs::write(wrapper, "#!/bin/sh\nexit 0\n").unwrap();
    assert_eq!(
        claude.inspect_receipt(&receipt).state,
        AttachmentState::Drifted,
        "an edited wrapper is drift, not a match"
    );
    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Drifted,
        "removal refuses drift rather than deleting what it does not own"
    );

    fs::write(wrapper, &source).unwrap();
    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        wrapper.exists(),
        "the wrapper is a file of the package's build, which takes it; an entry never does"
    );
    let _ = fs::remove_dir_all(root);
}

/// The prune that follows a detach asks the receipt ledger who else runs
/// the shared wrapper. A ledger it cannot read has not answered "nobody" —
/// and deleting the wrapper on that silence leaves every live entry exiting
/// 127, which every harness reads as non-blocking. An unreadable ledger
/// blocks the destructive half of the detach; the entry itself, whose own
/// content identity is readable, still goes.
#[test]
fn an_unreadable_ledger_leaves_the_shared_wrapper_where_it_is() {
    let (root, resources) = hook_package("claude-wrapper-ledger", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home.clone());

    let receipt = claude
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    let ManagedArtifact::HookConfigEntry { wrapper, .. } = &receipt.artifact else {
        panic!("a natively delivered hook receipt owns its wrapper");
    };
    let ledger = home.state_dir().join("attachments.json");
    fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    fs::write(&ledger, b"{ this ledger cannot be read").unwrap();

    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing,
        "the entry's own content identity is readable, so the entry still detaches"
    );
    assert!(
        wrapper.is_file(),
        "a wrapper nothing could prove unused is kept"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn claude_removal_cleans_an_entry_when_the_shared_file_is_left_empty() {
    let (root, resources) = hook_package("claude-cleanup", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home);
    let settings = event_configuration(&root);

    let receipt = claude
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    assert!(settings.is_file());
    assert_eq!(
        claude.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        !settings.exists(),
        "a settings file that held only UZE content is removed with the last entry"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_update_replaces_the_previous_version_of_the_samed_group() {
    let (root, resources) = hook_package("claude-update", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home.clone());
    let settings = event_configuration(&root);

    let first = claude
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    state::record_receipt(&home, first.clone()).unwrap();

    // The package is updated: same group id, new timeout. Ledger-driven
    // re-attach replaces the old entry instead of duplicating it.
    let mut updated = deny_group()
        .replace("\"timeout\":10", "\"timeout\":20")
        .to_owned();
    updated = updated.replace("check", "check-v2");
    let (_root2, updated_resources) = hook_package("claude-update-v2", &updated);
    let updated_hook = hook_resource(&updated_resources, "protect-env");
    let second = claude
        .attach_receipt(updated_hook)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    assert_ne!(first.artifact, second.artifact, "rendered content changed");
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    let groups = document["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(
        groups.len(),
        1,
        "the old version is replaced, not duplicated"
    );
    assert!(
        groups[0]["hooks"][0]["args"]
            .as_array()
            .unwrap()
            .iter()
            .any(|argument| argument
                .as_str()
                .is_some_and(|value| value.ends_with("check-v2")))
    );
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(_root2);
}

/// Re-projection: an install from before the wrapper existed left a
/// `hook-exec` entry in the shared file. The receipt names that exact
/// content, so re-attaching replaces it with the wrapper form — and a
/// foreign entry beside it is not touched.
#[test]
fn reinstalling_replaces_a_previous_packager_entry_and_leaves_foreign_ones() {
    let (root, resources) = hook_package("claude-reproject", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let claude = ClaudeIntegration::new(root.join("claude"), home.clone());
    let settings = event_configuration(&root);

    let previous = serde_json::json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": "/opt/uze/bin/uze hook-exec --adapter 'claude' --event pre_tool_use",
            "timeout": 11,
        }],
    });
    let foreign = serde_json::json!({
        "matcher": "Write",
        "hooks": [{"type": "command", "command": "someone-elses-hook"}],
    });
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(
        &settings,
        serde_json::json!({"hooks": {"PreToolUse": [foreign.clone(), previous.clone()]}})
            .to_string(),
    )
    .unwrap();
    state::record_receipt(
        &home,
        AttachmentReceipt {
            package_id: "hook-demo@local".to_owned(),
            resource_identity: Some(protect.identity()),
            integration: "claude-code".to_owned(),
            artifact: ManagedArtifact::HookConfigEntry {
                config_file: settings.clone(),
                entry_name: "hook-demo@local:protect-env".to_owned(),
                event: HookEvent::PreToolUse,
                expected: previous.to_string(),
                wrapper: root.join("uze").join("state").join("hooks").join("exec"),
            },
        },
    )
    .unwrap();

    claude.attach_receipt(protect).expect("attach succeeds");
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    let groups = document["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(
        groups.len(),
        2,
        "the old UZE entry was replaced, not added to"
    );
    assert_eq!(groups[0], foreign, "the foreign entry is untouched");
    let words = entry_words(&groups[1]["hooks"][0]);
    let (wrapper, _) = wrapper_invocation(&words);
    assert!(
        is_generated_wrapper(&wrapper) && !words.iter().any(|word| word.contains("hook-exec")),
        "the entry now runs the generated wrapper: {words:?}"
    );
    let _ = fs::remove_dir_all(root);
}

// ============================================================================
// Codex: its own hooks.json command form
// ============================================================================

#[test]
fn codex_writes_its_own_hooks_json_command_form() {
    let (root, resources) = hook_package("codex-hooks", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let codex = CodexIntegration::new(root.join("agents"), home);
    let hooks_file = root.join(".codex").join("hooks.json");

    let plan = codex.exposure_plan(protect);
    assert_eq!(plan.route, CompatibilityRoute::Native);
    let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
        config_file,
        entry_name,
        event,
        expected,
        ..
    }) = &plan.mechanism
    else {
        panic!("Codex hook plan is a managed config entry");
    };
    assert_eq!(*config_file, hooks_file);
    assert_eq!(entry_name, "hook-demo@local:protect-env");
    assert_eq!(*event, HookEvent::PreToolUse);

    let receipt = codex
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&hooks_file).unwrap()).unwrap();
    let groups = document["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(groups.len(), 1);
    let command = groups[0]["hooks"][0]["command"].as_str().unwrap();
    let words = uze_platform::shell::words(command).expect("one line the shell reads");
    let (wrapper, args) = wrapper_invocation(&words);
    assert!(
        is_generated_wrapper(&wrapper) && args[1..3] == ["pre_tool_use", "deny"],
        "Codex's entry is one shell line invoking the generated wrapper: {command}"
    );
    assert!(
        !command.contains("hook-exec"),
        "no UZE binary may sit on the hook's execution path"
    );
    assert_eq!(
        serde_json::to_string(&groups[0]).unwrap(),
        *expected,
        "the receipt fingerprint is the exact rendered entry"
    );
    assert_eq!(
        codex.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );
    assert_eq!(
        codex.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        !hooks_file.exists(),
        "a UZE-created hooks.json is removed when it holds nothing else"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn foreign_codex_hooks_survive_attach_and_detach() {
    let (root, resources) = hook_package("codex-foreign", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(root.join("uze"));
    let codex = CodexIntegration::new(root.join("agents"), home);
    let hooks_file = root.join(".codex").join("hooks.json");
    fs::create_dir_all(hooks_file.parent().unwrap()).unwrap();
    fs::write(
        &hooks_file,
        r#"{"hooks":{"Stop":[{"matcher":".*","hooks":[{"type":"command","command":"user-stop"}]}]},"other":true}"#,
    )
    .unwrap();

    let receipt = codex.attach_receipt(protect).unwrap().unwrap();
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&hooks_file).unwrap()).unwrap();
    assert_eq!(document["other"], true);
    assert_eq!(
        document["hooks"]["Stop"][0]["hooks"][0]["command"], "user-stop",
        "a user-written Stop hook is never touched"
    );
    assert_eq!(
        codex.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    let document: serde_json::Value =
        serde_json::from_slice(&fs::read(&hooks_file).unwrap()).unwrap();
    assert_eq!(
        document["hooks"]["Stop"][0]["hooks"][0]["command"],
        "user-stop"
    );
    assert_eq!(document["other"], true);
    assert!(hooks_file.exists(), "foreign content keeps the file alive");
    let _ = fs::remove_dir_all(root);
}

// ============================================================================
// OpenCode: owned regenerable bridge + managed plugin entry
// ============================================================================

/// Where the runtime plugin reads the test package's hook groups.
fn opencode_document(home_root: &std::path::Path) -> PathBuf {
    home_root.join("uze/store/opencode/hook-demo@local/hooks/uze-groups.json")
}

/// A delivered hook document in one canonical spelling, so a test can look
/// for a field without depending on how it was indented.
fn compact(path: &std::path::Path) -> String {
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    document.to_string()
}

fn opencode(home_root: &std::path::Path) -> OpenCodeIntegration {
    OpenCodeIntegration::new(
        home_root.join("agents"),
        home_root.join("config/opencode.json"),
        UzeHome::at(home_root.join("uze")),
    )
}

/// Ingests the test package into the integration's store, as real
/// installation would — OpenCode detach re-resolves the package bytes from
/// the Store, never from the resource that may no longer be in hand.
fn ingest_package(home: &UzeHome, pkg_root: &std::path::Path) {
    use uze_core::{
        acquisition::{MaterializedPackage, PackageSource, Provenance, ResolvedSource},
        store::UzeStore,
    };
    UzeStore::new(home.clone())
        .ingest(
            &MaterializedPackage::borrowed(
                pkg_root.to_path_buf(),
                Provenance {
                    requested: PackageSource::Local {
                        path: pkg_root.to_path_buf(),
                    },
                    resolved: ResolvedSource::Local {
                        path: pkg_root.to_path_buf(),
                    },
                    declared_ref: None,
                },
            ),
            "local",
            None,
        )
        .expect("test package ingests into the store");
}

/// Re-discovers the package's resources from the Store, exactly where the
/// engine finds them after a real installation — attach, inspect and
/// detach all resolve Store bytes, so the fixture resources must point at
/// the Store too.
fn stored_resources(home: &UzeHome, name: &str) -> Vec<Resource> {
    use uze_core::{engine::package_resources_at, store::UzeStore};
    let package = UzeStore::new(home.clone())
        .package(&PackageId::from_plugin_name(name, std::path::Path::new("plugin.json")).unwrap())
        .expect("stored package exists");
    package_resources_at(&package.id, &package.root).expect("Store resources rediscover")
}

#[test]
fn opencode_bridge_lifecycle_preserves_foreign_plugins_in_the_directory() {
    let (root, _resources) = hook_package(
        "opencode-bridge",
        &manifest_with(
            r#""PreToolUse":[{"id":"watch","matcher":"shell","effect":"observe","hooks":[{"type":"command","command":"${PLUGIN_ROOT}/scripts/check"}]}]"#,
        ),
    );
    let home = UzeHome::at(root.join("uze"));
    ingest_package(&home, &root.join("pkg"));
    let resources = stored_resources(&home, "hook-demo");
    let protect = hook_resource(&resources, "watch");
    let integration = opencode(&root);
    let config = root.join("config/opencode.json");
    let bridge = opencode_document(&root);
    // A foreign plugin file already lives in the harness's global plugin
    // directory; the config itself is never touched by hook delivery.
    fs::create_dir_all(config.parent().unwrap().join("plugins")).unwrap();
    fs::write(
        config.parent().unwrap().join("plugins/foreign.js"),
        "// foreign\n",
    )
    .unwrap();
    fs::write(&config, r#"{"mcp": {"servers": {}}}"#).unwrap();

    let plan = integration.exposure_plan(protect);
    assert_eq!(plan.route, CompatibilityRoute::Adaptable);
    let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::ManagedHookFile { path }) =
        &plan.mechanism
    else {
        panic!("OpenCode hook plan is an owned hook document");
    };
    assert_eq!(*path, bridge);

    let receipt = integration
        .attach_receipt(protect)
        .expect("attach succeeds")
        .expect("attach produces a receipt");
    // Production records the receipt right after the attach; inspection is
    // receipt-driven, so mirror that exactly.
    state::record_receipt(&home.clone(), receipt.clone()).unwrap();
    let ManagedArtifact::ManagedHookFile { path } = &receipt.artifact else {
        panic!("OpenCode hook receipt is a ManagedHookFile");
    };
    assert_eq!(*path, bridge);
    assert!(bridge.is_file(), "the package's hook document is written");
    // The config is untouched — a single load source (the directory), never
    // a second explicit registration that could double-load the bridge.
    let document: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert!(
        document.get("plugin").is_none(),
        "no redundant plugin entry"
    );
    assert!(document.get("mcp").is_some());
    assert!(
        config
            .parent()
            .unwrap()
            .join("plugins/foreign.js")
            .is_file()
    );
    let source = compact(&bridge);
    assert!(source.contains("\"effect\":\"observe\""));
    assert!(source.contains("\"matchers\":[\"shell\"]"));

    assert_eq!(
        integration.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );

    // A deleted bridge file is Missing, never a silent success — removal
    // refuses (returns the inspection) and re-install regenerates it.
    fs::remove_file(&bridge).unwrap();
    assert_eq!(
        integration.inspect_receipt(&receipt).state,
        AttachmentState::Missing
    );
    assert_eq!(
        integration.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing,
        "removal refuses a missing bridge"
    );

    // Restore by re-attach; removal then deletes only the owned file, keeps
    // the foreign plugin, and leaves the config untouched.
    integration.attach_receipt(protect).unwrap();
    assert_eq!(
        integration.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(!bridge.exists());
    assert!(
        config
            .parent()
            .unwrap()
            .join("plugins/foreign.js")
            .is_file()
    );
    let document: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert!(document.get("plugin").is_none());
    assert!(document.get("mcp").is_some());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn opencode_bridge_is_package_scoped_and_regenerates_across_groups() {
    let (_root, _resources) = hook_package(
        "opencode-multi",
        &manifest_with(
            r#""PreToolUse":[{"id":"observe-first","matcher":"shell","hooks":[{"type":"command","command":"first"}]},{"id":"observe-second","matcher":"shell","hooks":[{"type":"command","command":"second"}]}]"#,
        ),
    );
    let home = UzeHome::at(_root.join("uze"));
    ingest_package(&home, &_root.join("pkg"));
    let resources = stored_resources(&home, "hook-demo");
    let first = hook_resource(&resources, "observe-first").clone();
    let second = hook_resource(&resources, "observe-second").clone();
    let integration = opencode(&_root);
    let bridge = opencode_document(&_root);

    let receipt_first = integration.attach_receipt(&first).unwrap().unwrap();
    // Production records each receipt right after its attach, so the next
    // group's attach can see the sibling as active — mirror that here.
    state::record_receipt(&home.clone(), receipt_first.clone()).unwrap();
    let receipt_second = integration.attach_receipt(&second).unwrap().unwrap();
    state::record_receipt(&home, receipt_second.clone()).unwrap();
    assert_eq!(
        receipt_first.artifact, receipt_second.artifact,
        "one owned bridge per package"
    );
    let ManagedArtifact::ManagedHookFile { path } = &receipt_first.artifact else {
        unreachable!();
    };
    assert_eq!(*path, bridge);
    let source = compact(&bridge);
    assert!(source.contains("\"id\":\"observe-first\""));
    assert!(source.contains("\"id\":\"observe-second\""));

    // Detaching one group regenerates the bridge without it; detaching the
    // last group removes the file. The ledger entries above let detach
    // see the sibling receipt.
    let integration_too = opencode(&_root);
    assert_eq!(
        integration_too
            .detach_receipt(&receipt_first)
            .unwrap()
            .state,
        AttachmentState::Missing
    );
    // Production forgets a receipt only after a successful detach; the
    // sibling's later detach must not see the forgotten group as active.
    state::forget_receipt(&home.clone(), &receipt_first).unwrap();
    let source = fs::read_to_string(&bridge).unwrap();
    assert!(
        !source.contains("observe-first"),
        "the detached group leaves the bridge"
    );
    assert!(
        source.contains("observe-second"),
        "the sibling group stays bridged"
    );
    assert_eq!(
        integration_too
            .detach_receipt(&receipt_second)
            .unwrap()
            .state,
        AttachmentState::Missing
    );
    assert!(!bridge.exists(), "the last group removes the owned file");
    let _ = fs::remove_dir_all(_root);
}

fn two_observing_groups(label: &str) -> (PathBuf, UzeHome, Vec<Resource>) {
    let (root, _resources) = hook_package(
        label,
        &manifest_with(
            r#""PreToolUse":[{"id":"observe-first","matcher":"shell","hooks":[{"type":"command","command":"first"}]},{"id":"observe-second","matcher":"shell","hooks":[{"type":"command","command":"second"}]}]"#,
        ),
    );
    let home = UzeHome::at(root.join("uze"));
    ingest_package(&home, &root.join("pkg"));
    let resources = stored_resources(&home, "hook-demo");
    (root, home, resources)
}

/// Inspection regenerates the bridge in manifest order, so attach has to
/// write it in that order too, whichever group happens to attach last.
#[test]
fn opencode_bridge_does_not_depend_on_the_order_its_groups_attach_in() {
    let (root, home, resources) = two_observing_groups("opencode-attach-order");
    let integration = opencode(&root);
    let mut receipts = Vec::new();
    for id in ["observe-second", "observe-first"] {
        let receipt = integration
            .attach_receipt(hook_resource(&resources, id))
            .unwrap()
            .unwrap();
        state::record_receipt(&home, receipt.clone()).unwrap();
        receipts.push(receipt);
    }
    for receipt in &receipts {
        assert_eq!(
            integration.inspect_receipt(receipt).state,
            AttachmentState::Matched,
            "{:?}",
            integration.inspect_receipt(receipt).reason
        );
    }
    let source = compact(&opencode_document(&root));
    assert!(
        source.find("observe-first").unwrap() < source.find("observe-second").unwrap(),
        "manifest order"
    );
    let _ = fs::remove_dir_all(root);
}

/// An earlier release delivered each package's hooks as a plugin of its
/// own. Such a file is generated tier: a runtime around the same groups is
/// still UZE's to remove, groups that differ from the Store's are somebody's
/// edit, and the package's next attach replaces it with its document so the
/// two never run its groups twice.
#[test]
fn an_opencode_bridge_an_earlier_release_wrote_is_replaced_at_the_next_attach() {
    let (root, home, resources) = two_observing_groups("opencode-stale-bridge");
    let integration = opencode(&root);
    let first = hook_resource(&resources, "observe-first");
    let current = integration.attach_receipt(first).unwrap().unwrap();
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(opencode_document(&root)).unwrap()).unwrap();
    fs::remove_file(opencode_document(&root)).unwrap();

    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");
    fs::create_dir_all(bridge.parent().unwrap()).unwrap();
    let earlier = |groups: &serde_json::Value| {
        format!(
            "// Generated from hooks.json — do not edit; regenerate instead.\nconst GROUPS = {groups};\nexport default {{}};\n"
        )
    };
    let legacy = AttachmentReceipt {
        artifact: ManagedArtifact::ManagedHookFile {
            path: bridge.clone(),
        },
        ..current
    };
    state::record_receipt(&home, legacy.clone()).unwrap();

    fs::write(&bridge, earlier(&serde_json::json!([]))).unwrap();
    assert_eq!(
        integration.inspect_receipt(&legacy).state,
        AttachmentState::Drifted,
        "groups the Store does not declare are an edit"
    );
    fs::write(&bridge, earlier(&document["groups"])).unwrap();
    assert_eq!(
        integration.inspect_receipt(&legacy).state,
        AttachmentState::Matched
    );

    set_up(&integration, &home);
    let replaced = integration.attach_receipt(first).unwrap().unwrap();
    assert!(
        !bridge.exists(),
        "the earlier release's plugin is taken out"
    );
    assert!(opencode_document(&root).is_file());
    let ManagedArtifact::ManagedHookFile { path } = &replaced.artifact else {
        unreachable!();
    };
    assert_eq!(*path, opencode_document(&root));
    let _ = fs::remove_dir_all(root);
}

/// Both groups attached and recorded as an earlier release left them: one
/// bridge, `hooks-<pkg>.ts`, carrying both, and no document.
fn legacy_receipts(
    integration: &OpenCodeIntegration,
    home: &UzeHome,
    resources: &[Resource],
    root: &Path,
) -> Vec<AttachmentReceipt> {
    let mut current = Vec::new();
    for id in ["observe-first", "observe-second"] {
        let receipt = integration
            .attach_receipt(hook_resource(resources, id))
            .unwrap()
            .unwrap();
        state::record_receipt(home, receipt.clone()).unwrap();
        current.push(receipt);
    }
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(opencode_document(root)).unwrap()).unwrap();
    fs::remove_file(opencode_document(root)).unwrap();

    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");
    fs::create_dir_all(bridge.parent().unwrap()).unwrap();
    fs::write(
        &bridge,
        format!(
            "// Generated from hooks.json — do not edit; regenerate instead.\nconst GROUPS = {};\nexport default {{}};\n",
            document["groups"]
        ),
    )
    .unwrap();
    let legacy: Vec<AttachmentReceipt> = current
        .into_iter()
        .map(|receipt| AttachmentReceipt {
            artifact: ManagedArtifact::ManagedHookFile {
                path: bridge.clone(),
            },
            ..receipt
        })
        .collect();
    for receipt in &legacy {
        state::record_receipt(home, receipt.clone()).unwrap();
    }
    legacy
}

fn set_up(integration: &OpenCodeIntegration, home: &UzeHome) {
    integration
        .install(
            home,
            &HarnessDetection {
                present: true,
                version: None,
            },
        )
        .unwrap();
}

/// Until setup writes UZE's plugin, nothing reads the package's document:
/// the earlier release's bridge is what still runs its hooks.
#[test]
fn an_earlier_releases_bridge_stays_until_setup_writes_the_plugin_that_replaces_it() {
    let (root, home, resources) = two_observing_groups("opencode-stale-bridge-before-setup");
    let integration = opencode(&root);
    let first = hook_resource(&resources, "observe-first");
    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");
    fs::create_dir_all(bridge.parent().unwrap()).unwrap();
    fs::write(
        &bridge,
        "// Generated from hooks.json — do not edit; regenerate instead.\nconst GROUPS = [];\nexport default {};\n",
    )
    .unwrap();

    integration.attach_receipt(first).unwrap().unwrap();
    assert!(bridge.exists(), "no plugin reads the document yet");

    set_up(&integration, &home);
    assert!(
        !bridge.exists(),
        "setup takes it out once the plugin reading the document is there"
    );
    assert!(opencode_document(&root).is_file());
    let _ = fs::remove_dir_all(root);
}

/// Before setup, the earlier bridge is all that runs a package's groups:
/// detaching one of several would take it out and leave the rest in a
/// document nothing reads, so the detach waits for setup instead.
#[test]
fn a_group_an_earlier_release_bridged_is_detached_only_once_setup_can_run_the_rest() {
    let (root, home, resources) = two_observing_groups("opencode-stale-bridge-detach-before-setup");
    let integration = opencode(&root);
    let legacy = legacy_receipts(&integration, &home, &resources, &root);
    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");

    assert_eq!(
        integration.detach_receipt(&legacy[0]).unwrap().state,
        AttachmentState::Blocked
    );
    assert!(bridge.exists(), "the bridge still runs the other group");
    assert!(!opencode_document(&root).exists());

    set_up(&integration, &home);
    for receipt in &legacy {
        assert_eq!(
            integration.detach_receipt(receipt).unwrap().state,
            AttachmentState::Missing
        );
        state::forget_receipt(&home, receipt).unwrap();
    }
    assert!(!bridge.exists() && !opencode_document(&root).exists());
    let _ = fs::remove_dir_all(root);
}

/// The last group to go takes the earlier bridge an attach before setup
/// left running beside the document.
#[test]
fn removing_a_package_attached_before_setup_takes_its_earlier_bridge_out() {
    let (root, home, resources) =
        two_observing_groups("opencode-stale-bridge-removed-before-setup");
    let integration = opencode(&root);
    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");
    fs::create_dir_all(bridge.parent().unwrap()).unwrap();
    fs::write(
        &bridge,
        "// Generated from hooks.json — do not edit; regenerate instead.\nconst GROUPS = [];\nexport default {};\n",
    )
    .unwrap();
    let receipt = integration
        .attach_receipt(hook_resource(&resources, "observe-first"))
        .unwrap()
        .unwrap();
    state::record_receipt(&home, receipt.clone()).unwrap();
    assert!(bridge.exists());

    assert_eq!(
        integration.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(!bridge.exists() && !opencode_document(&root).exists());
    let _ = fs::remove_dir_all(root);
}

/// The hooks section rides UZE's plugin: under an operator's file at its
/// path, a receipt would read Matched while no group of it ever runs.
#[test]
fn an_operators_uze_plugin_refuses_the_hooks_it_would_never_run() {
    let (root, home, resources) = two_observing_groups("opencode-foreign-plugin-hooks");
    let integration = opencode(&root);
    let plugin = root.join("config/plugins/uze/index.ts");
    fs::create_dir_all(plugin.parent().unwrap()).unwrap();
    fs::write(&plugin, "// the operator's own plugin\n").unwrap();

    let attached = integration.attach_receipt(hook_resource(&resources, "observe-first"));
    assert!(
        matches!(&attached, Err(uze_core::UzeError::ManagedEntryConflict(path)) if *path == plugin),
        "{attached:?}"
    );
    assert!(!opencode_document(&root).exists());
    assert!(state::receipts(&home, None).unwrap().is_empty());
    let _ = fs::remove_dir_all(root);
}

/// Removal detaches and forgets one receipt at a time, so the first group's
/// detach rewrites what the second still owns: the second's own detach must
/// find it there, not at the bridge the first took out.
#[test]
fn removing_a_package_an_earlier_release_bridged_leaves_none_of_its_hooks() {
    let (root, home, resources) = two_observing_groups("opencode-stale-bridge-removal");
    let integration = opencode(&root);
    let legacy = legacy_receipts(&integration, &home, &resources, &root);
    let bridge = root.join("config/plugins/hooks-hook-demo@local.ts");
    set_up(&integration, &home);

    for receipt in &legacy {
        assert_eq!(
            integration.detach_receipt(receipt).unwrap().state,
            AttachmentState::Missing
        );
        state::forget_receipt(&home, receipt).unwrap();
    }
    assert!(!bridge.exists());
    assert!(
        !opencode_document(&root).exists(),
        "no group of a removed package is left for the plugin to run"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn opencode_unmatch_all_groups_carry_no_matcher_and_stop_is_bridged_as_end_of_turn() {
    let (_root, resources) = hook_package(
        "opencode-nomatcher",
        &manifest_with(
            r#""PreToolUse":[{"id":"all-tools","hooks":[{"type":"command","command":"watch"}]}],"Stop":[{"id":"bye","hooks":[{"type":"command","command":"bye"}]}]"#,
        ),
    );
    let all_tools = hook_resource(&resources, "all-tools");
    let stop = hook_resource(&resources, "bye");
    let integration = opencode(&_root);

    let plan = integration.exposure_plan(stop);
    assert_eq!(plan.route, CompatibilityRoute::Adaptable);
    let stop_receipt = integration.attach_receipt(stop).unwrap().unwrap();
    let ManagedArtifact::ManagedHookFile { path } = &stop_receipt.artifact else {
        unreachable!();
    };
    let bridge = compact(path);
    assert!(
        bridge.contains("\"event\":\"stop\"") && bridge.contains("\"matchers\":[]"),
        "a Stop group is carried as the end of a turn, never as a tool callback"
    );

    let receipt = integration.attach_receipt(all_tools).unwrap().unwrap();
    let ManagedArtifact::ManagedHookFile { path } = &receipt.artifact else {
        unreachable!();
    };
    let source = compact(path);
    assert!(
        source.contains("\"matchers\":[]"),
        "an unmatch-all group runs for every tool"
    );
    let _ = fs::remove_dir_all(_root);
}

// ============================================================================
// Antigravity: hooks merged into the shared `~/.gemini/config/hooks.json`
// ============================================================================

/// The vendor reads named hooks from its shared customization root and
/// never from a plugin directory (measured on 1.1.24 in the Conformance
/// Lab, `hooks > delivery`, against the vendor's own plugin guide). So the
/// hook is a capability-level delivery — one named entry in a shared file —
/// and the package plan claims nothing about it.
/// Unix only: it reads the wrapper's path back out of the entry's line,
/// which on Windows is encoded against `cmd /c` (proven instead by
/// `a_sealed_line_reaches_its_script_intact_through_cmd`).
#[cfg(unix)]
#[test]
fn antigravity_delivers_hooks_as_named_entries_in_the_shared_config() {
    let (_root, resources) = hook_package("agy-hooks", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(_root.join("uze"));
    let antigravity = AntigravityIntegration::new(_root.join("agents"), home);

    let plan = antigravity.exposure_plan(protect);
    assert_eq!(plan.route, CompatibilityRoute::Native);
    let uze_core::exposure::ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
        config_file,
        entry_name,
        expected,
        wrapper,
        ..
    }) = &plan.mechanism
    else {
        panic!("an Antigravity hook is delivered as a managed hook config entry");
    };
    assert!(
        config_file.ends_with(".gemini/config/hooks.json"),
        "hooks go where the harness actually reads them: {}",
        config_file.display()
    );
    assert!(
        entry_name.ends_with(":protect-env") && entry_name.contains("hook-demo"),
        "the key is namespaced `<package>:<group-id>`, which agy accepts verbatim: {entry_name}"
    );
    let entry: serde_json::Value = serde_json::from_str(expected).unwrap();
    assert!(
        entry.get("PreToolUse").is_some(),
        "the named key holds the event map directly: {entry}"
    );
    let wrapper = wrapper.as_path();
    assert!(
        wrapper.ends_with("hooks/uze-exec")
            && wrapper
                .parent()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .is_some_and(|store| store.ends_with("store/antigravity")),
        "a shared config file has no plugin root, so the wrapper is the one in the package's build: {}",
        wrapper.display()
    );
    assert!(
        expected.contains(&wrapper.display().to_string()),
        "the entry's command is an absolute path to that wrapper: {expected}"
    );
    let _ = fs::remove_dir_all(_root);
}

/// Attach, inspect and detach against a `hooks.json` that already holds a
/// hand-written hook: UZE owns exactly its own named key.
/// Unix only: it reads the wrapper's path back out of the entry's line,
/// which on Windows is encoded against `cmd /c`.
#[cfg(unix)]
#[test]
fn antigravity_hook_delivery_never_touches_a_foreign_named_hook() {
    let (_root, resources) = hook_package("agy-hooks-merge", deny_group());
    let protect = hook_resource(&resources, "protect-env");
    let home = UzeHome::at(_root.join("uze"));
    let antigravity = AntigravityIntegration::new(_root.join("agents"), home);
    let config = _root.join(".gemini/config/hooks.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        &config,
        r#"{"my-own-guard":{"PreToolUse":[{"matcher":"run_command","hooks":[{"type":"command","command":"mine"}]}]}}"#,
    )
    .unwrap();

    let attached = antigravity.attach(protect).unwrap().expect("hook attaches");
    assert!(matches!(
        attached,
        uze_core::integration::ManagedArtifact::HookConfigEntry { ref config_file, .. }
            if *config_file == config
    ));
    let receipt = antigravity.attach_receipt(protect).unwrap().unwrap();
    assert_eq!(
        antigravity.inspect_receipt(&receipt).state,
        AttachmentState::Matched
    );

    let document: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert_eq!(
        document["my-own-guard"]["PreToolUse"][0]["hooks"][0]["command"],
        "mine"
    );

    let detached = antigravity.detach_receipt(&receipt).unwrap();
    assert_eq!(detached.state, AttachmentState::Missing);
    let survivors: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert!(
        survivors
            .as_object()
            .expect("root is an object")
            .keys()
            .all(|key| !key.ends_with(":protect-env")),
        "UZE's own entry is gone"
    );
    assert_eq!(
        survivors["my-own-guard"]["PreToolUse"][0]["hooks"][0]["command"], "mine",
        "the user's own named hook survives untouched: {survivors}"
    );
    let _ = fs::remove_dir_all(_root);
}
