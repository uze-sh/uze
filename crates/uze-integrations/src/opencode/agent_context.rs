//! The agent's context on OpenCode: a section of UZE's one plugin, whose
//! `session.hook("context")` pushes onto the request's system parts the
//! document UZE wrote for that conversation.
//!
//! One shared background server serves every OpenCode launch and keeps the
//! environment and configuration of whichever launch started it, so nothing
//! can be handed to it per launch. What it does see is the conversation:
//! UZE assigns the session id before the launch, writes the document under
//! that id, and the plugin — found in the auto-discovered global plugins
//! directory, loaded by a running server without a restart — reads it on
//! every request. A conversation UZE did not launch has no document and is
//! given nothing, unless it is a child of one that has: a subagent runs in
//! a child session with an id of its own, and the plugin follows its
//! `parentID` (asked of `ctx.session.get`) to the nearest session holding a
//! document.
//!
//! `/new` and `/clear` start a conversation UZE never named, and the server
//! is not told which launch it belongs to. The terminal is that launch, with
//! its environment, so the plugin's terminal part points the new conversation
//! at the launch's document, which the server part then reads: what a
//! relaunch writes, and what a withdrawal removes, reaches it too. A
//! terminal UZE did not launch has no document to point at.
//!
//! What that rests on, and where each fact comes from:
//! - Documented (<https://opencode.ai/docs/cli/plugins>): the plugin
//!   directory with `index.ts` and `tui.ts`.
//! - Documented (<https://opencode.ai/docs/build/plugins/cli>): `setup`, its
//!   cleanup, `data.session.get`, `ui.router.current` and `ui.toast.show`.
//! - Read from the source of 2.7.0: `router.current` and `session.get` are
//!   reactive inside a Solid effect; a session's `parentID`, `time.created`
//!   in milliseconds and `location.directory`; a plugin imports `solid-js`
//!   as the terminal's own; and the terminal opens the conversation before
//!   its first prompt is sent, which waits for the server to answer the
//!   session's creation (`tui/src/component/prompt/index.tsx`).
//!
//! When one of them changes, the terminal part says so once and stands
//! down; the server part is loaded on its own.
//!
//! Measured on 2.0.31 (`experiments/opencode/agent-context`): the document
//! lands in a `system` part, a resumed process reads the current one, and
//! no copy is kept in the conversation (`opencode session export` holds
//! none). Measured on 2.0.32 (`experiments/opencode/session-parent`): the
//! `context` event of a subagent's request names only the child session,
//! and `ctx.session.get({ sessionID })` answers it with the parent's id.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use uze_core::{
    Result,
    integration::{AgentContext, ContextContribution},
    session::{POINTER_EXTENSION, SessionId},
};

use crate::shared::agent_context::write_private;

use super::runtime_plugin::Section;

/// Names the launch's document to the terminal the launch starts.
const DOCUMENT_VARIABLE: &str = "UZE_OPENCODE_CONTEXT";

/// The plugin's section reading documents from `dir`. The directory is
/// written into the source rather than read from the environment, because
/// the shared server's environment is not the launch's.
pub(super) fn section(dir: &Path) -> Section {
    let dir = serde_json::to_string(&dir.to_string_lossy()).expect("a path serializes");
    Section {
        name: "agent-context",
        source: format!(
            r#"// The context UZE composed for the conversation it launched, pushed onto the
// system parts of every request. A subagent runs in a child session of its
// own and is given the document of the nearest session above it that has
// one.
async function agentContext(ctx) {{
  const DIR = {dir};
  // A chain of parents is short; the bound only keeps a record that names
  // itself from looping.
  const ANCESTORS = 8;

  // A pointer names a conversation with a document here, never a path.
  function documentOf(id) {{
    const own = join(DIR, `${{id}}.md`);
    if (existsSync(own)) return own;
    const pointer = join(DIR, `${{id}}.{POINTER_EXTENSION}`);
    if (!existsSync(pointer)) return null;
    const named = readFileSync(pointer, "utf8").trim();
    if (!/^[A-Za-z0-9][A-Za-z0-9_-]*$/.test(named)) return null;
    const pointed = join(DIR, `${{named}}.md`);
    return existsSync(pointed) ? pointed : null;
  }}

  async function documentFor(sessionID) {{
    let id = sessionID;
    for (let depth = 0; id && depth <= ANCESTORS; depth++) {{
      const file = documentOf(id);
      if (file) return file;
      let info;
      try {{
        info = await ctx.session.get({{ sessionID: id }});
      }} catch {{
        return null;
      }}
      id = (info?.data ?? info)?.parentID;
    }}
    return null;
  }}

  await ctx.session.hook("context", async (event) => {{
    if (!event.sessionID || !Array.isArray(event.system)) return;
    const file = await documentFor(event.sessionID);
    if (!file) return;
    const text = readFileSync(file, "utf8");
    const first = event.system[0];
    event.system.push(typeof first === "object" && first !== null ? {{ ...first, text }} : text);
  }});
}}"#
        ),
    }
}

/// The plugin's terminal part, which points each conversation the person
/// starts in the launch's terminal, and in its directory, at the launch's
/// document. One from before the terminal opened is not the launch's, one
/// that has a document keeps it, and a subagent's is found through its
/// parent.
pub(super) fn terminal() -> String {
    format!(
        r#"import {{ existsSync, realpathSync, renameSync, rmSync, writeFileSync }} from "node:fs";
import {{ basename, dirname, join }} from "node:path";
import {{ createEffect, createRoot }} from "solid-js";

export default {{
  id: "uze",
  setup(context) {{
    const launched = process.env.{DOCUMENT_VARIABLE};
    if (!launched) return;
    let said = false;
    const guarded = (step) => {{
      try {{
        return step();
      }} catch (error) {{
        if (said) return;
        said = true;
        // What failed may be the API the toast is shown with.
        try {{
          context.ui.toast.show({{
            variant: "error",
            title: "UZE",
            message: `A new conversation here may be without UZE's instructions: ${{error}}`,
          }});
        }} catch {{}}
      }}
    }};

    return guarded(() => {{
      const opened = Date.now();
      const directory = realpathSync(process.cwd());
      const isLaunchs = (session) =>
        !session.parentID &&
        session.time.created >= opened &&
        realpathSync(session.location.directory) === directory;
      const named = (id, extension) => join(dirname(launched), `${{id}}.${{extension}}`);
      // Pointed at the document before the terminal's store had the
      // conversation, and so before it could be told whose it is.
      const unchecked = new Set();

      return createRoot((dispose) => {{
        createEffect(() =>
          guarded(() => {{
            const route = context.ui.router.current();
            if (route.type !== "session") return;
            const id = route.sessionID;
            const session = context.data.session.get(id);
            const wasUnchecked = session !== undefined && unchecked.delete(id);
            if (session && !isLaunchs(session)) {{
              if (wasUnchecked) rmSync(named(id, "{POINTER_EXTENSION}"), {{ force: true }});
              return;
            }}
            if (existsSync(named(id, "md")) || existsSync(named(id, "{POINTER_EXTENSION}"))) return;
            // Whole when it appears: UZE collects a pointer that names nothing.
            const staged = named(id, "{POINTER_EXTENSION}.tmp");
            writeFileSync(staged, basename(launched, ".md"), {{ mode: 0o600 }});
            renameSync(staged, named(id, "{POINTER_EXTENSION}"));
            if (!session) unchecked.add(id);
          }}),
        );
        return dispose;
      }});
    }});
  }},
}};
"#
    )
}

/// Writes the document under the conversation UZE assigned this launch, and
/// names it to the launch's terminal.
pub(super) fn deliver(dir: &Path, ctx: &AgentContext) -> Result<ContextContribution> {
    let Some(session) = ctx.session else {
        return Ok(ContextContribution::default());
    };
    let document = dir.join(format!("{}.md", session.as_str()));
    write_private(&document, ctx.text)?;
    let _ = fs::remove_file(pointer(dir, session));
    Ok(ContextContribution {
        env: vec![(OsString::from(DOCUMENT_VARIABLE), document.into())],
        ..ContextContribution::default()
    })
}

/// Removes the conversation's document, or its pointer to another's, so the
/// plugin gives it nothing.
pub(super) fn withdraw(dir: &Path, session: Option<&SessionId>) {
    if let Some(session) = session {
        let _ = fs::remove_file(dir.join(format!("{}.md", session.as_str())));
        let _ = fs::remove_file(pointer(dir, session));
    }
}

fn pointer(dir: &Path, session: &SessionId) -> PathBuf {
    dir.join(format!("{}.{POINTER_EXTENSION}", session.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_reads_the_conversations_document_and_falls_back_to_its_parent() {
        let dir = PathBuf::from("/runtime/sessions/opencode");
        let source = section(&dir).source;
        assert!(source.contains("ctx.session.hook(\"context\""));
        assert!(
            source.contains("ctx.session.get({ sessionID: id })") && source.contains(".parentID"),
            "a child session falls back to its parent's document"
        );
        let dir_literal = serde_json::to_string(&dir.to_string_lossy()).unwrap();
        assert!(source.contains(&format!("const DIR = {dir_literal};")));
    }

    #[test]
    fn the_document_is_written_under_the_assigned_conversation() {
        let root = uze_testkit::temp::scratch("opencode-agent-context-deliver");
        let session = SessionId::parse("ses_abc").unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("ses_abc.ref"), "ses_first").unwrap();
        let contribution = deliver(
            &root,
            &AgentContext {
                dir: &root.join("agent"),
                file: &root.join("agent").join("context.md"),
                text: "facts",
                instructions: "",
                notes: Some("facts"),
                checkout: &root,
                link: &root.join("link"),
                launch: "l",
                session: Some(&session),
                rules: None,
            },
        )
        .unwrap();
        assert!(contribution.args.is_empty(), "{contribution:?}");
        assert_eq!(
            contribution.env,
            [(
                OsString::from(DOCUMENT_VARIABLE),
                root.join("ses_abc.md").into_os_string()
            )],
            "the terminal is told where the document is, never what it says"
        );
        assert_eq!(
            fs::read_to_string(root.join("ses_abc.md")).unwrap(),
            "facts"
        );
        assert!(
            !root.join("ses_abc.ref").exists(),
            "a conversation with a document of its own points at no other"
        );
        fs::write(root.join("ses_abc.ref"), "ses_first").unwrap();
        withdraw(&root, Some(&session));
        assert_eq!(
            fs::read_dir(&root).unwrap().count(),
            0,
            "a launch with nothing to give leaves nothing behind"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// Runs `driver` under Bun in `root`, with `launched` as the launch's
    /// environment names it, and answers what it printed.
    // Only the Unix jobs install Bun, as for the sibling plugin checks.
    #[cfg(unix)]
    fn driven(root: &Path, launched: Option<&Path>, driver: &str) -> String {
        fs::write(root.join("drive.ts"), driver).unwrap();
        let mut command =
            std::process::Command::new(crate::opencode::bun_for_tests().expect("checked"));
        command
            .args(["run", "drive.ts"])
            .current_dir(root)
            .env_remove(DOCUMENT_VARIABLE);
        if let Some(launched) = launched {
            command.env(DOCUMENT_VARIABLE, launched);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// Starts the terminal part and runs `steps`, JavaScript that opens
    /// conversations with `open(id, entry)`: `entry` is what the terminal's
    /// store has for it, over one the person just started here, or `null`
    /// for nothing yet. Answers what the person was told.
    // Only the Unix jobs install Bun, as for the sibling plugin checks.
    #[cfg(unix)]
    fn terminal_runs(root: &Path, launched: Option<&Path>, steps: &str) -> String {
        // OpenCode hands a plugin its own `solid-js`; this one reruns the
        // effect when the driver says something it read has changed.
        let solid = root.join("node_modules/solid-js");
        fs::create_dir_all(&solid).unwrap();
        fs::write(
            solid.join("index.js"),
            "export const createRoot = (fn) => fn(() => {});\n\
             export const createEffect = (fn) => { globalThis.changed = fn; fn(); };\n",
        )
        .unwrap();
        fs::write(root.join("tui.ts"), terminal()).unwrap();
        driven(
            root,
            launched,
            &format!(
                r#"import plugin from "./tui.ts";
let route = {{ type: "home" }};
let session;
const context = {{
  ui: {{
    router: {{ current: () => route }},
    toast: {{ show: (toast) => console.log(toast.message) }},
  }},
  data: {{ session: {{ get: () => session }} }},
}};
const start = () => plugin.setup(context);
const open = (id, entry = {{}}) => {{
  route = {{ type: "session", sessionID: id }};
  session = entry
    ? {{ id, time: {{ created: Date.now() }}, location: {{ directory: process.cwd() }}, ...entry }}
    : undefined;
  globalThis.changed?.();
}};
{steps}
"#
            ),
        )
    }

    /// A launch's document among the conversations' others.
    // Only the Unix jobs install Bun, as for the sibling plugin checks.
    #[cfg(unix)]
    fn documents(label: &str) -> (PathBuf, PathBuf) {
        let root = uze_testkit::temp::scratch(label);
        let launched = root.join("documents").join("ses_launched.md");
        write_private(&launched, "this launch's").unwrap();
        (root, launched)
    }

    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_conversation_started_in_the_launchs_terminal_points_at_its_document() {
        use std::os::unix::fs::PermissionsExt as _;
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-terminal");
        write_private(&launched.with_file_name("ses_another.md"), "another's").unwrap();

        let said = terminal_runs(
            &root,
            Some(&launched),
            r#"start();
open("ses_cleared");
open("ses_launched");
open("ses_another");
open("ses_subagent", { parentID: "ses_cleared" });
open("ses_earlier", { time: { created: Date.now() - 60_000 } });
open("ses_elsewhere", { location: { directory: "/" } });"#,
        );

        assert_eq!(said, "");
        let pointer = launched.with_file_name("ses_cleared.ref");
        assert_eq!(fs::read_to_string(&pointer).unwrap(), "ses_launched");
        assert_eq!(
            fs::metadata(&pointer).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::read_dir(launched.parent().unwrap()).unwrap().count(),
            3,
            "the two documents and the one pointer"
        );
        let _ = fs::remove_dir_all(root);
    }

    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_pointer_that_could_not_be_written_whole_never_appears() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-terminal-staged");
        fs::create_dir(launched.with_file_name("ses_cleared.ref.tmp")).unwrap();

        let said = terminal_runs(&root, Some(&launched), r#"start(); open("ses_cleared");"#);

        assert!(said.contains("may be without UZE's instructions"), "{said}");
        assert!(!launched.with_file_name("ses_cleared.ref").exists());
        let _ = fs::remove_dir_all(root);
    }

    /// The first prompt does not wait for the terminal's store, so neither
    /// does the pointer; what the store then says can only take it back.
    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_conversation_the_store_does_not_have_yet_is_pointed_at_once() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-terminal-early");

        let said = terminal_runs(
            &root,
            Some(&launched),
            r#"import { existsSync } from "node:fs";
const has = (id) => console.log(id, existsSync(`documents/${id}.ref`));
start();
open("ses_new", null);
has("ses_new");
open("ses_new");
has("ses_new");
open("ses_old", null);
open("ses_old", { time: { created: 0 } });
has("ses_old");
open("ses_new", { location: { directory: "/" } });
has("ses_new");"#,
        );

        assert_eq!(
            said,
            "ses_new true\nses_new true\nses_old false\nses_new true"
        );
        let _ = fs::remove_dir_all(root);
    }

    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_terminal_uze_did_not_launch_points_at_nothing() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-terminal-bare");

        assert_eq!(
            terminal_runs(&root, None, "start();\nopen(\"ses_new\");"),
            ""
        );

        assert_eq!(fs::read_dir(launched.parent().unwrap()).unwrap().count(), 1);
        let _ = fs::remove_dir_all(root);
    }

    /// The terminal part rests on what OpenCode may change: whatever throws,
    /// in setup or in the effect, is said once and never thrown on.
    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_terminal_part_that_breaks_says_so_once_and_never_throws() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-terminal-broken");
        for (broken, toasts) in [
            ("context.ui.router = undefined;", 1),
            ("context.data = undefined;", 1),
            ("process.cwd = () => \"/nowhere/at/all\";", 1),
            ("context.ui = undefined;", 0),
        ] {
            let said = terminal_runs(
                &root,
                Some(&launched),
                &format!("{broken}\nstart();\nopen(\"ses_a\", null);\nopen(\"ses_b\", null);"),
            );
            assert_eq!(said.lines().count(), toasts, "{broken}: {said}");
        }
        let _ = fs::remove_dir_all(root);
    }

    /// What the server part gives each conversation: its document, the one
    /// its pointer names as it is now, and nothing for a pointer that names
    /// a path, no document, or another pointer.
    // Runs the server part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_pointer_gives_the_document_it_names_and_only_one_here() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let (root, launched) = documents("opencode-agent-context-server");
        let directory = launched.parent().unwrap();
        fs::write(root.join("outside.md"), "outside").unwrap();
        for (session, named) in [
            ("ses_cleared", "ses_launched\n"),
            ("ses_path", "../outside"),
            ("ses_absolute", &root.join("outside").to_string_lossy()),
            ("ses_gone", "ses_nowhere"),
            ("ses_chained", "ses_cleared"),
        ] {
            fs::write(directory.join(format!("{session}.ref")), named).unwrap();
        }
        let driver = format!(
            r#"import {{ existsSync, readFileSync, rmSync, writeFileSync }} from "node:fs";
import {{ join }} from "node:path";
{}
let hook;
await agentContext({{
  session: {{
    hook: async (_, given) => {{ hook = given; }},
    get: async ({{ sessionID }}) => ({{ parentID: sessionID === "ses_child" ? "ses_cleared" : undefined }}),
  }},
}});
const given = async (sessionID) => {{
  const event = {{ sessionID, system: ["base"] }};
  await hook(event);
  console.log(sessionID, event.system.slice(1).join("|"));
}};
for (const id of ["cleared", "child", "path", "absolute", "gone", "chained", "bare"]) await given(`ses_${{id}}`);
writeFileSync("documents/ses_launched.md", "relaunched");
await given("ses_cleared");
rmSync("documents/ses_launched.md");
await given("ses_cleared");
"#,
            section(directory).source
        );

        let said = driven(&root, None, &driver);

        assert_eq!(
            said.lines().map(str::trim_end).collect::<Vec<_>>(),
            [
                "ses_cleared this launch's",
                "ses_child this launch's",
                "ses_path",
                "ses_absolute",
                "ses_gone",
                "ses_chained",
                "ses_bare",
                "ses_cleared relaunched",
                "ses_cleared",
            ]
        );
        let _ = fs::remove_dir_all(root);
    }
}
