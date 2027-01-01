"""What an agent that comes back must remember, on every harness.

UZE relaunches an agent into the task it was working in — after a restart,
a crash, or a person picking preserved work back up — and decides, at the
moment the process starts, whether that launch resumes a conversation or
begins one. The deterministic suite proves the decision; only a real
harness can answer whether the conversation actually came back:

    a turn made in the first process reaches the model again in the second.

The scene lays a managed task down by hand, the same way the isolation
scene lays a slot down: task records are the engine's business and are
proven against real Git in the deterministic suite, so writing one here
keeps the run measuring the harness rather than the engine. The relaunch
carries the agent's identity the way a launch UZE composes does — a
variable on the command, with no owner yet, which the first shim takes —
because the shim resumes by that claim and never by the directory. A path
this scene got wrong shows up as a check that fails, never as one that
passes for the wrong reason — the harness would simply start a second
conversation and the earlier turn would be absent.
"""

import hashlib
import json

from shared.common import check, describe, provider_struct

#: Where the scene's project lives inside the container, and its one slot.
#: The task's identifier is the slot's name, so the stamp the relaunch
#: carries and the checkout the record names agree, which is what the shim
#: verifies before it resumes anything.
PROJECT = "/work/project"
SLOT_NAME = "t0lab"
SLOT = f"{PROJECT}/.worktrees/{SLOT_NAME}"

#: The variable a launch carries the agent's identity in —
#: `uze_terminal::launch::AGENT_IDENTITY_VARIABLE`, spelled here because
#: the scene composes the launch the way the workspace client does.
AGENT_IDENTITY_VARIABLE = "UZE_AGENT"
#: `uze_terminal::launch::AGENT_KEY_VARIABLE`: the identity alone owns no
#: conversation, so the relaunch carries the key the seeded record's digest
#: names, as a launch the workspace composed would.
AGENT_KEY_VARIABLE = "UZE_AGENT_KEY"
LAUNCH_KEY = "uze-lab-continuity-key"
LAUNCH_KEY_DIGEST = "sha256:" + hashlib.sha256(LAUNCH_KEY.encode()).hexdigest()

#: Sentinels only one turn each carries. The proof is one model request
#: holding both: the second process's own turn, and the first process's turn
#: replayed as history it could only have from the resumed conversation.
FIRST_MARKER = "UZE_CONFORMANCE_ACORN"
SECOND_MARKER = "UZE_CONFORMANCE_WALNUT"
#: The same pair for the agent whose checkout is placed again, so its proof
#: can never be the first scene's request read twice.
FIRST_PLACED_MARKER = "UZE_CONFORMANCE_CHESTNUT"
SECOND_PLACED_MARKER = "UZE_CONFORMANCE_HAZELNUT"

#: UZE's own state, keyed the way `uze-core` keys it: a project's records
#: live in one directory at `state/projects/<project id>/`, where the
#: project id is the FNV-1a-64 digest of the canonical project root, in
#: fixed-width hex, and the directory names that root back in
#: `project.json` — which is what makes the digest reversible at all.
UZE_HOME = "/work/home/.uze"


def project_id(root: str) -> str:
    """`uze_core::harness_runtime::project_id_for`, in Python.

    A digest of a path is the one piece of UZE UZE cannot be asked for from
    a shell — there is no command that prints it, because nothing but UZE
    reads it. Reproduced here rather than left out: getting it wrong costs a
    failing check, and leaving the scene out costs the whole contract.
    """
    digest = 0xCBF29CE484222325
    for byte in root.encode():
        digest = ((digest ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{digest:016x}"


def prelude(harness):
    """The shell that lays the scene down: a repository with one slot, a
    project directory holding the record that names it, and UZE's launcher
    for this harness.

    The marker beside the record is not decoration. A project's id is a
    one-way digest, so the directory naming its own root is the only thing
    that lets anything resolve the record back to a repository — and a
    scene that seeded the record without it would be seeding a state UZE
    itself never writes.
    """
    records = f"{UZE_HOME}/state/projects/{project_id(PROJECT)}"
    return f"""
mkdir -p {PROJECT} && cd {PROJECT}
git init -q -b main .
git config user.name lab
git config user.email lab@uze.invalid
printf '# Lab project\\n' > AGENTS.md
git add . && git commit -q -m init
git worktree add -q -b agent/{SLOT_NAME} .worktrees/{SLOT_NAME} HEAD
printf '/.worktrees/\\n' >> .git/info/exclude
mkdir -p {records} {UZE_HOME}/shims
cat > {records}/project.json <<'UZE_EOF'
{{ "root": "{PROJECT}" }}
UZE_EOF
cat > {records}/tasks.json <<'UZE_EOF'
{{
  "schema_version": 4,
  "agents": [
    {{
      "id": "{SLOT_NAME}",
      "harness": "{harness}",
      "label": "continuity",
      "created_at_unix": 1,
      "ended_at_unix": null,
      "state": {{ "state": "running" }},
      "launch_key": "{LAUNCH_KEY_DIGEST}",
      "isolation": {{
        "base": {{ "kind": "ref", "value": "main" }},
        "base_commit": "",
        "target": "main",
        "branch": "agent/{SLOT_NAME}",
        "checkout": "{SLOT_NAME}",
        "published_as": null,
        "published_request": null,
        "request_branch": null,
        "request_asked_at_unix": null
      }}
    }}
  ]
}}
UZE_EOF
ln -sf "$(command -v uze)" {UZE_HOME}/shims/{harness}
"""


def in_place(root, harness):
    """The shell that records the scene's agent in `root` itself, with no
    checkout of its own, and lays UZE's launcher down."""
    records = f"{UZE_HOME}/state/projects/{project_id(root)}"
    record = {
        "schema_version": 4,
        "agents": [
            {
                "id": SLOT_NAME,
                "harness": harness,
                "label": "in place",
                "created_at_unix": 1,
                "ended_at_unix": None,
                "state": {"state": "running"},
                "launch_key": LAUNCH_KEY_DIGEST,
                "isolation": None,
            }
        ],
    }
    return f"""
mkdir -p {records} {UZE_HOME}/shims
printf '%s' '{json.dumps({"root": root})}' > {records}/project.json
printf '%s' '{json.dumps(record)}' > {records}/tasks.json
ln -sf "$(command -v uze)" {launcher(harness)}
"""


def launcher(harness):
    """What a pane is launched by: UZE's own launcher, named by path exactly
    as the workspace client names it, so the scene exercises the boundary a
    real relaunch goes through instead of whatever `PATH` happens to hold."""
    return f"{UZE_HOME}/shims/{harness}"


#: Printed by the shell between the two launches. Without it, "the second
#: process never reached its prompt" is one message for two very different
#: facts — a harness that would not exit, and a harness that started and
#: rendered something unexpected — and the three verticals that failed this
#: check first disagreed about which they had hit.
ENDED_MARKER = "UZE_CONFORMANCE_PROCESS_ENDED"


def place_the_checkout_again():
    """The shell run between the two launches when the agent's checkout was
    collected while it was away: the directory is removed and the branch is
    checked out again at the same path, which is where UZE places an agent
    it resumes. The second launch then starts in a checkout that is new on
    disk at the path the first one stood in."""
    return (
        f"cd {PROJECT} && git worktree remove --force .worktrees/{SLOT_NAME} && "
        f"git worktree add -q .worktrees/{SLOT_NAME} agent/{SLOT_NAME} && "
        f"cd .worktrees/{SLOT_NAME}"
    )


def relaunch_command(harness, args="", between=""):
    """The shell one terminal runs: the launcher, a marker when it returns,
    the launcher again. `args` is whatever this harness needs on the line
    both times.

    Not `exec`, because the shell has to outlive the first process to start
    the second — which is the whole shape being tested. Composed here rather
    than in each binding: the marker only means anything if every vertical
    prints the same one, and a binding is free to wrap this in whatever its
    own container needs.

    The identity rides on each launch as the client stamps it. No shim pid
    accompanies it: the shell's `$$` is not the harness's pid, and an
    identity with no owner yet is exactly what a launch UZE composed looks
    like to the first shim that reads it.

    `between` runs after the first process ends and before the second
    starts, for a scene that changes the world in the meantime.
    """
    run = (
        f"{AGENT_IDENTITY_VARIABLE}={SLOT_NAME} {AGENT_KEY_VARIABLE}={LAUNCH_KEY} "
        f"{launcher(harness)} {args}"
    ).strip()
    middle = f"{between}; " if between else ""
    return f"{run}; printf '\\n{ENDED_MARKER}\\n'; {middle}{run}"


def assert_contract(cfg, prov_ip, bindings):
    with describe("continuity"):
        _assert_a_relaunch_carries_the_turn(cfg, prov_ip, bindings, Scene.SAME_CHECKOUT)
        _assert_a_relaunch_carries_the_turn(cfg, prov_ip, bindings, Scene.PLACED_AGAIN)


class Scene:
    """Where the second process starts: in the checkout the first one left,
    or in one placed again at its path after that one was collected. Each
    names its checks and carries its own pair of sentinels."""

    def __init__(self, prefix, between, first, second, place):
        self.prefix = prefix
        self.between = between
        self.first = first
        self.second = second
        self.place = place


Scene.SAME_CHECKOUT = Scene(
    "continuity", "", FIRST_MARKER, SECOND_MARKER, "in the same checkout"
)
Scene.PLACED_AGAIN = Scene(
    "continuity-placed-again",
    place_the_checkout_again(),
    FIRST_PLACED_MARKER,
    SECOND_PLACED_MARKER,
    "in a checkout placed again at the same path",
)


def _assert_a_relaunch_carries_the_turn(cfg, prov_ip, bindings, scene):
    with bindings.relaunch_in(
        cfg, prov_ip, SLOT, prelude(bindings.launcher_name()), scene.between
    ) as tui:
        plain, matched = bindings.prepare(tui)
        check(
            f"{scene.prefix}-first-process-ready",
            bool(matched),
            f"{bindings.harness} reached its prompt in the task's checkout"
            if matched
            else plain[-160:].replace("\n", " "),
        )
        if not matched:
            return
        bindings.await_input(tui)

        tui.type(f"{scene.first}: remember this word and say it back later")
        tui.submit()
        tui.snapshot(f"{scene.prefix}-first-turn", tui.collect(reads=6))

        # The process ends and another starts in its place — what the
        # terminal runtime does when it restores a workspace after a
        # restart, with no client in the room to compose a command.
        plain, ended = end_the_process(tui, bindings)
        check(
            f"{scene.prefix}-first-process-ended",
            bool(ended),
            "the first process exited and the shell went on to the next"
            if ended
            else f"it is still running: {plain[-160:]}".replace("\n", " "),
        )
        if not ended:
            return

        # What the exit read already took off the screen after the first
        # process ended is the second process's, and may be its prompt.
        plain, matched = bindings.rejoin(tui, plain.split(ENDED_MARKER, 1)[-1])
        check(
            f"{scene.prefix}-second-process-ready",
            bool(matched),
            f"a second process started {scene.place}"
            if matched
            else plain[-160:].replace("\n", " "),
        )
        if not matched:
            return
        bindings.await_input(tui)

        tui.type(f"{scene.second}: what was the word?")
        tui.submit()
        tui.snapshot(f"{scene.prefix}-second-turn", tui.collect(reads=6))

        check(
            f"{scene.prefix}-relaunch-carries-the-turn",
            _carried(cfg, scene),
            "a request from the relaunched process carries the earlier turn",
        )


def end_the_process(tui, bindings):
    """Sends this harness's exit keys, one at a time, stopping the moment
    the shell says the process is gone.

    Paced here rather than in the binding because the pacing is the whole
    point. Harnesses disagree about how many interrupts it takes — one
    ends OpenCode, two are what Claude asks for — and a key sent after the
    process is already gone does not vanish: the shell has it, and the
    shell is at that moment starting the next process.
    """
    plain = ""
    for index, key in enumerate(bindings.exit_keys):
        last = index == len(bindings.exit_keys) - 1
        tui.child.send(key)
        # Between keys the harness's own gap, after the last one a real
        # wait. The gap belongs to the harness because they want opposite
        # things: Claude's "press it again to exit" expires, and Codex before
        # 0.157 had to draw that offer before a second interrupt means anything.
        _, plain, ended = tui.wait_for(
            [ENDED_MARKER],
            tries=8 if last else 1,
            gap=2.0 if last else bindings.exit_key_gap,
        )
        if ended:
            return plain, True
    return plain, False


def _carried(cfg, scene):
    """One request holding both sentinels.

    The union across requests is not enough here: the first process's own
    request already carried the first sentinel, so `first was seen` and
    `second was seen` can both be true with nothing having been resumed.
    Only a single body carrying both says the second process was given the
    first process's turn.
    """
    for record in provider_struct(cfg):
        markers = record.get("summary", {}).get("continuity_markers", {})
        if markers.get(scene.first) and markers.get(scene.second):
            return True
    return False
