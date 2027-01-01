use super::*;
use uze_core::integration::{AttachmentReceipt, IntegrationPort};
use uze_core::router::CompatibilityRoute;

fn goldens_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/goldens")
}

/// The machine every golden is rendered for.
fn golden_home() -> UzeHome {
    UzeHome::at("/machine/state")
}

fn golden_plugin() -> String {
    let home = golden_home();
    plugin::source(
        &crate::opencode::RULES.engine_path(&home),
        &engine::arguments(&home.rules_sessions_dir(), None, &home.clones_path()),
    )
}

#[test]
#[ignore = "regenerates the goldens; run with --ignored after changing a template"]
fn regenerate_goldens() {
    fs::write(goldens_dir().join("rules-engine.sh"), engine::SOURCE).unwrap();
    fs::write(goldens_dir().join("rules-opencode.ts"), golden_plugin()).unwrap();
}

// The rendered templates name the engine's path with `/`, and they ship
// only on Unix, where the engine runs; Windows renders none.
#[cfg(unix)]
#[test]
fn each_template_is_its_golden_byte_for_byte_and_stable_across_renders() {
    assert_eq!(
        fs::read_to_string(goldens_dir().join("rules-engine.sh")).unwrap(),
        engine::SOURCE,
        "the engine drifted from its golden; rerun `regenerate_goldens` if that is intended"
    );
    assert_eq!(
        fs::read_to_string(goldens_dir().join("rules-opencode.ts")).unwrap(),
        golden_plugin(),
        "the OpenCode plugin drifted from its golden"
    );
    assert_eq!(golden_plugin(), golden_plugin());
    assert!(engine::SOURCE.starts_with(engine::HEADER));
    assert!(golden_plugin().contains("\nasync function rules(ctx) {\n"));
}

/// The template, not the machine's paths: the engine is a file of the
/// bundled package, so its path names that package's build (`uze@uze`),
/// which says where the file is and nothing about what runs it.
#[test]
fn nothing_in_a_delivered_template_names_the_packager() {
    // The plugin names the engine as a string literal, escaped as one: a
    // Windows path's every `\` is doubled there.
    let engine_path = serde_json::Value::String(
        crate::opencode::RULES
            .engine_path(&golden_home())
            .display()
            .to_string(),
    )
    .to_string();
    for (what, source) in [
        ("engine", engine::SOURCE.to_owned()),
        (
            "plugin",
            golden_plugin().replace(&engine_path, "\"<engine>\""),
        ),
    ] {
        assert!(
            !source.to_lowercase().contains("uze"),
            "nothing in the delivered {what} may name the packager"
        );
    }
}

// The rendered templates name the engine's path with `/`, and they ship
// only on Unix, where the engine runs; Windows renders none.
#[cfg(unix)]
#[test]
fn the_opencode_section_imports_nothing_and_rides_the_two_v2_hooks() {
    let plugin = golden_plugin();
    assert!(
        !plugin.contains("import "),
        "the section brings no import of its own into the runtime plugin"
    );
    assert!(plugin.contains("ctx.session.hook(\"context\""));
    assert!(plugin.contains("ctx.tool.hook(\"execute.after\""));
    assert!(plugin.contains("Bun.spawn(ENGINE,"));
    let engine = plugin
        .split("const ENGINE = ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&engine.replace(",\n  ]", "\n  ]")).unwrap(),
        serde_json::json!([
            "/machine/state/store/opencode/uze@uze/engine/rules",
            "/machine/state/runtime/rules/sessions",
            "",
            "/machine/state/state/clones.json"
        ]),
        "the engine is started the way this platform runs a script, with an empty word for the workspace variable"
    );
}

/// Every harness's integration, over one isolated machine.
struct Machine {
    root: PathBuf,
    home: UzeHome,
    claude: crate::claude::ClaudeIntegration,
    codex: crate::codex::CodexIntegration,
    opencode: crate::opencode::OpenCodeIntegration,
    antigravity: crate::antigravity::AntigravityIntegration,
}

impl Machine {
    fn new(label: &str) -> Self {
        let root = uze_testkit::temp::scratch(label);
        let home = UzeHome::at(root.join("state"));
        Self {
            claude: crate::claude::ClaudeIntegration::new(root.join("claude"), home.clone()),
            codex: crate::codex::CodexIntegration::new(root.join("agents"), home.clone()),
            opencode: crate::opencode::OpenCodeIntegration::new(
                root.join("agents"),
                root.join("opencode/opencode.json"),
                home.clone(),
            ),
            antigravity: crate::antigravity::AntigravityIntegration::new(
                root.join("agents"),
                home.clone(),
            ),
            root,
            home,
        }
    }

    fn claude_settings(&self) -> PathBuf {
        self.root.join("claude/settings.json")
    }

    // Read only by the attach tests, which run on Unix, where the engine does.
    #[cfg(unix)]
    fn codex_hooks(&self) -> PathBuf {
        self.root.join(".codex/hooks.json")
    }

    // Read only by the attach tests, which run on Unix, where the engine does.
    #[cfg(unix)]
    fn opencode_plugin(&self) -> PathBuf {
        crate::opencode::runtime_plugin::path(&self.root.join("opencode"))
    }

    // Read only by the attach tests, which run on Unix, where the engine does.
    #[cfg(unix)]
    fn json(path: &Path) -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Attaches the engine through `integration` and records each artifact
    /// the way setup does.
    fn attach(&self, integration: &dyn IntegrationPort) -> Vec<AttachmentReceipt> {
        integration
            .attach_rules_engine()
            .unwrap()
            .into_iter()
            .map(|artifact| {
                let ManagedArtifact::IntegrationOwned { selector, .. } = &artifact else {
                    unreachable!("the engine's artifacts are integration-owned");
                };
                let receipt = AttachmentReceipt {
                    package_id: uze_core::state::SETUP_OWNER.to_owned(),
                    resource_identity: Some(format!("rules:{selector}")),
                    integration: integration.id().to_owned(),
                    artifact,
                };
                uze_core::state::record_receipt(&self.home, receipt.clone()).unwrap();
                receipt
            })
            .collect()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

// Read only by the attach tests, which run on Unix, where the engine does.
#[cfg(unix)]
fn foreign_claude_settings() -> serde_json::Value {
    serde_json::json!({
        "model": "opus",
        "hooks": {
            "PostToolUse": [
                {"matcher": "Write", "hooks": [{"type": "command", "command": "my-formatter"}]}
            ]
        }
    })
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn claude_receives_exec_form_entries_beside_its_foreign_hooks() {
    let machine = Machine::new("rules-claude-attach");
    fs::create_dir_all(machine.claude_settings().parent().unwrap()).unwrap();
    fs::write(
        machine.claude_settings(),
        serde_json::to_string_pretty(&foreign_claude_settings()).unwrap(),
    )
    .unwrap();

    let receipts = machine.attach(&machine.claude);
    assert_eq!(receipts.len(), 2);
    let engine = crate::claude::RULES.engine_path(&machine.home);
    let sessions = machine.home.rules_sessions_dir();
    let settings = Machine::json(&machine.claude_settings());
    assert_eq!(settings["model"], "opus", "foreign keys are kept");
    assert_eq!(
        settings["hooks"]["SessionStart"],
        serde_json::json!([{
            "hooks": [{
                "type": "command",
                "command": engine.display().to_string(),
                "args": [
                    sessions.display().to_string(),
                    "CLAUDE_PROJECT_DIR",
                    machine.home.clones_path().display().to_string(),
                ],
                "timeout": 10,
            }]
        }]),
        "no matcher: every start, a compaction and a clear included"
    );
    let post = settings["hooks"]["PostToolUse"].as_array().unwrap();
    assert_eq!(post.len(), 2);
    assert_eq!(
        post[0],
        foreign_claude_settings()["hooks"]["PostToolUse"][0]
    );
    assert_eq!(post[1]["matcher"], "Read|Edit|MultiEdit|Write|Bash");
    assert_eq!(post[1]["hooks"][0]["command"], engine.display().to_string());
    assert!(engine.is_absolute() && sessions.is_absolute());

    assert_eq!(fs::read_to_string(&engine).unwrap(), engine::SOURCE);
    assert!(uze_platform::executable::is_marked_runnable(&engine));
    for receipt in &receipts {
        assert_eq!(
            machine.claude.inspect_receipt(receipt).state,
            AttachmentState::Matched
        );
    }

    machine.attach(&machine.claude);
    let again = Machine::json(&machine.claude_settings());
    assert_eq!(again, settings, "attaching twice changes nothing");
    assert_eq!(
        uze_core::state::receipts(&machine.home, Some(uze_core::state::SETUP_OWNER))
            .unwrap()
            .len(),
        2,
        "one receipt per entry, however often setup runs"
    );
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn codex_receives_shell_line_entries_in_its_user_hooks_file() {
    let machine = Machine::new("rules-codex-attach");
    let receipts = machine.attach(&machine.codex);
    let engine = crate::codex::RULES.engine_path(&machine.home);
    let hooks = Machine::json(&machine.codex_hooks());
    let line = uze_platform::shell::command_line(
        &engine.display().to_string(),
        &[
            machine.home.rules_sessions_dir().display().to_string(),
            String::new(),
            machine.home.clones_path().display().to_string(),
        ],
    );
    assert_eq!(
        hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        line
    );
    assert!(hooks["hooks"]["SessionStart"][0].get("matcher").is_none());
    assert_eq!(
        hooks["hooks"]["PostToolUse"][0]["matcher"],
        "Bash|exec_command|shell|apply_patch"
    );
    assert!(
        hooks["hooks"]["PostToolUse"][0]["hooks"][0]
            .get("args")
            .is_none()
    );
    for receipt in &receipts {
        assert_eq!(
            machine.codex.inspect_receipt(receipt).state,
            AttachmentState::Matched
        );
    }
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn opencode_receives_a_section_of_the_runtime_plugin_and_no_config_entry() {
    use uze_core::integration::HarnessDetection;
    let machine = Machine::new("rules-opencode-attach");
    let plugins = machine.opencode_plugin().parent().unwrap().to_path_buf();
    fs::create_dir_all(&plugins).unwrap();
    fs::write(plugins.join("mine.ts"), "export default {};\n").unwrap();

    let receipts = machine.attach(&machine.opencode);
    assert_eq!(receipts.len(), 1);
    let engine = crate::opencode::RULES.engine_path(&machine.home);
    assert!(engine.is_file(), "attaching writes the engine");
    assert_eq!(
        machine.opencode.inspect_receipt(&receipts[0]).state,
        AttachmentState::Missing,
        "until setup writes the runtime plugin, nothing starts the engine"
    );

    machine
        .opencode
        .install(&machine.home, &HarnessDetection::default())
        .unwrap();
    assert!(
        fs::read_to_string(machine.opencode_plugin())
            .unwrap()
            .contains(&plugin::source(
                &engine,
                &engine::arguments(
                    &machine.home.rules_sessions_dir(),
                    None,
                    &machine.home.clones_path()
                )
            )),
        "the runtime plugin carries the rules section"
    );
    assert!(
        !machine.root.join("opencode/opencode.json").exists(),
        "the plugin directory is auto-discovered: no `plugin` entry in opencode.json"
    );
    assert_eq!(
        machine.opencode.inspect_receipt(&receipts[0]).state,
        AttachmentState::Matched
    );

    let detached = machine.opencode.detach_receipt(&receipts[0]).unwrap();
    assert_eq!(detached.state, AttachmentState::Missing);
    assert!(
        engine.exists(),
        "the engine is a file of the bundled package's build, which takes it, never its delivery"
    );
    assert_eq!(
        fs::read_to_string(plugins.join("mine.ts")).unwrap(),
        "export default {};\n",
        "the operator's own plugin is untouched"
    );

    // A runtime plugin without the section starts nothing; one that cannot
    // be read proves nothing either way.
    fs::write(
        machine.opencode_plugin(),
        "// a plugin without the rules section\n",
    )
    .unwrap();
    assert_eq!(
        machine.opencode.inspect_receipt(&receipts[0]).state,
        AttachmentState::Missing
    );
    fs::remove_file(machine.opencode_plugin()).unwrap();
    fs::create_dir_all(machine.opencode_plugin()).unwrap();
    assert_eq!(
        machine.opencode.inspect_receipt(&receipts[0]).state,
        AttachmentState::Blocked
    );
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn an_operators_plugin_of_the_same_name_is_never_written_over() {
    use uze_core::integration::HarnessDetection;
    let machine = Machine::new("rules-opencode-foreign");
    let plugins = machine.opencode_plugin().parent().unwrap().to_path_buf();
    fs::create_dir_all(&plugins).unwrap();
    fs::write(machine.opencode_plugin(), "// mine\n").unwrap();
    fs::write(
        plugins.join(crate::opencode::earlier::RETIRED_RULES_FILE),
        "// also mine\n",
    )
    .unwrap();
    assert!(
        matches!(
            machine.opencode.attach_rules_engine(),
            Err(uze_core::UzeError::ManagedEntryConflict(path)) if path == machine.opencode_plugin()
        ),
        "the rules do not reach OpenCode while the operator's file holds the path, \
         so setup records no delivery that would report them delivered"
    );
    machine
        .opencode
        .install(&machine.home, &HarnessDetection::default())
        .unwrap();
    assert_eq!(
        fs::read_to_string(machine.opencode_plugin()).unwrap(),
        "// mine\n"
    );
    assert_eq!(
        fs::read_to_string(plugins.join(crate::opencode::earlier::RETIRED_RULES_FILE)).unwrap(),
        "// also mine\n",
        "a file of the earlier name that UZE did not write stays"
    );
}

/// A receipt an earlier release recorded names its own plugin file, which
/// starts the engine on every request: removal takes it out with the engine.
// The engine is POSIX `sh`, delivered only where it runs.
#[cfg(unix)]
#[test]
fn removing_the_rules_an_earlier_release_delivered_takes_its_plugin_out() {
    let machine = Machine::new("rules-opencode-earlier-plugin");
    let receipts = machine.attach(&machine.opencode);
    let earlier = machine
        .opencode_plugin()
        .with_file_name(crate::opencode::earlier::RETIRED_RULES_FILE);
    let content = format!(
        "{}\nexport default {{}};\n",
        crate::opencode::earlier::RETIRED_PLUGIN_FILES[1].1
    );
    fs::create_dir_all(earlier.parent().unwrap()).unwrap();
    fs::write(&earlier, &content).unwrap();
    let ManagedArtifact::IntegrationOwned {
        kind,
        selector,
        detail,
    } = &receipts[0].artifact
    else {
        unreachable!("the engine's artifacts are integration-owned");
    };
    let mut detail = detail.clone();
    detail.insert("place".to_owned(), serde_json::json!(earlier));
    detail.insert("expected".to_owned(), serde_json::json!(content));
    let receipt = AttachmentReceipt {
        artifact: ManagedArtifact::IntegrationOwned {
            kind: kind.clone(),
            selector: selector.clone(),
            detail,
        },
        ..receipts[0].clone()
    };

    assert_eq!(
        machine.opencode.detach_receipt(&receipt).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        !earlier.exists(),
        "nothing is left to start an engine that is gone"
    );
}

#[test]
fn antigravity_is_left_to_its_own_rules() {
    let machine = Machine::new("rules-antigravity");
    let route = machine.antigravity.rules_route();
    assert_eq!(route.route, CompatibilityRoute::Native);
    assert_eq!(
        route.reason.contains("no glob rule reaches one"),
        !deliverable_here(),
        "{}",
        route.reason
    );
    assert!(
        route.reason.contains(
            "come only with an agent the workspace launches while Antigravity is signed in"
        ),
        "signed out, a launch carries nothing from outside the checkout: {}",
        route.reason
    );
    assert!(machine.attach(&machine.antigravity).is_empty());
    assert!(
        !machine.home.runtime_dir().exists() && !machine.root.join("agents").exists(),
        "nothing is written for Antigravity"
    );
}

#[test]
fn every_harness_reports_its_route_and_why() {
    let machine = Machine::new("rules-routes");
    let claude = machine.claude.rules_route();
    let codex = machine.codex.rules_route();
    let opencode = machine.opencode.rules_route();
    if deliverable_here() {
        for route in [&claude, &codex, &opencode] {
            assert_eq!(
                route.route,
                CompatibilityRoute::Adaptable,
                "{}",
                route.reason
            );
            assert!(route.needs_engine());
        }
        assert!(
            claude.reason.contains("`.claude/rules/`"),
            "{}",
            claude.reason
        );
        assert!(
            claude.reason.contains("declines to create"),
            "{}",
            claude.reason
        );
        assert!(codex.reason.contains("best effort"), "{}", codex.reason);
    } else {
        for route in [&claude, &codex, &opencode] {
            assert_eq!(route.route, CompatibilityRoute::Unsupported);
            assert_eq!(route.reason, NO_ENGINE_TEMPLATE);
        }
    }
    assert!(!machine.antigravity.rules_route().needs_engine());
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn removal_takes_only_the_engines_entries_and_refuses_an_edited_one() {
    let machine = Machine::new("rules-claude-detach");
    fs::create_dir_all(machine.claude_settings().parent().unwrap()).unwrap();
    fs::write(
        machine.claude_settings(),
        serde_json::to_string(&foreign_claude_settings()).unwrap(),
    )
    .unwrap();
    let receipts = machine.attach(&machine.claude);
    let engine = crate::claude::RULES.engine_path(&machine.home);
    let (start, post) = (&receipts[0], &receipts[1]);

    // The operator edits the engine's tool entry.
    let mut settings = Machine::json(&machine.claude_settings());
    settings["hooks"]["PostToolUse"][1]["matcher"] = serde_json::json!("Read");
    fs::write(machine.claude_settings(), settings.to_string()).unwrap();
    let refused = machine.claude.detach_receipt(post).unwrap();
    assert_eq!(
        refused.state,
        AttachmentState::Drifted,
        "{}",
        refused.reason
    );
    assert_eq!(
        Machine::json(&machine.claude_settings()),
        settings,
        "drift blocks removal: nothing is touched"
    );

    let detached = machine.claude.detach_receipt(start).unwrap();
    assert_eq!(detached.state, AttachmentState::Missing);
    assert!(
        engine.exists(),
        "the engine stays while an entry still starts it"
    );

    // Back as UZE wrote it, the entry goes; the engine is the bundled
    // package's build's, and stays for it.
    let mut settings = Machine::json(&machine.claude_settings());
    settings["hooks"]["PostToolUse"][1]["matcher"] =
        serde_json::json!("Read|Edit|MultiEdit|Write|Bash");
    fs::write(machine.claude_settings(), settings.to_string()).unwrap();
    assert_eq!(
        machine.claude.detach_receipt(post).unwrap().state,
        AttachmentState::Missing
    );
    assert!(engine.exists());
    assert_eq!(
        Machine::json(&machine.claude_settings()),
        foreign_claude_settings(),
        "only the engine's entries were ever removed"
    );
}

/// An engine an earlier release kept on its own, outside every build,
/// stays while an entry still starts it and goes with the last one. Its
/// path here holds a character JSON escapes, as an entry spells it.
// The engine is a POSIX `sh` script, run with Unix file modes.
#[cfg(unix)]
#[test]
fn an_engine_an_earlier_release_kept_goes_with_the_last_entry_starting_it() {
    let machine = Machine::new("rules-retired-engine");
    let receipts = machine.attach(&machine.claude);
    let engine = crate::claude::RULES.engine_path(&machine.home);
    let retired = machine
        .root
        .join("earlier \"runtime\"")
        .join(crate::shared::earlier::RETIRED_ENGINE_PATH);
    fs::create_dir_all(retired.parent().unwrap()).unwrap();
    fs::copy(&engine, &retired).unwrap();
    let spelled = |path: &Path| path_value(path).to_string().trim_matches('"').to_owned();
    let (current, earlier) = (spelled(&engine), spelled(&retired));
    let settings = fs::read_to_string(machine.claude_settings()).unwrap();
    assert!(settings.contains(&current), "{settings}");
    fs::write(
        machine.claude_settings(),
        settings.replace(&current, &earlier),
    )
    .unwrap();
    let delivered_earlier: Vec<AttachmentReceipt> = receipts
        .iter()
        .map(|receipt| {
            let mut receipt = receipt.clone();
            if let ManagedArtifact::IntegrationOwned { detail, .. } = &mut receipt.artifact {
                let expected = detail["expected"]
                    .as_str()
                    .unwrap()
                    .replace(&current, &earlier);
                detail.insert("expected".to_owned(), serde_json::json!(expected));
                detail.insert("engine".to_owned(), path_value(&retired));
            }
            receipt
        })
        .collect();
    let (start, post) = (&delivered_earlier[0], &delivered_earlier[1]);
    assert_eq!(
        machine.claude.inspect_receipt(start).state,
        AttachmentState::Matched
    );

    assert_eq!(
        machine.claude.detach_receipt(start).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        retired.is_file(),
        "the engine went while an entry still starts it"
    );
    assert_eq!(
        machine.claude.detach_receipt(post).unwrap().state,
        AttachmentState::Missing
    );
    assert!(
        !retired.exists(),
        "nothing starts the earlier engine any more"
    );
    assert!(!retired.parent().unwrap().exists(), "its directory stayed");
    assert!(engine.is_file(), "the build's engine is the build's");
}

// The executable bit an unrunnable engine loses is a Unix file mode.
#[cfg(unix)]
#[test]
fn a_foreign_or_unrunnable_engine_is_drift() {
    use std::os::unix::fs::PermissionsExt;
    let machine = Machine::new("rules-engine-drift");
    let receipts = machine.attach(&machine.codex);
    let engine = crate::codex::RULES.engine_path(&machine.home);

    fs::set_permissions(&engine, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        machine.codex.inspect_receipt(&receipts[0]).state,
        AttachmentState::Drifted
    );

    fs::write(&engine, "#!/bin/sh\necho mine\n").unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        machine.codex.inspect_receipt(&receipts[0]).state,
        AttachmentState::Drifted
    );
    assert_eq!(
        machine.codex.detach_receipt(&receipts[0]).unwrap().state,
        AttachmentState::Drifted
    );
    assert_eq!(
        fs::read_to_string(&engine).unwrap(),
        "#!/bin/sh\necho mine\n"
    );

    // One an earlier build wrote is still UZE's own, and setup rewrites it.
    fs::write(&engine, format!("{}; an older build\n", engine::HEADER)).unwrap();
    assert_eq!(
        machine.codex.inspect_receipt(&receipts[0]).state,
        AttachmentState::Matched
    );
    machine.attach(&machine.codex);
    assert_eq!(fs::read_to_string(&engine).unwrap(), engine::SOURCE);
}

// The engine is a POSIX `sh` script: a PowerShell platform is delivered
// nothing, which `a_powershell_platform_is_delivered_no_engine` holds.
#[cfg(unix)]
#[test]
fn an_entry_an_earlier_build_wrote_is_replaced_not_doubled() {
    let machine = Machine::new("rules-codex-upgrade");
    let receipts = machine.attach(&machine.codex);
    // An earlier build wrote a shorter timeout, and its receipt says so.
    let mut hooks = Machine::json(&machine.codex_hooks());
    hooks["hooks"]["SessionStart"][0]["hooks"][0]["timeout"] = serde_json::json!(5);
    fs::write(machine.codex_hooks(), hooks.to_string()).unwrap();
    let mut older = receipts[0].clone();
    if let ManagedArtifact::IntegrationOwned { detail, .. } = &mut older.artifact {
        detail.insert(
            "expected".to_owned(),
            serde_json::Value::String(hooks["hooks"]["SessionStart"][0].to_string()),
        );
    }
    uze_core::state::record_receipt(&machine.home, older).unwrap();

    machine.attach(&machine.codex);
    let start = Machine::json(&machine.codex_hooks())["hooks"]["SessionStart"].clone();
    assert_eq!(start.as_array().unwrap().len(), 1, "{start}");
    assert_eq!(start[0]["hooks"][0]["timeout"], 10);
}

// The Windows half of the gate above: where the engine cannot run, attaching
// writes nothing and reports nothing delivered.
#[cfg(windows)]
#[test]
fn a_powershell_platform_is_delivered_no_engine() {
    let machine = Machine::new("rules-windows-nothing");
    let integrations: [&dyn IntegrationPort; 3] =
        [&machine.claude, &machine.codex, &machine.opencode];
    for integration in integrations {
        assert!(machine.attach(integration).is_empty());
    }
    assert!(!machine.claude_settings().exists());
}
