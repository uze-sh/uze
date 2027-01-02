"""How Claude Code is driven. No assertions live here."""

import json
import shlex
import time

from contract import continuity
from contract.bindings import Bindings, hook_prelude, json_documents
from contract.tui import Tui
from shared.common import squash

from .scenarios import (
    ADDED_DIRECTORY,
    added_directory_pending,
    answer_added_directory,
    claude_container,
    drive_onboarding,
)


class ClaudeBindings(Bindings):
    harness = "claude"
    integration_id = "claude-code"
    display_name = "Claude Code"

    registry_listing = (
        "claude plugin marketplace list --json; claude plugin list --json"
    )
    plugin_listing = "claude plugin list --json"

    def plugin_enabled(self, listing, plugin):
        """`claude plugin list --json`: `[{"id": "<plugin>@<market>",
        "enabled": bool}]` (2.1.316)."""
        return any(
            isinstance(entry, dict)
            and str(entry.get("id", "")).startswith(f"{plugin}@")
            and entry.get("enabled") is True
            for document in json_documents(listing)
            if isinstance(document, list)
            for entry in document
        )

    def reads_as_data(self, path):
        """Where it puts what a connector downloads, and what it notes beside a
        file it reads (2.1.358)."""
        return path == "connector-downloads" or path.endswith(".from.json")

    not_looked_for = {
        ".agents/agents": "UZE's launcher links it in, and the traced turn has none",
        ".agents/skills": "UZE's launcher links it in, and the traced turn has none",
    }

    compact_command = "/compact"
    launch = "exec claude"
    help_snapshots = ((("--help",), "crates/uze-integrations/src/claude/help.txt"),)
    ready_markers = ("Opus", "API Usage Billing", "❯")
    warmup = 6.0
    #: The status line under the prompt names the billing the session runs
    #: on; no first-run dialog draws it (2.1.295).
    input_markers = ("API Usage Billing",)

    def session(self, cfg, prov_ip):
        return Tui(cfg, claude_container(cfg, prov_ip, self.launch), "claude-contract")

    def session_in(self, cfg, prov_ip, cwd, prelude):
        final = f"{prelude}\ncd {cwd} && {self.launch}"
        return Tui(cfg, claude_container(cfg, prov_ip, final), "claude-isolation")

    def relaunch_in(self, cfg, prov_ip, cwd, prelude, between=""):
        """Two launches in one terminal, back to back."""
        relaunch = continuity.relaunch_command(self.launcher_name(), between=between)
        final = f"{prelude}\ncd {cwd} && {relaunch}"
        return Tui(cfg, claude_container(cfg, prov_ip, final), "claude-continuity")

    def prepare(self, tui):
        """Claude opens on a chain of first-run dialogs — welcome, security
        guide, API key, theme, folder trust — before the prompt exists."""
        _, plain, _ = drive_onboarding(tui.child)
        if not plain or not any(m in plain for m in self.ready_markers):
            plain, _ = tui.until(self.ready_markers)
        tui.snapshot("ready", plain)
        return plain, any(marker in plain for marker in self.ready_markers)

    #: A relaunched process proves its prompt by the status line alone: the
    #: `--add-dir` trust question it opens on draws "❯" too (2.1.326).
    rejoin_markers = ("Opus", "API Usage Billing")

    def rejoin(self, tui, already=""):
        """A relaunch asks again for each `--add-dir` folder (2.1.326: the
        answer holds for one session), answered on screen as `prepare`
        answers it, before the prompt can prove anything."""
        plain = already
        for _ in range(6):
            if added_directory_pending(plain):
                answer_added_directory(tui.child)
                plain = ""
            elif any(squash(m) in squash(plain) for m in self.rejoin_markers):
                break
            else:
                _, plain, _ = tui.wait_for(
                    [ADDED_DIRECTORY, *self.rejoin_markers],
                    tries=8,
                    accumulate=True,
                    squash_spaces=True,
                )
        return super().rejoin(tui, plain)

    def skill_catalog(self, tui):
        """The `/` menu is the surface a person invokes from: typing a
        namespace prefix opens its completions. `/skills` is the management
        view and lists every Skill whatever its policy, so it cannot tell a
        model-only Skill from an invocable one."""
        self.await_input(tui)
        tui.type("/flow:")
        catalog = tui.collect(reads=4)
        tui.child.send("\x1b")
        time.sleep(0.5)
        return catalog

    def lists(self, catalog, skill):
        """Claude names a Skill by its namespaced invocation label."""
        return f"flow:{skill}" in catalog.replace(" ", "")

    def invoke(self, tui, skill):
        """Claude invokes a Skill as a slash command on its namespaced label.

        The label is typed in full and submitted twice: the first Enter is
        eaten by the completion popup that opens while typing, the second
        sends the line. A harness that needed only one gets an empty second
        submit, which is inert.
        """
        tui.type(f"/flow:{skill}")
        time.sleep(1.2)
        tui.submit()
        time.sleep(1.0)
        tui.submit()
        return tui.collect(reads=10)

    def mcp_inventory(self, tui):
        """`/mcp` lists every configured server and its connection state."""
        tui.type("/mcp")
        time.sleep(1)
        tui.submit()
        inventory, _ = tui.until(["uze-conformance", "MCP"], tries=8)
        return inventory

    def headless(
        self, cfg, prov_ip, prelude, prompt, cwd, plugins="", delegating=False
    ):
        """`claude -p`: every session's `Agent` tool lists the agent types
        it may dispatch, so `delegating` needs nothing more."""
        final = f"""{prelude}
cd {cwd}
set +e
# decision: headless-permissions
timeout 240 claude -p {shlex.quote(prompt)} --permission-mode bypassPermissions \\
  --output-format json 2>&1
"""
        return claude_container(cfg, prov_ip, final, plugins=plugins, tty=False)

    def dispatch(self, label, prompt):
        """Claude dispatches through its `Agent` tool, naming the agent in
        `subagent_type` (measured on 2.1.283, `experiments/claude/parity`)."""
        args = {
            "subagent_type": label,
            "description": "lab dispatch",
            "prompt": "Run your checks.",
        }
        return "toolcall", {
            "TOOL_NAME": "Agent",
            "TOOL_ARGS": json.dumps(args),
            "TOOL_TRIGGER": prompt,
        }

    #: What Claude puts in front of a person during a turn, each answered
    #: with Enter as a person does: a tool's approval ("Do you want to
    #: proceed?", "... create", "... make this edit"), whose highlighted
    #: option is "Yes"; and, since auto mode became the default permission
    #: mode (2.1.290), its notice about classifier billing ("Enter to
    #: continue"), which the Lab never saw while it ran with
    #: `--permission-mode bypassPermissions`.
    approval_prompts = ("Do you want to", "Enter to continue")

    def hook_session(self, cfg, prov_ip, plugin, tag, before=""):
        final = f"{hook_prelude(self.hook_project)}\n{before}\ncd {self.hook_project} && {self.launch}"
        return Tui(
            cfg,
            claude_container(cfg, prov_ip, final, plugins=plugin),
            f"claude-hooks-{tag}",
        )

    def sequence(self, calls, trigger):
        """Claude's provider scripts `{"name", "args"}` steps; the trigger
        keeps a dispatched subagent's own first request from starting the
        sequence again."""
        steps = [{"name": c["tool"], "args": c["args"]} for c in calls]
        return "toolcall", {"TOOL_SEQUENCE": json.dumps(steps), "TOOL_TRIGGER": trigger}

    #: Claude names a plugin's MCP tool `mcp__plugin_<plugin>_<server>__<tool>`
    #: (`/mcp` lists it as `plugin:uze-mcp-conformance:uze-conformance`) and
    #: defers it: the model loads it with `ToolSearch` before calling it
    #: (2.1.290).
    MCP_TOOL = "mcp__plugin_uze-mcp-conformance_uze-conformance__uze_conformance"

    def shell_in(self, command, workdir=None):
        """`Bash` declares no working directory; a session moves with `cd`."""
        if workdir is not None:
            return None
        return {"tool": "Bash", "args": {"command": command, "description": "lab"}}

    def mcp_calls(self):
        return [
            {
                "tool": "ToolSearch",
                "args": {"query": f"select:{self.MCP_TOOL}", "max_results": 1},
            },
            {"tool": self.MCP_TOOL, "args": {}},
        ]

    def shell_carrier(self, command):
        """Claude's `Monitor` runs a shell command as an event stream; since
        2.1.314 its command reaches the hooks that match `Bash` as a `Bash`
        call (`{command, description}`), while a hook with no matcher sees
        it as `Monitor`. The tool is deferred, and `description` and
        `timeout_ms` are the fields its schema requires (2.1.314)."""
        return [
            {
                "tool": "ToolSearch",
                "args": {"query": "select:Monitor", "max_results": 1},
            },
            {
                "tool": "Monitor",
                "args": {"command": command, "description": "lab", "timeout_ms": 60000},
            },
        ]

    def unsupported(self, prop):
        """Claude Code documents both halves of the invocation policy:
        `disable-model-invocation: true` and `user-invocable: false` (the
        latter hides a Skill from the `/` menu and refuses `/name`), and UZE
        emits both — nothing to declare there.

        What it does not offer is a way to show a hook's denial as a
        decision: 2.1.290 renders every `PreToolUse` denial as
        `PreToolUse:<tool> hook error: <reason>`, the documented
        `permissionDecision: deny` on stdout with exit 0 as much as exit 2,
        and from a hand-written hook with no UZE in it
        (`experiments/claude/deny-render`). UZE answers in the JSON dialect,
        which at least shows the reason without the handler's path."""
        if prop == "hooks.post-workdir-is-start":
            # Measured on 2.1.314: a hook's `cwd` is the shell's own, which
            # a `cd` moves, and `PostToolUse` reports it after the command.
            return (
                "Claude Code reports a post-tool hook's directory after the "
                "command ran, so a `cd` inside the command moves it; no "
                "payload field says where the command started"
            )
        if prop == "hooks.deny-rendered-as-decision":
            return (
                "Claude Code renders every PreToolUse denial as a hook error, "
                "the documented JSON decision included (measured with a "
                "hand-written hook, experiments/claude/deny-render)"
            )
        if prop == "hooks.transform-carrier":
            return (
                "Claude Code lets a hook matching Bash block or ask on a "
                "command the Monitor tool starts, but not approve or rewrite "
                "it (2.1.314 changelog)"
            )
        return None
