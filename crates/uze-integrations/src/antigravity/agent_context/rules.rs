//! The rules a launch hands Antigravity, which asks no engine for them
//! (ADR-063).
//!
//! It reads the checkout's `.agents/rules/` itself, but applies no glob rule
//! since 1.4.7 (google-antigravity/antigravity-cli#1349). So the launch's own
//! directory carries the always-on and on-demand rules from outside the
//! checkout as files, which land in `systemInstruction` beside the
//! project's, and two hooks for the glob rules, the project's included: one
//! asks the same engine every other harness asks once a tool has run and
//! keeps the answer, and one hands it over before the next model call. The
//! engine is asked only about the tool call, so it repeats none of the files.

use std::{fs, path::Path};

use uze_core::{
    Result, UzeError,
    home::UzeHome,
    integration::{AgentContext, CarriedRule},
};

use crate::{rules::engine, shared::agent_context::write_private};

const ENGINE: &str = "rules-engine";
const AFTER_TOOL: &str = "after-tool";
const BEFORE_MODEL: &str = "before-model";
/// What the engine answered and no model call has taken, by conversation.
const PENDING: &str = "pending";

/// Writes the carried rules into `rules`, numbered so the harness, which
/// sorts them by name, gives them in order.
pub(super) fn write_carried(rules: &Path, carried: &[CarriedRule]) -> Result<()> {
    for (index, rule) in carried.iter().enumerate() {
        let Some(name) = rule.file.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let text = match fs::read_to_string(&rule.file) {
            Ok(text) => text,
            Err(error) => {
                tracing::warn!(rule = %rule.file.display(), %error, "a rule went before the launch could carry it");
                continue;
            }
        };
        let from = rule.from.replace('@', "-");
        write_private(&rules.join(format!("{index:03}-{from}-{name}")), &text)?;
    }
    Ok(())
}

/// The named hook that asks the engine, or `None` where no glob rule can
/// apply or the engine does not run.
pub(super) fn hook(home: &UzeHome, ctx: &AgentContext) -> Result<Option<serde_json::Value>> {
    if !crate::rules::deliverable_here() || !ctx.rules.is_some_and(|rules| rules.by_glob) {
        return Ok(None);
    }
    let install = |name: &str, source: &str| {
        let path = ctx.dir.join(name);
        uze_platform::executable::install(&path, source.as_bytes())
            .map_err(UzeError::write(&path))?;
        Ok::<_, UzeError>(path.to_string_lossy().into_owned())
    };
    let engine = install(ENGINE, engine::SOURCE)?;
    let after_tool = install(AFTER_TOOL, include_str!("after-tool.sh"))?;
    let before_model = install(BEFORE_MODEL, include_str!("before-model.sh"))?;
    let pending = ctx.dir.join(PENDING).to_string_lossy().into_owned();
    let handler = |script: &str, arguments: &[String]| {
        serde_json::json!({
            "type": "command",
            "command": uze_platform::shell::sealed_script_line(script, arguments),
            "timeout": crate::rules::ENGINE_TIMEOUT_SECONDS,
        })
    };
    let asked = [
        engine,
        home.rules_sessions_dir().to_string_lossy().into_owned(),
        home.clones_path().to_string_lossy().into_owned(),
        ctx.checkout.to_string_lossy().into_owned(),
        pending.clone(),
    ];
    Ok(Some(serde_json::json!({
        "PostToolUse": [{ "matcher": "*", "hooks": [handler(&after_tool, &asked)] }],
        "PreInvocation": [handler(&before_model, &[pending])],
    })))
}

/// The launch's directory as written, and its hooks against real `sh`, `jq`
/// and `git`.
// The hooks are POSIX `sh`, and no launch carries them elsewhere.
#[cfg(all(test, unix))]
mod tests {
    use std::{
        io::Write as _,
        path::PathBuf,
        process::{Command, Stdio},
    };

    use super::*;
    use uze_core::integration::LaunchRules;
    use uze_testkit::temp::TempDir;

    const UI: &str = "---\ntrigger: glob\nglobs: **/src/ui/**\n---\n";

    /// A launch in a checkout with a glob rule of its own, in a dots that
    /// has one of each trigger.
    struct Launch {
        world: PathBuf,
        rules: LaunchRules,
        _scratch: TempDir,
    }

    impl Launch {
        fn new(label: &str) -> Self {
            let scratch = TempDir::new(label);
            let world = fs::canonicalize(scratch.join("")).unwrap();
            let write = |path: &str, text: &str| {
                let path = world.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            };
            write("back/.agents/rules/ui.md", &format!("{UI}FROM BACK\n"));
            write(
                "back/.agents/rules/style.md",
                "---\ntrigger: always_on\n---\nSTYLE\n",
            );
            write("back/src/ui/button.ts", "");
            write("back/src/ui/field.ts", "");
            write("back/src/core/math.ts", "");
            write("dots/acme/.agents/rules/ui.md", &format!("{UI}FROM ACME\n"));
            write(
                "dots/acme/.agents/rules/language.md",
                "---\ntrigger: always_on\n---\nLANGUAGE\n",
            );
            write(
                "store/web/tests.md",
                "---\ntrigger: model_decision\ndescription: When testing\n---\nTESTS\n",
            );
            uze_testkit::git::isolated_git_in(&world.join("back"), &["init", "-q"]);
            let home = UzeHome::at(world.join("uze"));
            fs::create_dir_all(home.clones_path().parent().unwrap()).unwrap();
            let record = serde_json::json!({
                "schema_version": 1,
                "dots": { "acme": {
                    "path": world.join("dots/acme"),
                    "read": "",
                    "projects": { "back": world.join("back") },
                    "rules": { "web@corp": world.join("store/web") },
                }},
            });
            fs::write(home.clones_path(), record.to_string()).unwrap();
            let carried = |from: &str, file: &str| CarriedRule {
                from: from.to_owned(),
                file: world.join(file),
            };
            Self {
                rules: LaunchRules {
                    carried: vec![
                        carried("acme", "dots/acme/.agents/rules/language.md"),
                        carried("web@corp", "store/web/tests.md"),
                    ],
                    by_glob: true,
                },
                world,
                _scratch: scratch,
            }
        }

        fn dir(&self) -> PathBuf {
            self.world.join("agent")
        }

        fn deliver(&self, notes: Option<&str>, rules: Option<&LaunchRules>) {
            fs::create_dir_all(self.dir()).unwrap();
            crate::antigravity::agent_context::deliver(
                &UzeHome::at(self.world.join("uze")),
                &AgentContext {
                    dir: &self.dir(),
                    file: &self.dir().join("context.md"),
                    checkout: &self.world.join("back"),
                    text: "",
                    instructions: "",
                    notes,
                    link: &self.world.join("back~uze"),
                    launch: "launch-1",
                    session: None,
                    rules,
                },
            )
            .unwrap();
        }

        fn hooks(&self) -> Option<serde_json::Value> {
            let text = fs::read_to_string(self.dir().join(".agents/hooks.json")).ok()?;
            Some(serde_json::from_str(&text).unwrap())
        }

        fn carried(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.dir().join(".agents/rules"))
                .into_iter()
                .flatten()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        /// Runs every handler of `event` as the harness does, in a directory
        /// of its own, and answers what each printed.
        fn run(&self, event: &str, payload: &serde_json::Value) -> Vec<String> {
            let hooks = self.hooks().expect("the launch has hooks");
            let handlers = hooks.as_object().unwrap().values().flat_map(|hook| {
                let groups = hook[event].as_array().cloned().unwrap_or_default();
                groups
                    .into_iter()
                    .flat_map(|group| match group.get("hooks") {
                        Some(hooks) => hooks.as_array().unwrap().clone(),
                        None => vec![group],
                    })
            });
            handlers
                .map(|handler| {
                    let mut child = Command::new("sh")
                        .args(["-c", handler["command"].as_str().unwrap()])
                        .current_dir(&self.world)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn()
                        .unwrap();
                    // A handler may answer without reading what it is told.
                    let _ = child
                        .stdin
                        .take()
                        .unwrap()
                        .write_all(payload.to_string().as_bytes());
                    let output = child.wait_with_output().unwrap();
                    assert!(output.status.success());
                    String::from_utf8(output.stdout).unwrap()
                })
                .collect()
        }

        fn touch(&self, conversation: &str, args: serde_json::Value) {
            let printed = self.run(
                "PostToolUse",
                &serde_json::json!({
                    "conversationId": conversation,
                    "workspacePaths": [self.world.join("back")],
                    "toolCall": { "name": "a_tool", "args": args },
                }),
            );
            assert_eq!(printed, ["{}"], "all the event takes");
        }

        fn write(&self, conversation: &str, file: &str) {
            let path = self.world.join("back").join(file);
            self.touch(conversation, serde_json::json!({ "Path": path }));
        }

        /// What the next model call of `conversation` is given.
        fn given(&self, conversation: &str) -> String {
            self.run(
                "PreInvocation",
                &serde_json::json!({ "conversationId": conversation }),
            )
            .into_iter()
            .filter(|printed| !printed.is_empty())
            .map(|printed| {
                let printed: serde_json::Value = serde_json::from_str(&printed).unwrap();
                let steps = printed["injectSteps"].as_array().unwrap();
                assert_eq!(steps.len(), 1);
                steps[0]["systemMessage"]["systemMessage"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
        }
    }

    #[test]
    fn the_rules_from_outside_are_files_written_again_at_each_launch() {
        let launch = Launch::new("agy-rules-files");
        launch.deliver(None, Some(&launch.rules));
        assert_eq!(
            launch.carried(),
            ["000-acme-language.md", "001-web-corp-tests.md"]
        );
        let rule = launch.dir().join(".agents/rules/000-acme-language.md");
        assert!(fs::symlink_metadata(&rule).unwrap().is_file(), "no link");
        assert_eq!(
            fs::read_to_string(rule).unwrap(),
            "---\ntrigger: always_on\n---\nLANGUAGE\n"
        );

        let fewer = LaunchRules {
            carried: launch.rules.carried[1..].to_vec(),
            by_glob: false,
        };
        launch.deliver(None, Some(&fewer));
        assert_eq!(launch.carried(), ["000-web-corp-tests.md"]);
        assert_eq!(launch.hooks(), None, "no glob rule, no hook");
        launch.deliver(None, None);
        assert!(launch.carried().is_empty());
    }

    #[test]
    fn the_call_after_a_write_is_given_the_matching_rules_once() {
        let launch = Launch::new("agy-rules-glob");
        launch.deliver(None, Some(&launch.rules));
        assert_eq!(launch.given("c1"), "");
        launch.write("c1", "src/core/math.ts");
        assert_eq!(launch.given("c1"), "");

        launch.write("c1", "src/ui/button.ts");
        let given = launch.given("c1");
        let at = |text: &str| given.find(text).unwrap_or_else(|| panic!("{given}"));
        assert!(at("FROM BACK") < at("FROM ACME"), "{given}");
        for file_rule in ["STYLE", "LANGUAGE", "TESTS"] {
            assert!(!given.contains(file_rule), "{given}");
        }
        assert_eq!(launch.given("c1"), "", "taken whole");
        launch.write("c1", "src/ui/field.ts");
        assert_eq!(launch.given("c1"), "", "once in the conversation");
    }

    #[test]
    fn a_command_line_names_the_files_it_touches() {
        let launch = Launch::new("agy-rules-command");
        launch.deliver(None, Some(&launch.rules));
        launch.touch(
            "c1",
            serde_json::json!({ "CommandLine": "cat src/ui/button.ts", "Blocking": true }),
        );
        assert!(launch.given("c1").contains("FROM BACK"));
    }

    #[test]
    fn answers_wait_together_for_their_own_conversations_next_call() {
        let launch = Launch::new("agy-rules-several");
        let second = "---\ntrigger: glob\nglobs: **/src/core/**\n---\nFROM CORE\n";
        fs::write(launch.world.join("back/.agents/rules/core.md"), second).unwrap();
        launch.deliver(None, Some(&launch.rules));
        std::thread::scope(|scope| {
            scope.spawn(|| launch.write("c1", "src/ui/button.ts"));
            scope.spawn(|| launch.write("c1", "src/core/math.ts"));
            scope.spawn(|| launch.write("c2", "src/core/math.ts"));
        });
        let (first, other) = (launch.given("c1"), launch.given("c2"));
        for text in ["FROM BACK", "FROM ACME", "FROM CORE"] {
            assert_eq!(first.matches(text).count(), 1, "{first}");
        }
        assert!(other.contains("FROM CORE") && !other.contains("FROM BACK"));
        assert_eq!(launch.given("c1") + &launch.given("c2"), "");
    }

    #[test]
    fn the_notes_and_the_rules_share_one_file() {
        let launch = Launch::new("agy-rules-notes");
        launch.deliver(Some("THE NOTES"), Some(&launch.rules));
        launch.write("c1", "src/ui/button.ts");
        let given = launch.given("c1");
        assert!(given.contains("THE NOTES") && given.contains("FROM BACK"));
        launch.deliver(Some("THE NOTES"), None);
        let hooks = launch.hooks().unwrap();
        assert_eq!(
            hooks.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["uze-agent-context"]
        );
    }

    #[test]
    fn an_engine_that_fails_or_a_payload_it_does_not_know_hands_over_nothing() {
        let launch = Launch::new("agy-rules-failing");
        launch.deliver(None, Some(&launch.rules));
        for payload in [
            serde_json::json!({}),
            serde_json::json!("text"),
            serde_json::json!({ "conversationId": "../c1", "toolCall": { "args": {} } }),
            serde_json::json!({ "conversationId": "c1", "toolCall": { "args": "text" } }),
        ] {
            assert_eq!(launch.run("PostToolUse", &payload), ["{}"]);
            assert_eq!(launch.run("PreInvocation", &payload), [""]);
        }
        fs::write(
            launch.dir().join(ENGINE),
            "#!/bin/sh\necho broken\nexit 3\n",
        )
        .unwrap();
        launch.write("c1", "src/ui/button.ts");
        assert_eq!(launch.given("c1"), "");
        fs::remove_file(launch.dir().join(ENGINE)).unwrap();
        launch.write("c1", "src/ui/button.ts");
        assert_eq!(launch.given("c1"), "");
    }
}
