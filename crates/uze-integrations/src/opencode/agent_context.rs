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
//! its environment, so the plugin's terminal part gives the new conversation
//! the launch's document. It does so when the terminal opens it, which comes
//! before its first prompt is sent: OpenCode sends that once the server has
//! answered the session's creation (`tui/src/component/prompt`, 2.7.0). A
//! terminal UZE did not launch has no document to give.
//!
//! Measured on 2.0.31 (`experiments/opencode/agent-context`): the document
//! lands in a `system` part, a resumed process reads the current one, and
//! no copy is kept in the conversation (`opencode session export` holds
//! none). Measured on 2.0.32 (`experiments/opencode/session-parent`): the
//! `context` event of a subagent's request names only the child session,
//! and `ctx.session.get({ sessionID })` answers it with the parent's id.

use std::{ffi::OsString, fs, path::Path};

use uze_core::{
    Result,
    integration::{AgentContext, ContextContribution},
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

  async function documentFor(sessionID) {{
    let id = sessionID;
    for (let depth = 0; id && depth <= ANCESTORS; depth++) {{
      const file = join(DIR, `${{id}}.md`);
      if (existsSync(file)) return file;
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

/// The plugin's terminal part, which hands the launch's document on to each
/// conversation the person starts in that terminal. One from before it
/// opened is not the launch's, one that has a document keeps it, and a
/// subagent's is found through its parent.
pub(super) fn terminal() -> String {
    format!(
        r#"import {{ copyFileSync, existsSync }} from "node:fs";
import {{ dirname, join }} from "node:path";
import {{ createEffect, createRoot }} from "solid-js";

export default {{
  id: "uze",
  setup(context) {{
    const launched = process.env.{DOCUMENT_VARIABLE};
    if (!launched) return;
    const opened = Date.now();
    return createRoot((dispose) => {{
      createEffect(() => {{
        const route = context.ui.router.current();
        if (route.type !== "session") return;
        const session = context.data.session.get(route.sessionID);
        if (!session || session.parentID || session.time.created < opened) return;
        const document = join(dirname(launched), `${{session.id}}.md`);
        try {{
          if (!existsSync(document)) copyFileSync(launched, document);
        }} catch (error) {{
          context.ui.toast.show({{
            variant: "error",
            title: "UZE",
            message: `This conversation is without UZE's instructions: ${{error}}`,
          }});
        }}
      }});
      return dispose;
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
    Ok(ContextContribution {
        env: vec![(OsString::from(DOCUMENT_VARIABLE), document.into())],
        ..ContextContribution::default()
    })
}

/// Removes the conversation's document, so the plugin gives it nothing.
pub(super) fn withdraw(dir: &Path, session: Option<&uze_core::session::SessionId>) {
    if let Some(session) = session {
        let _ = fs::remove_file(dir.join(format!("{}.md", session.as_str())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use uze_core::session::SessionId;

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
        withdraw(&root, Some(&session));
        assert!(
            !root.join("ses_abc.md").exists(),
            "a launch with nothing to give leaves nothing behind"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// Drives the terminal part with `launched` as the launch's environment
    /// names it, opening in turn each of `sessions` (`[id, parentID, created
    /// before the terminal opened]`), and answers what it told the person.
    // Only the Unix jobs install Bun, as for the sibling plugin checks.
    #[cfg(unix)]
    fn opened(root: &Path, launched: Option<&Path>, sessions: &serde_json::Value) -> String {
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
        fs::write(
            root.join("drive.ts"),
            format!(
                r#"import plugin from "./tui.ts";
const said = [];
let route = {{ type: "home" }};
let session;
plugin.setup({{
  ui: {{ router: {{ current: () => route }}, toast: {{ show: (toast) => said.push(toast.message) }} }},
  data: {{ session: {{ get: () => session }} }},
}});
for (const [id, parentID, earlier] of {sessions}) {{
  route = {{ type: "session", sessionID: id }};
  session = {{ id, parentID, time: {{ created: Date.now() - (earlier ? 60_000 : 0) }} }};
  globalThis.changed?.();
}}
console.log(said.join("\n"));
"#
            ),
        )
        .unwrap();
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

    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_conversation_started_in_the_launchs_terminal_is_given_its_document() {
        use std::os::unix::fs::PermissionsExt as _;
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let root = uze_testkit::temp::scratch("opencode-agent-context-terminal");
        let documents = root.join("documents");
        let launched = documents.join("ses_launched.md");
        write_private(&launched, "this launch's").unwrap();
        write_private(&documents.join("ses_another.md"), "another agent's").unwrap();

        let said = opened(
            &root,
            Some(&launched),
            &serde_json::json!([
                ["ses_cleared", null, false],
                ["ses_another", null, false],
                ["ses_subagent", "ses_cleared", false],
                ["ses_earlier", null, true],
            ]),
        );

        assert_eq!(said, "");
        let read = |name: &str| fs::read_to_string(documents.join(name)).ok();
        assert_eq!(read("ses_cleared.md").as_deref(), Some("this launch's"));
        assert_eq!(
            fs::metadata(documents.join("ses_cleared.md"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600,
            "a copy is as private as what it copies"
        );
        assert_eq!(read("ses_another.md").as_deref(), Some("another agent's"));
        assert_eq!(read("ses_subagent.md"), None, "found through its parent");
        assert_eq!(read("ses_earlier.md"), None, "never the launch's");
        let _ = fs::remove_dir_all(root);
    }

    // Runs the terminal part under Bun, as the sibling plugin checks do on Unix.
    #[cfg(unix)]
    #[test]
    fn a_terminal_uze_did_not_launch_gives_nothing_and_a_lost_document_is_said() {
        if crate::opencode::bun_for_tests().is_none() {
            return;
        }
        let root = uze_testkit::temp::scratch("opencode-agent-context-terminal-bare");
        let documents = root.join("documents");
        fs::create_dir_all(&documents).unwrap();
        let started = serde_json::json!([["ses_new", null, false]]);

        assert_eq!(opened(&root, None, &started), "");
        let said = opened(&root, Some(&documents.join("ses_gone.md")), &started);

        assert!(said.contains("without UZE's instructions"), "{said}");
        assert_eq!(fs::read_dir(&documents).unwrap().count(), 0);
        let _ = fs::remove_dir_all(root);
    }
}
