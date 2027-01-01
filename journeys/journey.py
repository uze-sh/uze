#!/usr/bin/env python3
"""journey — perform a product flow, then check the machine it left behind.

    journey list     [DIR]    what each journey proves, in reading order
    journey validate SPEC     parse it, resolve it, say what is wrong
    journey seed     SPEC     build the disposable world
    journey probe    SPEC     seed, open the app, leave it up to poke at
    journey run      SPEC     seed, perform every scene, check the machine

A journey never asks UZE whether UZE is happy: a `when` step performs the
flow, and every `then` check reads the filesystem, Git, the recorded task
state or the process table. Screen text appears only as `expect` — the gate
that a gesture landed — never as an assertion.
"""

from __future__ import annotations

import argparse
import fnmatch
import glob as globlib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

import yaml

# Every platform question — the process table, a terminal nobody answers,
# the screen a journey reads — is asked of one module, chosen here once.
if sys.platform == "win32":
    import windows as machine
else:
    import unix as machine

# A run reports as it goes, and it has to report as it goes *wherever* it
# runs. Python line-buffers stdout only when it is a terminal; into a pipe —
# which is every CI log and every `| tee` — it switches to 8 KB blocks, so a
# five-minute journey run shows nothing at all and then everything at once.
# Watching a run is how you tell "slow" from "hung", and that distinction is
# the whole reason the output is written a check at a time.
#
# Reconfigured here rather than passing `flush=True` at each call site: there
# are fifteen of those and a sixteenth would silently not do it. (The same
# lesson, from the other direction, is why `tests/scripts/installer-test.sh`
# starts its helper server with `python3 -u`.)
sys.stdout.reconfigure(line_buffering=True)

REPO = Path(__file__).resolve().parent.parent

# Outside the repository on purpose. UZE reads any path containing
# `.worktrees/<id>` as an isolated checkout of the repository above it
# (`isolated_checkout` is lexical), so a world nested under a checkout of
# this repo would open a space rooted at *this* repo rather than at the
# fixture project.
# `realpath`, not just absolute: on macOS `/tmp` is a symlink to `/private/tmp`
# and the kernel answers every question about a process with the real path, so
# a world addressed through the symlink would never match the cwd `lsof`
# reports and a `process: cwd:` check could not hold. Resolves to itself on
# Linux, and leaves the not-yet-created tail alone on both.
WORLDS = Path(
    os.path.realpath(os.environ.get("JOURNEY_WORLDS", machine.DEFAULT_WORLDS))
)
EVIDENCE = Path(
    os.environ.get("JOURNEY_EVIDENCE", Path(__file__).resolve().parent / ".evidence")
)

GREEN, RED, DIM, YELLOW, BOLD, OFF = (
    "\033[38;5;114m",
    "\033[38;5;167m",
    "\033[2m",
    "\033[38;5;179m",
    "\033[1m",
    "\033[0m",
)


def say(message: str) -> None:
    print(f"{GREEN}▸{OFF} {message}", flush=True)


def die(message: str, code: int = 1):
    print(f"journey: {message}", file=sys.stderr)
    raise SystemExit(code)


# ── the world ────────────────────────────────────────────────────────────

# A sandbox that could reach one of these is refused before any gesture.
REAL_ROOTS = [
    Path.home(),
    Path.home() / ".uze",
    Path.home() / ".claude",
    Path.home() / ".codex",
    Path.home() / ".agents",
    Path.home() / ".config" / "opencode",
]


@dataclass
class World:
    root: Path
    project: Path
    env: dict

    @property
    def home(self) -> Path:
        return self.root / "home"

    @property
    def uze_home(self) -> Path:
        return self.home / ".uze"

    def shell_env(self) -> dict:
        """Built, never inherited. An inherited variable is how a sandbox
        ends up talking to the developer's own running UZE."""
        return dict(self.env)

    def vars(self) -> dict:
        names = {
            "world": machine.spell(self.root),
            "home": machine.spell(self.home),
            "uze_home": machine.spell(self.uze_home),
            "project": machine.spell(self.project),
            "repo": machine.spell(REPO),
            "shell_rc": machine.spell(self.home / machine.shell_rc_name()),
            "shell": machine.SHELL,
            "prompt": machine.PROMPT,
            "fake_harness": machine.spell(standin_binary()),
        }
        # Only for a journey that asks for it: resolving it eagerly would
        # put a build in front of every run of every chapter.
        released = RELEASED.get("path")
        if released:
            names["released_uze"] = machine.spell(released)
        return names


# Where the previously released binary is kept between runs, and the one
# resolved for this process. Not the `released` directory the downloaded
# binaries were kept in, so a machine that has one builds from the tag.
RELEASED: dict = {}
RELEASED_CACHE = Path.home() / ".cache" / "uze-journeys" / "released-built"


def released_binary(tag: str) -> Path:
    """The `uze` of a published release, built once from its tag and kept.

    A fixture proves a ladder step. It cannot prove the claim, which is
    about two binaries meeting on one disk: the code a user was running,
    against what this build actually does. Built from the tag rather than
    downloaded from the release, because every run of this chapter counted
    as a download of it, and the release's download count is read as how
    many people installed it.
    """
    RELEASED_CACHE.mkdir(parents=True, exist_ok=True)
    binary = RELEASED_CACHE / tag / "uze"
    if binary.exists():
        RELEASED["path"] = binary
        return binary

    work = RELEASED_CACHE / tag / "build"
    shutil.rmtree(work, ignore_errors=True)
    source = work / "source"
    source.mkdir(parents=True)
    commit = f"refs/tags/{tag}^{{commit}}"
    # A shallow clone (CI's) carries no tags; this one alone is fetched.
    if git_in_repo("rev-parse", "--verify", "--quiet", commit).returncode != 0:
        fetched = git_in_repo("fetch", "--quiet", "--depth", "1", "origin", "tag", tag)
        if fetched.returncode != 0:
            raise Failed(f"could not fetch the tag {tag}: {fetched.stderr.strip()}")
    archive = subprocess.Popen(
        ["git", "-C", str(REPO), "archive", "--format=tar", commit],
        stdout=subprocess.PIPE,
    )
    subprocess.run(["tar", "-x", "-C", str(source)], stdin=archive.stdout, check=True)
    if archive.wait() != 0:
        raise Failed(f"could not read the source of {tag}")
    built = subprocess.run(
        ["cargo", "build", "--locked", "--quiet", "--bin", "uze"],
        cwd=source,
        env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")},
        capture_output=True,
        text=True,
    )
    if built.returncode != 0:
        raise Failed(f"could not build {tag}: {built.stderr.strip()[-2000:]}")
    shutil.copy2(work / "target" / "debug" / "uze", binary)
    # A debug build's symbols are six of its seven parts, and CI keeps this
    # binary in a cache that sits near its allowance.
    subprocess.run(["strip", str(binary)], check=True)
    shutil.rmtree(work, ignore_errors=True)
    RELEASED["path"] = binary
    return binary


def git_in_repo(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", str(REPO), *args], capture_output=True, text=True
    )


def standin_binary() -> Path:
    """The tool that writes the harness stand-ins — `uze-fake-harness` from
    `uze-testkit`."""
    if named := os.environ.get("JOURNEY_FAKE_HARNESS"):
        # Checked, not trusted: a path from the environment that is not there
        # otherwise surfaces as a traceback from the first subprocess call,
        # naming neither the variable nor what to do about it.
        if not Path(named).exists():
            die(f"JOURNEY_FAKE_HARNESS names {named}, which does not exist")
        return Path(named)
    for candidate in (
        REPO / "target" / "debug" / f"uze-fake-harness{machine.EXECUTABLE_SUFFIX}",
        REPO / "target" / "release" / f"uze-fake-harness{machine.EXECUTABLE_SUFFIX}",
    ):
        if candidate.exists():
            return candidate
    die(
        "no uze-fake-harness binary: run `cargo build --features dev-servers --bin uze-fake-harness`. "
        "The stand-ins come from uze-testkit so this tier and the Rust suites cannot come to "
        "disagree about what a harness does."
    )


def install_standins(root: Path, world_spec: dict) -> None:
    """Writes the standard stand-in set into the world's `bin`.

    Never hand-rolled here. A stand-in emulates the side effect UZE reads
    back — `agy plugin install` staging a byte copy UZE then reads as its
    ownership proof, the vendor marketplace state Claude and Codex answer
    from — and a second implementation of that drifting from the first is how
    two tiers disagree about a harness while both stay green. Real vendor
    behaviour is the conformance Lab's verdict; nothing here speaks to a
    model or a provider, and a journey that needs one was in the wrong tier.
    """
    result = subprocess.run(
        [
            str(standin_binary()),
            "--bin-dir",
            str(root / "bin"),
            "--home",
            str(root / "home"),
            "--state-dir",
            str(root / "standin-state"),
            # A journey launches these into panes, so a bare invocation has
            # to hold the terminal the way the real binary does.
            "--interactive",
            *(
                argument
                for name in world_spec.get("scripted_agents") or []
                for argument in ("--scripted-agent", name)
            ),
        ],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        die(f"uze-fake-harness failed: {result.stdout}{result.stderr}")


def install_browser(root: Path) -> Path:
    """The browser of every world: one that opens nothing and appends what it
    was given to `opened.jsonl`. Every world has it, and not only those that
    read that file, so no journey can open a page on the desktop it runs on."""
    result = subprocess.run(
        [str(standin_binary()), "--bin-dir", str(root / "bin")]
        + ["--browser", str(root / "opened.jsonl")],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        die(f"uze-fake-harness failed: {result.stdout}{result.stderr}")
    return Path(result.stdout.strip())


def guard(root: Path) -> None:
    root = root.resolve()
    for real in REAL_ROOTS:
        real = real.resolve()
        if root == real or real.is_relative_to(root):
            die(f"refusing to run: the sandbox at {root} would contain {real}")


def hold_world(root: Path) -> None:
    """One run in a world at a time, for as long as this process lives.

    A world is one directory, one HOME and therefore one terminal-server
    endpoint and one task store, so two runs of the same journey at once
    are one world with two owners: the second `build_world` deletes the
    first run's checkouts from under its agent, and the first run's
    teardown stops the second run's server and signals its processes.
    Each then fails in whatever scene it was in — a `wait` that never
    happens, a pane that says `Terminated` — and records a store the other
    run wrote. The lease lives beside the world, not inside it, because
    the world itself is deleted and rebuilt; it is never closed on purpose,
    so it is released only when the process exits, which is after teardown.
    A second run waits rather than refusing: it is usually the operator
    comparing two builds of the same journey, and both measurements are
    only worth having if they ran alone.
    """
    root.parent.mkdir(parents=True, exist_ok=True)
    machine.take_lease(
        f"{root}.lease",
        lambda holder: say(f"waiting for the run holding {root} (pid {holder})"),
    )


def build_world(spec: dict, slug: str, binary: Path, keep: bool) -> World:
    root = WORLDS / slug
    guard(root)
    hold_world(root)
    if root.exists() and not keep:
        shutil.rmtree(root)
    world_spec = spec.get("world", {})
    # A journey that means to prove two binaries meeting on one disk says
    # which release the other one is. Resolved here rather than lazily, so
    # a chapter that needs the network fails saying so instead of halfway
    # through a gesture.
    if released := world_spec.get("released"):
        released_binary(released)
    # Deliberately not `home/.uze`: UZE creates its own home on demand, and a
    # world that pre-creates it makes that unprovable.
    for part in ("home", "run", "bin", "projects"):
        (root / part).mkdir(parents=True, exist_ok=True)

    install_standins(root, world_spec)
    browser = install_browser(root)

    env = {
        "HOME": str(root / "home"),
        "UZE_HOME": str(root / "home" / ".uze"),
        **machine.world_environment(root, binary),
        "GIT_AUTHOR_NAME": "Ada Lovelace",
        "GIT_AUTHOR_EMAIL": "ada@journey.test",
        "GIT_COMMITTER_NAME": "Ada Lovelace",
        "GIT_COMMITTER_EMAIL": "ada@journey.test",
        "GIT_CONFIG_GLOBAL": str(root / "home" / ".gitconfig"),
        # A world is sealed from the Internet by construction, and a release
        # check is the one thing the binary under test would reach for on
        # its own — and a notice it drew would be a screen no journey wrote.
        "UZE_AUTOUPDATE": "off",
        "BROWSER": str(browser),
    }
    # Built, never inherited — with named exceptions, each one a question
    # that cannot be answered without it reaching the processes under test.
    # `LLVM_PROFILE_FILE` is how a coverage-instrumented binary writes its
    # counters ("what do the journeys actually reach"); the two telemetry
    # variables are how a run says where its time went ("what does this flow
    # actually cost"), which is otherwise unobservable from outside a world
    # this sealed. Each is passed through only when the caller set it, so an
    # ordinary run is unaffected.
    for passed_through in (
        "LLVM_PROFILE_FILE",
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        "UZE_LOG",
    ):
        if value := os.environ.get(passed_through):
            env[passed_through] = value

    (root / "home" / ".gitconfig").write_text(
        "[user]\n\tname = Ada Lovelace\n\temail = ada@journey.test\n"
        "[init]\n\tdefaultBranch = main\n[advice]\n\tdetachedHead = false\n"
    )

    # Anything a journey needs staged in its world that is not the project
    # itself — a marketplace to install from, a file a command reads.
    for relative, content in (world_spec.get("files") or {}).items():
        staged = root / relative
        staged.parent.mkdir(parents=True, exist_ok=True)
        staged.write_text(content)

    commit_staged_marketplaces(root, env)

    name = world_spec.get("project", "demo-app")
    project = root / "projects" / name
    if not project.exists():
        seed_project(project, world_spec, env)
    if this_build_opens_first(spec) and not world_spec.get("first_run"):
        set_up_the_machine(root, binary, env)
    return World(root=root, project=project, env=env)


def this_build_opens_first(spec: dict) -> bool:
    """Whether the first binary a journey opens is the one under test.
    A world whose first `open` is the previous release is a machine that
    release prepared, and this build writing to it first would put this
    build's state under the claim that the release wrote it."""
    opened = (
        str(step["open"])
        for scene in spec.get("scenes") or []
        for step in scene.get("when") or []
        if "open" in step
    )
    return "{uze}" in next(opened, "")


def set_up_the_machine(root: Path, binary: Path, env: dict) -> None:
    """A machine somebody works in is one where `uze setup` has run.

    UZE asks which harnesses to set up before it opens on a machine it has
    never run on, so a world left bare would meet that question instead of the
    workspace in every journey about the workspace. The question is the
    first run's own story, told by a journey whose world says
    `first_run: true`; every other world is the machine after it. Without a
    terminal `setup` provisions every registered harness, which in a world
    is every stand-in.
    """
    if (Path(env["UZE_HOME"]) / "state").is_dir():
        return
    result = machine.run_with_a_terminal([str(binary), "setup"], cwd=root, env=env)
    if result.returncode != 0:
        die(
            f"`uze setup` failed while building the world: {result.stdout}{result.stderr}"
        )


def commit_staged_marketplaces(root: Path, env: dict) -> None:
    """Makes every staged marketplace the repository a marketplace is.

    UZE reads a marketplace at a commit — that is what lets it say whether
    the bytes it installed are still the bytes there, and whether anything
    newer exists — so a loose directory of files is refused before any
    install. A journey stages its market as files, so the world commits
    them, exactly as a person would have before pointing UZE at it.
    """
    for manifest in sorted(root.rglob("marketplace.json")):
        market = manifest.parent
        if (market / ".git").exists():
            continue
        for args in (
            ("git", "init", "-q", "-b", "main"),
            ("git", "add", "-A"),
            ("git", "commit", "-q", "-m", "chore: publish the marketplace"),
        ):
            subprocess.run(args, cwd=market, env=env, check=True, capture_output=True)


def seed_project(project: Path, world_spec: dict, env: dict) -> None:
    project.mkdir(parents=True)

    def run(*args: str) -> None:
        subprocess.run(args, cwd=project, env=env, check=True, capture_output=True)

    run("git", "init", "-q", "-b", "main")
    commits = world_spec.get("commits") or [
        {"message": "chore: initial commit", "files": {"README.md": "# demo-app\n"}},
        {
            "message": "feat(api): add the health endpoint",
            "files": {"src/main.rs": "fn main() {}\n"},
        },
        {
            "message": "docs: describe the request lifecycle",
            "files": {"docs/lifecycle.md": "# Request lifecycle\n"},
        },
    ]
    for commit in commits:
        for path, body in commit.get("files", {}).items():
            target = project / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(body)
        run("git", "add", "-A")
        run("git", "commit", "-q", "-m", commit["message"])
    if manifest := world_spec.get("manifest"):
        (project / "agents.yaml").write_text(manifest)
        run("git", "add", "-A")
        run("git", "commit", "-q", "-m", "chore: declare the worktree policy")
    # A bare repository beside the project, as its `origin`. What a journey
    # about publishing needs and nothing else does: a claim about a branch
    # reaching a remote has to be read off a remote that exists.
    if world_spec.get("remote") == "bare":
        origin = project.parent / f"{project.name}.git"
        subprocess.run(
            ("git", "init", "-q", "--bare", "-b", "main", str(origin)),
            env=env,
            check=True,
            capture_output=True,
        )
        run("git", "remote", "add", "origin", str(origin))
        run("git", "push", "-q", "-u", "origin", "main")


# ── the screen ───────────────────────────────────────────────────────────


@dataclass
class Screen:
    """The app's terminal, as this platform holds it (`machine.Terminal`).
    Coordinates are read from the frame on screen now — never typed in
    advance, because strips move."""

    terminal: machine.Terminal
    sidebar: int = 31

    def pane(self) -> str:
        return self.terminal.pane()

    def alive(self) -> bool:
        return self.terminal.alive()

    def band(self, where: str) -> tuple[int, int]:
        # The strip is the tab row right of the sidebar: the sidebar's own
        # header shares its line, and `+ space` there is not the strip's `+`.
        # The bar is its mirror at the screen's foot, where plugins' doors
        # and items stand.
        # In the focused layout the sidebar is away and the strip starts at
        # the screen's edge with `»`, the way back.
        away = self.pane().lstrip().startswith("»")
        pane = (1 if away else self.sidebar + 1, 9999)
        return {
            "sidebar": (1, self.sidebar),
            "pane": pane,
            "strip": pane,
            "bar": pane,
        }.get(where, (1, 9999))

    def rows_of(self, where: str) -> tuple[int, list[str]]:
        """The rows a search in `where` reads, and the row number of the first."""
        rows = self.pane().splitlines()
        if where == "strip":
            return 1, rows[:1]
        if where == "bar":
            return len(rows), rows[-1:]
        return 1, rows

    def find(self, text: str, where: str = "screen", occurrence="first"):
        low, high = self.band(where)
        first, rows = self.rows_of(where)
        hits = []
        for row, line in enumerate(rows, first):
            start = low - 1
            while (col := line.find(text, start, high)) != -1:
                hits.append((row, col + 1))
                start = col + 1
        if not hits:
            return (0, 0)
        if occurrence == "last":
            return hits[-1]
        if isinstance(occurrence, int):
            return hits[occurrence - 1] if 0 < occurrence <= len(hits) else (0, 0)
        return hits[0]

    def find_glyph(self, glyphs: str, where: str = "screen", occurrence="first"):
        low, high = self.band(where)
        first, rows = self.rows_of(where)
        hits = []
        for row, line in enumerate(rows, first):
            for col, char in enumerate(line[low - 1 : high], low):
                if char in glyphs:
                    hits.append((row, col))
        if not hits:
            return (0, 0)
        if occurrence == "last":
            return hits[-1]
        if isinstance(occurrence, int):
            return hits[occurrence - 1] if 0 < occurrence <= len(hits) else (0, 0)
        return hits[0]

    def shows(self, pattern: str, where: str = "screen") -> bool:
        if where in ("strip", "bar"):
            low, high = self.band(where)
            haystack = "".join(self.rows_of(where)[1])[low - 1 : high]
        else:
            haystack = self.pane()
        return re.search(pattern, haystack) is not None

    def key(self, name: str) -> None:
        self.terminal.key(name)

    def literal(self, text: str) -> None:
        self.terminal.literal(text)

    def mouse(self, col: int, row: int, button: int = 0) -> None:
        # SGR (1006) press/release into the pty: an app that enabled mouse
        # reporting cannot tell this from a hand.
        self.literal(f"\033[<{button};{col};{row}M")
        time.sleep(0.07)
        self.literal(f"\033[<{button};{col};{row}m")

    def drag(self, start: tuple[int, int], end: tuple[int, int], shift: bool) -> None:
        # Press, one motion report per cell, release — the SGR a terminal
        # sends for a held left button, with Shift's bit when it is held.
        modifier = 4 if shift else 0
        (col, row), (to_col, to_row) = start, end
        self.literal(f"\033[<{modifier};{col};{row}M")
        step = 1 if to_col >= col else -1
        for through in range(col + step, to_col + step, step):
            time.sleep(0.03)
            self.literal(f"\033[<{32 + modifier};{through};{to_row}M")
        time.sleep(0.07)
        self.literal(f"\033[<{modifier};{to_col};{to_row}m")

    def wheel(self, col: int, row: int, notches: int, up: bool) -> None:
        # One SGR report a notch, and no release: a wheel has none.
        for _ in range(notches):
            self.literal(f"\033[<{64 if up else 65};{col};{row}M")
            time.sleep(0.02)

    def type_text(self, text: str) -> None:
        for char in text:
            self.literal(char)
            time.sleep(0.03)

    def kill(self) -> None:
        self.terminal.kill()

    def wait_until_gone(self, seconds: float) -> bool:
        deadline = time.monotonic() + seconds
        while self.alive():
            if time.monotonic() > deadline:
                return False
            time.sleep(0.2)
        return True


# ── performing ───────────────────────────────────────────────────────────


class Failed(Exception):
    """A gesture that did not happen, or a check that did not hold."""


GESTURES = (
    "open",
    "click",
    "rclick",
    "dclick",
    "drag",
    "wheel",
    "type",
    "key",
    "shell",
    "kill",
    "wait",
)
AIMED = ("click", "rclick", "dclick", "drag", "wheel")


@dataclass
class Runner:
    world: World
    binary: Path
    screen: Screen | None = None
    captures: dict = field(default_factory=dict)
    cast: Path | None = None
    title: str = "journey"

    def resolve(self, value):
        if isinstance(value, str):
            # `{python}` is the interpreter running this suite: a world's PATH
            # reaches only the system's, which on macOS is a shim that may
            # never answer from a sealed environment.
            names = {
                **self.world.vars(),
                "uze": machine.spell(self.binary),
                "python": machine.spell(sys.executable),
            }

            def swap(match):
                return names.get(match.group(1), match.group(0))

            return re.sub(r"\{([a-z_]+)\}", swap, value)
        if isinstance(value, list):
            return [self.resolve(item) for item in value]
        if isinstance(value, dict):
            return {key: self.resolve(item) for key, item in value.items()}
        return value

    # gestures ------------------------------------------------------------

    def perform(self, step: dict) -> None:
        action = next((name for name in GESTURES if name in step), None)
        if action is None:
            raise Failed(f"no gesture in step {step!r}")
        getattr(self, f"_{action}")(step)
        if expect := step.get("expect"):
            self.await_screen(
                self.resolve(expect),
                step.get("expect_in", "screen"),
                float(step.get("expect_timeout", 15)),
                step,
            )
        if (refuse := step.get("refuse")) and self.screen and self.screen.shows(refuse):
            raise Failed(f"screen shows what it must not ({refuse!r})")
        time.sleep(float(step.get("pause", 0.4)))

    def await_screen(
        self, pattern: str, where: str, timeout: float, step: dict
    ) -> None:
        # Monotonic, like every other deadline here: a wall clock that steps
        # backwards stretches this into a wait that never ends, and one that
        # steps forward fires it early — a gesture reported as "never showed"
        # because the host adjusted its time is the worst kind of false
        # failure, and the hardest to stop believing.
        deadline = time.monotonic() + timeout
        while not self.screen.shows(pattern, where):
            if time.monotonic() > deadline:
                raise Failed(f"{self.label(step)}: never showed {pattern!r}")
            time.sleep(0.3)

    @staticmethod
    def label(step: dict) -> str:
        return step.get("say") or next(
            (f"{name} {step[name]!r}" for name in GESTURES if name in step), "step"
        )

    def _open(self, step: dict) -> None:
        tap = step.get("tap")
        if tap and machine.Terminal.TAP_REFUSAL:
            raise Failed(machine.Terminal.TAP_REFUSAL)
        terminal = machine.Terminal.open(
            self.resolve(step["open"]),
            cwd=self.resolve(step.get("in", "{project}")),
            env=self.world.shell_env(),
            cols=int(step.get("cols", 150)),
            rows=int(step.get("rows", 40)),
            cast=self.cast,
            title=self.title,
            tap=self.resolve(tap) if tap else None,
        )
        self.screen = Screen(terminal)
        time.sleep(1.5)

    def close_app(self) -> None:
        """Quits the app the way a person does, then kills what is left.

        Not tidiness: a process killed by a signal never runs its exit
        handlers, so anything it was going to write on the way out — a
        coverage profile, a flushed state file — is simply lost, and a
        measurement of what the journeys reach comes back reading zero for
        every long-lived process. Asking it to quit first is also the only
        thing that exercises the shutdown path at all.
        """
        if self.screen is None:
            return
        if self.screen.alive():
            self.screen.key("C-q")
            self.screen.wait_until_gone(10)
        self.screen.kill()

    def _target(self, step: dict) -> tuple[int, int]:
        where = step.get("in", "screen")
        occurrence = step.get("occurrence", "first")
        action = next(name for name in AIMED if name in step)
        if glyphs := step.get("glyph"):
            row, col = self.screen.find_glyph(glyphs, where, occurrence)
        else:
            row, col = self.screen.find(step[action], where, occurrence)
        if col <= 0:
            raise Failed(f"{self.label(step)}: target is not on screen")
        return row + int(step.get("row_offset", 0)), col + int(step.get("offset", 0))

    def _click(self, step: dict) -> None:
        row, col = self._target(step)
        self.screen.mouse(col, row)

    def _rclick(self, step: dict) -> None:
        row, col = self._target(step)
        self.screen.mouse(col, row, button=2)

    def _dclick(self, step: dict) -> None:
        row, col = self._target(step)
        self.screen.mouse(col, row)
        time.sleep(0.5)
        row, col = self._target(step)
        self.screen.mouse(col, row)
        time.sleep(0.11)
        self.screen.mouse(col, row)

    def _drag(self, step: dict) -> None:
        # From the first cell of the target across `span` cells, default
        # the target's own width: a drag that selects exactly what it names.
        row, col = self._target(step)
        span = int(step.get("span", len(step["drag"])))
        self.screen.drag((col, row), (col + span - 1, row), bool(step.get("shift")))

    def _wheel(self, step: dict) -> None:
        row, col = self._target(step)
        notches = int(step.get("notches", 1))
        self.screen.wheel(col, row, notches, bool(step.get("up")))

    def _type(self, step: dict) -> None:
        if clear := step.get("clear"):
            for _ in range(32 if clear == "all" else int(clear)):
                self.screen.key("BSpace")
                time.sleep(0.03)
        self.screen.type_text(self.resolve(step["type"]))
        if step.get("submit", True):
            time.sleep(0.3)
            self.screen.key("Enter")

    def _key(self, step: dict) -> None:
        keys = step["key"] if isinstance(step["key"], list) else [step["key"]]
        for name in keys:
            self.screen.key(name)
            time.sleep(0.08)

    def _shell(self, step: dict) -> None:
        command = self.resolve(step["shell"])
        env = self.world.shell_env()
        if inherit := step.get("inherit"):
            env.update(self.inherited(self.resolve(inherit)))
        result = machine.run_with_a_terminal(command, cwd=self.world.project, env=env)
        if result.returncode != 0 and step.get("check", True):
            raise Failed(
                f"{self.label(step)}: shell failed ({result.returncode})\n"
                f"{result.stdout}{result.stderr}"
            )

    def _kill(self, step: dict) -> None:
        """Ends every process of this world matching `kill`, at once and
        without asking, the way a reboot ends them, and waits for them to be
        gone. Read from the process table, which every platform answers."""
        pattern = self.resolve(step["kill"])
        victims = [int(pid) for pid in machine.pids_matching(pattern) if self.owns(pid)]
        for pid in victims:
            machine.kill(pid)
        deadline = time.monotonic() + float(step.get("timeout", 20))
        while survivors := [pid for pid in victims if machine.process_alive(pid)]:
            if time.monotonic() > deadline:
                raise Failed(f"{self.label(step)}: still running: {survivors}")
            time.sleep(0.2)

    def owns(self, pid: int | str) -> bool:
        """Whether `pid` belongs to this world: it carries the world's HOME,
        which no other world's process and none of the developer's does."""
        environ = machine.process_environ(pid)
        return bool(environ) and f"HOME={self.world.home}".encode() in environ

    def inherited(self, inherit: dict) -> dict:
        """The variables `inherit["names"]` holds in the environment of the
        newest process matching `inherit["from"]`: a step run as that
        process, with the identity its launch carried rather than any record
        of it. Read from the process table, which every platform answers."""
        pids = sorted(int(pid) for pid in machine.pids_matching(inherit["from"]))
        if not pids:
            raise Failed(f"no process matches {inherit['from']!r} to inherit from")
        environ = machine.process_environ(pids[-1]) or b""
        entries = re.split(rb"[\0\s]", environ)
        found = {}
        for name in inherit["names"]:
            prefix = f"{name}=".encode()
            value = next(
                (e[len(prefix) :] for e in entries if e.startswith(prefix)), None
            )
            if value is None:
                raise Failed(f"{name} is not in the environment of {inherit['from']!r}")
            found[name] = value.decode()
        return found

    def _wait(self, step: dict) -> None:
        until = self.resolve(step.get("until", ""))
        kind = step["wait"]
        deadline = time.monotonic() + float(step.get("timeout", 60))
        while True:
            if kind == "shell":
                ok = (
                    subprocess.run(
                        machine.shell_argv(until),
                        cwd=self.world.project,
                        env=self.world.shell_env(),
                        capture_output=True,
                    ).returncode
                    == 0
                )
            elif kind == "file":
                ok = bool(globlib.glob(machine.host_path(until)))
            elif kind == "screen":
                ok = self.screen.shows(until, step.get("in", "screen"))
            elif kind == "agents":
                # What UZE recorded about its agents, read the way the
                # `agents` check reads it: a reconciliation writes it after
                # the screen has moved on, and a slow machine takes longer.
                ok, _ = Checker(self)._agents({"agents": step["agents"]})
            else:
                raise Failed(f"unknown wait kind {kind!r}")
            if ok:
                break
            if time.monotonic() > deadline:
                raise Failed(
                    f"{self.label(step)}: waited, it never happened ({until!r})"
                )
            time.sleep(0.5)
        time.sleep(float(step.get("settle", 1.0)))


# ── checking the machine ─────────────────────────────────────────────────


def snapshot_tree(roots: list[str], ignore: list[str] | None = None) -> dict:
    """Every path under `roots`, with a digest of what it holds — file bytes,
    or a symlink's target. What "nothing was left behind" is measured
    against, and the reason it is a digest rather than a listing: an artifact
    that survived a removal with different content is still an orphan.

    `ignore` drops paths by glob, for the ones a snapshot must not be about:
    a lock every command takes and drops says nothing about what a command
    left behind, and a claim that fails on it is failing on the wrong thing.
    Name them, so that what is excused from a "nothing moved" claim is
    written in the journey rather than decided here."""
    ignore = ignore or []
    found = {}
    for root in roots:
        base = Path(root)
        if not base.exists():
            continue
        for path in sorted(base.rglob("*")):
            key = f"{base.name}/{path.relative_to(base)}"
            if any(fnmatch.fnmatch(key, pattern) for pattern in ignore):
                continue
            if path.is_symlink():
                found[key] = f"-> {os.readlink(path)}"
            elif path.is_dir():
                found[key] = "dir"
            else:
                try:
                    found[key] = hashlib.sha256(path.read_bytes()).hexdigest()[:16]
                except OSError as error:
                    found[key] = f"unreadable: {error}"
    return found


def resolve_json(document, path: str) -> list:
    """A dotted path into a JSON document, where `*` takes every value of an
    object or every element of a list. Small on purpose: a check reads a fact
    off a document UZE wrote, and a query language would invite asserting on
    a document's shape instead of on what it says."""
    nodes = [document]
    for part in [segment for segment in path.split(".") if segment]:
        next_nodes = []
        for node in nodes:
            if part == "*":
                if isinstance(node, dict):
                    next_nodes += list(node.values())
                elif isinstance(node, list):
                    next_nodes += node
            elif isinstance(node, dict) and part in node:
                next_nodes.append(node[part])
            elif isinstance(node, list) and part.isdigit() and int(part) < len(node):
                next_nodes.append(node[int(part)])
        nodes = next_nodes
    return nodes


VERBS = (
    "dir",
    "file",
    "launcher",
    "tree",
    "json",
    "git",
    "tasks",
    "agents",
    "process",
    "capture",
    "cmd",
)


# The checks whose subject is a path on disk, and where inside them it is.
PATH_FIELDS = {
    "dir": (),
    "file": (),
    "launcher": (),
    "json": (),
    "tree": (),
    "capture": ("dirs", "tree"),
}


def on_disk(spec: dict) -> dict:
    """A check with each path it reads spelled as this platform's filesystem
    holds it. A journey names what UZE was asked to write — a skill called
    `flow:commit` — and on Windows that is a directory UZE named `flow-commit`,
    because NTFS reads a colon as a stream separator."""

    def held(value):
        if isinstance(value, str):
            return machine.host_path(value)
        if isinstance(value, list):
            return [held(item) for item in value]
        return value

    spec = dict(spec)
    for verb, inner in PATH_FIELDS.items():
        if verb not in spec:
            continue
        if not inner:
            spec[verb] = held(spec[verb])
        elif isinstance(spec[verb], dict):
            spec[verb] = {
                key: held(value) if key in inner else value
                for key, value in spec[verb].items()
            }
    return spec


class Checker:
    def __init__(self, runner: Runner):
        self.runner = runner
        self.world = runner.world

    def agents(self) -> list:
        stores = sorted(
            (self.world.uze_home / "state" / "projects").glob("*/tasks.json")
        )
        out = []
        for store in stores:
            try:
                out += json.loads(store.read_text()).get("agents", [])
            except json.JSONDecodeError:
                pass
        return sorted(out, key=lambda agent: agent.get("created_at_unix", 0))

    def tasks(self) -> list:
        """The isolated agents, each read as one record: the agent's own
        fields with its isolation's on top, which is how every check below
        asks about a branch or a checkout without knowing where the field
        sits in the document.

        Where the work stands is the agent's own now, and the isolation no
        longer carries one — so it survives the merge below and the checks
        keep reading `task["state"]`. An agent in the project's root has a
        state too; it is left out here because these checks are about the
        branch UZE cut, and it has none."""
        return [
            {**agent, **agent["isolation"]}
            for agent in self.agents()
            if agent.get("isolation")
        ]

    def git(self, where: Path, *args: str) -> str:
        return subprocess.run(
            ["git", *args],
            cwd=where,
            env=self.world.shell_env(),
            capture_output=True,
            text=True,
        ).stdout

    def check(self, spec: dict) -> tuple[bool, str]:
        verb = next((name for name in VERBS if name in spec), None)
        if verb is None:
            return False, f"no check verb in {spec!r}"
        return getattr(self, f"_{verb}")(on_disk(self.runner.resolve(spec)))

    # verbs ---------------------------------------------------------------

    def _dir(self, spec: dict) -> tuple[bool, str]:
        pattern = spec["dir"]
        found = sorted(path for path in globlib.glob(pattern) if Path(path).is_dir())
        names = sorted(Path(path).name for path in found)
        if "count" in spec and len(found) != spec["count"]:
            return (
                False,
                f"{pattern}: expected {spec['count']} directories, found {len(found)} {names}",
            )
        if spec.get("exists") is True and not found:
            return False, f"{pattern}: nothing there"
        if spec.get("exists") is False and found:
            return False, f"{pattern}: still there {names}"
        if remembered := spec.get("same_as"):
            before = self.runner.captures.get(remembered)
            if before is None:
                return False, f"no capture named {remembered!r}"
            if set(names) != set(before):
                return False, (
                    f"{pattern}: the set changed\n"
                    f"        was {sorted(before)}\n        now {names}"
                )
        return True, f"{pattern}: {names}"

    def _file(self, spec: dict) -> tuple[bool, str]:
        pattern = spec["file"]
        found = sorted(path for path in globlib.glob(pattern) if Path(path).is_file())
        if spec.get("exists") is False:
            return (not found), (
                f"{pattern}: still there" if found else f"{pattern}: absent"
            )
        if not found:
            return False, f"{pattern}: nothing there"
        if "count" in spec and len(found) != spec["count"]:
            return (
                False,
                f"{pattern}: expected {spec['count']} files, found {len(found)}",
            )
        if text := spec.get("contains"):
            missing = [
                path
                for path in found
                if text not in Path(path).read_text(errors="replace")
            ]
            if missing:
                return False, f"{pattern}: {text!r} not in {missing}"
        # What a file no longer says is a claim of its own — a lock that
        # converged, a region that dropped a clause — and it needs its own
        # spelling rather than a contorted positive one.
        if text := spec.get("excludes"):
            carrying = [
                path for path in found if text in Path(path).read_text(errors="replace")
            ]
            if carrying:
                return False, f"{pattern}: {text!r} still in {carrying}"
        return True, f"{pattern}: {[Path(path).name for path in found]}"

    def _git(self, spec: dict) -> tuple[bool, str]:
        where = Path(spec["git"].get("in", str(self.world.project)))
        detail = []
        if "worktrees" in spec["git"]:
            listing = [
                line
                for line in self.git(where, "worktree", "list").splitlines()
                if line.strip()
            ]
            detail.append(f"{len(listing)} worktrees")
            if len(listing) != spec["git"]["worktrees"]:
                return False, (
                    f"expected {spec['git']['worktrees']} worktrees, found "
                    f"{len(listing)}:\n        " + "\n        ".join(listing)
                )
        if pattern := spec["git"].get("branches"):
            branches = [
                line.strip()
                for line in self.git(
                    where, "branch", "--list", pattern, "--format=%(refname:short)"
                ).splitlines()
                if line.strip()
            ]
            detail.append(f"branches {branches}")
            if "count" in spec["git"] and len(branches) != spec["git"]["count"]:
                return (
                    False,
                    f"expected {spec['git']['count']} branches matching {pattern}, found {branches}",
                )
        if "dirty" in spec["git"]:
            dirty = bool(self.git(where, "status", "--porcelain").strip())
            detail.append("dirty" if dirty else "clean")
            if dirty != spec["git"]["dirty"]:
                return (
                    False,
                    f"{where}: expected {'dirty' if spec['git']['dirty'] else 'clean'}, it is not",
                )
        return True, ", ".join(detail) or "ok"

    def _agents(self, spec: dict) -> tuple[bool, str]:
        """Every agent UZE recorded for the world's roots, isolated or
        not. `count` is every agent ever recorded, `live` those no
        reconciliation has ended, `isolated` those holding a checkout of
        their own."""
        wanted = spec["agents"]
        agents = self.agents()
        shape = [
            f"{agent['id']}:{agent['harness']}"
            + ("@isolated" if agent.get("isolation") else "@root")
            + ("" if agent.get("ended_at_unix") is None else ":ended")
            for agent in agents
        ]
        if "count" in wanted and len(agents) != wanted["count"]:
            return (
                False,
                f"expected {wanted['count']} agents, found {len(agents)}: {shape}",
            )
        if "live" in wanted:
            live = [agent for agent in agents if agent.get("ended_at_unix") is None]
            if len(live) != wanted["live"]:
                return (
                    False,
                    f"expected {wanted['live']} live agents, found {len(live)}: {shape}",
                )
        if "isolated" in wanted:
            isolated = [agent for agent in agents if agent.get("isolation")]
            if len(isolated) != wanted["isolated"]:
                return (
                    False,
                    f"expected {wanted['isolated']} isolated agents, found {len(isolated)}: {shape}",
                )
        return True, ", ".join(shape) or "no agents"

    def _tasks(self, spec: dict) -> tuple[bool, str]:
        wanted = spec["tasks"]
        tasks = self.tasks()
        shape = [
            f"{task['id']}:{task['state']['state']}@{task.get('checkout')}"
            for task in tasks
        ]
        if "count" in wanted and len(tasks) != wanted["count"]:
            return (
                False,
                f"expected {wanted['count']} tasks, found {len(tasks)}: {shape}",
            )
        if "states" in wanted:
            states = sorted(task["state"]["state"] for task in tasks)
            if states != sorted(wanted["states"]):
                return (
                    False,
                    f"expected states {sorted(wanted['states'])}, found {states}: {shape}",
                )
        if "checkouts" in wanted:
            checkouts = {task.get("checkout") for task in tasks if task.get("checkout")}
            if len(checkouts) != wanted["checkouts"]:
                return (
                    False,
                    f"expected {wanted['checkouts']} distinct checkouts, found {sorted(checkouts)}",
                )
        # A slot is reused, so several tasks pass through one checkout; only
        # the one standing there may still name it. Two tasks naming the
        # same checkout is how an ended one came to be asked about the
        # new agent's branch — and renamed after it.
        if wanted.get("one_task_per_checkout"):
            holding = [task.get("checkout") for task in tasks if task.get("checkout")]
            shared = sorted({slot for slot in holding if holding.count(slot) > 1})
            if shared:
                return False, f"more than one task names {shared}: {shape}"
        # The recorded name, read out of the task store UZE writes — a
        # machine fact, like every other check here. What the *screen* says
        # about a name belongs to `src/ui`'s own tests.
        if "newest_branch" in wanted and (
            not tasks or tasks[-1].get("branch") != wanted["newest_branch"]
        ):
            found = tasks[-1].get("branch") if tasks else None
            return (
                False,
                f"newest task is on {found!r}, expected {wanted['newest_branch']!r}",
            )
        if "newest_label" in wanted and (
            not tasks or tasks[-1].get("label") != wanted["newest_label"]
        ):
            found = tasks[-1].get("label") if tasks else None
            return (
                False,
                f"newest task is labelled {found!r}, expected {wanted['newest_label']!r}",
            )
        if "newest_state" in wanted and (
            not tasks or tasks[-1]["state"]["state"] != wanted["newest_state"]
        ):
            return False, f"newest task is not {wanted['newest_state']!r}: {shape}"
        if "any_state" in wanted and not any(
            task["state"]["state"] == wanted["any_state"] for task in tasks
        ):
            return False, f"no task is {wanted['any_state']!r}: {shape}"
        # A checkout is named after the agent holding it, so a reused slot
        # was renamed to the newest task rather than lent under the name of
        # the one before.
        if wanted.get("newest_checkout_is_its_own") and (
            not tasks or tasks[-1].get("checkout") != tasks[-1]["id"]
        ):
            return False, (
                f"the newest task's checkout is not named after it: "
                f"{shape[-1] if shape else 'no tasks'}"
            )
        return True, f"{shape}"

    def _launcher(self, spec: dict) -> tuple[bool, str]:
        pattern = spec["launcher"]
        found = machine.launchers(pattern)
        if spec.get("exists") is False:
            return (not found), (
                f"{pattern}: {found} still placed" if found else f"{pattern}: absent"
            )
        if not found:
            return False, f"{pattern}: no launcher there"
        binary = Path(self.runner.binary)
        strays = [path for path in found if not machine.launches(path, binary)]
        if strays:
            return False, f"{pattern}: {strays} do not run {binary}"
        return True, f"{[Path(path).name for path in found]} run {binary.name}"

    def _tree(self, spec: dict) -> tuple[bool, str]:
        roots = spec["tree"] if isinstance(spec["tree"], list) else [spec["tree"]]
        now = snapshot_tree(roots, spec.get("except"))
        if remembered := spec.get("same_as"):
            before = self.runner.captures.get(remembered)
            if before is None:
                return False, f"no capture named {remembered!r}"
            gained = sorted(set(now) - set(before))
            lost = sorted(set(before) - set(now))
            changed = sorted(
                path for path in set(now) & set(before) if now[path] != before[path]
            )
            if gained or lost or changed:
                detail = []
                if gained:
                    detail.append(f"left behind: {gained}")
                if lost:
                    detail.append(f"removed that was there before: {lost}")
                if changed:
                    detail.append(f"changed: {changed}")
                return False, "; ".join(detail)
            return True, f"{len(now)} paths, identical to {remembered}"
        return True, f"{len(now)} paths"

    def _json(self, spec: dict) -> tuple[bool, str]:
        pattern = spec["json"]
        found = sorted(globlib.glob(pattern))
        if not found:
            return False, f"{pattern}: nothing there"
        values = []
        for path in found:
            try:
                document = json.loads(Path(path).read_text())
            except json.JSONDecodeError as error:
                return False, f"{path}: not JSON ({error})"
            values += resolve_json(document, spec.get("at", ""))
        # A path UZE recorded is spelled as the host spells it (`C:\\…` on
        # Windows); a journey's placeholders spell it with forward slashes.
        readable = [
            machine.spell_value(value) if isinstance(value, str) else json.dumps(value)
            for value in values
        ]
        where = f"{pattern} at {spec.get('at', '.')!r}"
        if "count" in spec and len(values) != spec["count"]:
            return (
                False,
                f"{where}: expected {spec['count']} values, found {len(values)}: {readable}",
            )
        if spec.get("exists") is True and not values:
            return False, f"{where}: nothing resolved"
        if spec.get("exists") is False and values:
            return False, f"{where}: resolved to {readable}"
        # Every resolved value, not the list as a whole: `at` usually walks a
        # `*`, and "each of these is true" is the question being asked. Pair
        # it with `count` when how many also matters.
        if "equals" in spec and any(value != spec["equals"] for value in readable):
            return False, f"{where}: not every value is {spec['equals']!r}: {readable}"
        for wanted in spec.get("includes") or []:
            if wanted not in readable:
                return False, f"{where}: {wanted!r} is missing from {readable}"
        return True, f"{where}: {readable}"

    def processes(self, spec: dict) -> list:
        """Every matching process this world owns, as `pid in cwd` strings.

        `cwd` narrows to where the process is standing, which is the whole
        question when what is being asked is "is somebody still in this
        checkout". Scoped to this world either way: a bare `pgrep` counts
        the developer's own shells and every other world's.
        """
        where = spec.get("cwd")
        if problem := machine.process_table_problem():
            die(problem)
        found = []
        for pid in machine.pids_matching(spec["matching"]):
            if not self.runner.owns(pid):
                continue
            if where:
                cwd = machine.process_cwd(pid)
                if cwd is None or where not in cwd:
                    continue
                found.append(f"{pid} in {cwd}")
            else:
                found.append(pid)
        return sorted(found)

    def _process(self, spec: dict) -> tuple[bool, str]:
        pattern = spec["process"]["matching"]
        found = self.processes(spec["process"])
        alive = bool(found)
        if "count" in spec["process"] and len(found) != spec["process"]["count"]:
            return (
                False,
                f"{pattern}: expected {spec['process']['count']}, found {found}",
            )
        # A count is only portable where one thing means one process, and a
        # shell is not that: a login shell forks a child on some hosts, so
        # one tab is one process here and two there. `same_as`/`more_than`
        # ask what such a journey actually means — did this gesture leave
        # the set alone, or add to it — which is true on any host.
        for verb in ("same_as", "more_than"):
            remembered = spec["process"].get(verb)
            if remembered is None:
                continue
            before = self.runner.captures.get(remembered)
            if before is None:
                return False, f"no capture named {remembered!r}"
            grew = set(found) > set(before)
            if verb == "same_as" and set(found) != set(before):
                return False, (
                    f"{pattern}: the set changed\n"
                    f"        was {sorted(before)}\n        now {found}"
                )
            if verb == "more_than" and not grew:
                return False, (
                    f"{pattern}: the set did not grow\n"
                    f"        was {sorted(before)}\n        now {found}"
                )
        if alive != spec["process"].get("alive", True):
            return (
                False,
                f"{pattern}: {'alive' if alive else 'not running'} in this world",
            )
        return True, f"{pattern}: {found if found else 'not running'}"

    def _cmd(self, spec: dict) -> tuple[bool, str]:
        result = machine.run_with_a_terminal(
            spec["cmd"]["run"],
            cwd=self.world.project,
            env=self.world.shell_env(),
        )
        if result.returncode != spec["cmd"].get("exit", 0):
            return False, (
                f"exit {result.returncode}, expected {spec['cmd'].get('exit', 0)}\n"
                f"        {result.stdout.strip()}{result.stderr.strip()}"
            )
        if text := spec["cmd"].get("stdout_contains"):
            if text not in result.stdout:
                return (
                    False,
                    f"stdout has no {text!r}:\n        {result.stdout.strip()}",
                )
        # A warning is not an answer, so it goes to stderr — and a claim
        # about what a command *told* the operator has to be able to read
        # the stream it was told on.
        if text := spec["cmd"].get("stderr_contains"):
            if text not in result.stderr:
                return (
                    False,
                    f"stderr has no {text!r}:\n        {result.stderr.strip()}",
                )
        # The absence of something is a claim too — that a generated
        # identifier never reached a remote, say — and it needs its own
        # spelling rather than a contorted positive one.
        if text := spec["cmd"].get("stdout_excludes"):
            if text in result.stdout:
                return (
                    False,
                    f"stdout carries {text!r} and should not:\n        {result.stdout.strip()}",
                )
        return True, spec["cmd"]["run"]

    def _capture(self, spec: dict) -> tuple[bool, str]:
        name = spec["capture"]["name"]
        if roots := spec["capture"].get("tree"):
            value = snapshot_tree(
                roots if isinstance(roots, list) else [roots],
                spec["capture"].get("except"),
            )
        elif pattern := spec["capture"].get("dirs"):
            value = sorted(
                Path(path).name for path in globlib.glob(pattern) if Path(path).is_dir()
            )
        elif processes := spec["capture"].get("processes"):
            value = self.processes(processes)
        elif spec["capture"].get("task_checkouts"):
            value = sorted(
                {task["checkout"] for task in self.tasks() if task.get("checkout")}
            )
        else:
            return False, f"capture {name!r} names nothing to remember"
        self.runner.captures[name] = value
        summary = value if isinstance(value, list) else sorted(value)
        if len(summary) > 6:
            summary = [*summary[:6], f"… {len(summary) - 6} more"]
        return True, f"{name} = {summary}"


# ── the spec ─────────────────────────────────────────────────────────────


def load(path: Path) -> dict:
    try:
        return yaml.safe_load(path.read_text())
    except Exception as error:  # noqa: BLE001 - reported as-is
        die(f"{path}: {error}")


# The platforms a journey can be declared unsupported on, as
# `machine.PLATFORM` names them.
PLATFORMS = ("linux", "macos", "windows")


def unsupported_here(spec: dict) -> str | None:
    """Why this journey cannot run on this platform, when it says so.

    A declaration in the journey, with its reason, rather than a skip
    decided here: a claim the suite stops proving somewhere has to be
    visible where the claim is written, and `journey list` prints it.
    """
    reason = (spec.get("unsupported") or {}).get(machine.PLATFORM)
    return " ".join(reason.split()) if reason else None


def validate(spec: dict, path: Path | None = None) -> list[str]:
    problems = []
    if not spec.get("journey"):
        problems.append("the journey has no name")
    unsupported = spec.get("unsupported") or {}
    if not isinstance(unsupported, dict):
        problems.append("`unsupported` maps a platform to the reason it cannot run")
    else:
        for platform, reason in unsupported.items():
            if platform not in PLATFORMS:
                problems.append(
                    f"`unsupported` names {platform!r}, which is not one of {PLATFORMS}"
                )
            if not isinstance(reason, str) or not reason.strip():
                problems.append(
                    f"`unsupported` gives {platform!r} no reason — say why it cannot run"
                )
    # A journey may name the user-facing page whose claim it backs. This
    # catches structural drift — a page that lost its proof, a proof that
    # points nowhere — and tells whoever changes the flow which page to
    # re-read. It cannot tell you the prose went wrong; nothing can.
    #
    # Only checkable from inside the repository: the container mounts
    # `journeys/` alone, so the pages are not there to look at. Reported as
    # skipped rather than passed, and CI runs `validate` on the runner —
    # where the repository is — before running anything in the container.
    proves = spec.get("proves") or []
    if in_repository():
        for page in [proves] if isinstance(proves, str) else proves:
            if not (REPO / page).exists():
                problems.append(f"`proves` names {page!r}, which does not exist")
    for index, scene in enumerate(spec.get("scenes", []), 1):
        where = scene.get("scene", f"scene {index}")
        for step in scene.get("when", []):
            action = next((name for name in GESTURES if name in step), None)
            if action is None:
                problems.append(f"{where}: a step performs nothing: {step!r}")
                continue
            if action in AIMED and "expect" not in step:
                problems.append(
                    f"{where}: {action} {step[action]!r} states no `expect` — a gesture "
                    "must say what proves it landed"
                )
            # A gate is a pattern, and one that cannot compile is found here
            # rather than as a crash mid-run, one gesture into the journey.
            gates = ["expect"] + (["until"] if step.get("wait") == "screen" else [])
            if step.get("wait") == "agents" and not isinstance(step.get("agents"), dict):
                problems.append(
                    f"{where}: `wait: agents` states no `agents:` — what it waits "
                    "for, as the `agents` check states it"
                )
            for key in gates:
                pattern = step.get(key)
                if not isinstance(pattern, str):
                    continue
                try:
                    re.compile(pattern)
                except re.error as error:
                    problems.append(
                        f"{where}: `{key}` {pattern!r} is not a pattern ({error}) — "
                        "escape what it means literally"
                    )
        for check in scene.get("then", []):
            if not any(name in check for name in VERBS):
                problems.append(f"{where}: a check names no verb: {check!r}")
    if not spec.get("scenes"):
        problems.append("the journey has no scenes")
    return problems


# ── commands ─────────────────────────────────────────────────────────────


def binary_path() -> Path:
    """The binary under test. `JOURNEY_UZE` names it directly, which is how
    a container runs against a binary the host's cargo cache already built."""
    if named := os.environ.get("JOURNEY_UZE"):
        if not Path(named).exists():
            die(f"JOURNEY_UZE names {named}, which does not exist")
        return Path(named)
    for candidate in (
        REPO / "target" / "debug" / f"uze{machine.EXECUTABLE_SUFFIX}",
        REPO / "target" / "release" / f"uze{machine.EXECUTABLE_SUFFIX}",
    ):
        if candidate.exists():
            return candidate
    die("no uze binary: run `cargo build --bin uze` first")


def command_list(args) -> int:
    """The index, read from the journeys themselves. A hand-maintained table
    of what a suite proves is the same trap as a hand-copied test matrix: it
    is right on the day it is written."""
    chapter = None
    for path in specs_of(args):
        spec = load(path)
        where = path.parent.name
        if where != chapter:
            chapter = where
            print(f"\n{BOLD}{chapter}{OFF}")
        tags = " ".join(f"{DIM}#{tag}{OFF}" for tag in spec.get("tags") or [])
        scenes = len(spec.get("scenes") or [])
        print(f"  {GREEN}{path.name}{OFF}  {tags}")
        print(f"      {spec.get('journey', '(unnamed)')}")
        checks = sum(len(scene.get("then", [])) for scene in spec.get("scenes") or [])
        print(f"      {DIM}{scenes} scenes, {checks} checks{OFF}")
        proves = spec.get("proves") or []
        for page in [proves] if isinstance(proves, str) else proves:
            print(f"      {DIM}proves {page}{OFF}")
        for platform in spec.get("unsupported") or {}:
            print(f"      {YELLOW}unsupported on {platform}{OFF}")
    print()
    return 0


def command_validate(args) -> int:
    failed = 0
    for path in specs_of(args):
        spec = load(path)
        problems = validate(spec, path)
        for problem in problems:
            print(f"{RED}✕{OFF} {path.name}: {problem}")
        if problems:
            failed += 1
        else:
            say(f"{spec['journey']}: {len(spec['scenes'])} scenes, valid")
    if not in_repository():
        print(
            f"{YELLOW}!{OFF} `proves` links were not checked: the repository is not "
            "reachable from here (the container mounts journeys/ alone)"
        )
    return 1 if failed else 0


def command_seed(args) -> World:
    spec = load(Path(args.spec))
    world = build_world(spec, Path(args.spec).stem, binary_path(), keep=args.keep)
    say(f"world at {world.root}")
    return world


def command_probe(args) -> int:
    spec = load(Path(args.spec))
    world = build_world(spec, Path(args.spec).stem, binary_path(), keep=args.keep)
    runner = Runner(world=world, binary=binary_path())
    runner._open(
        {
            "open": f"{{repo}}/target/debug/uze{machine.EXECUTABLE_SUFFIX}",
            "cols": 150,
            "rows": 40,
        }
    )
    say(f"world at {world.root}")
    for hint in runner.screen.terminal.attach_hints():
        say(hint)
    return 0


def in_repository() -> bool:
    """Whether the checkout this runner belongs to is reachable.

    False inside the journey container, which mounts `journeys/` and the
    binary under test and nothing else — so anything that reads the
    repository has to say it is skipping rather than quietly pass.
    """
    return (REPO / "Cargo.toml").is_file() and (REPO / "web").is_dir()


def shard_of(text: str) -> tuple[int, int]:
    """`I/N`, one-based. Slices interleave rather than cut the sorted list in
    blocks: the slow journeys sit together in the later chapters, and a block
    would hand one slice all of them."""
    index, _, count = text.partition("/")
    try:
        shard = (int(index), int(count))
    except ValueError:
        raise argparse.ArgumentTypeError(f"{text!r} is not I/N") from None
    if not 1 <= shard[0] <= shard[1]:
        raise argparse.ArgumentTypeError(f"{text!r}: I must be between 1 and N")
    return shard


def specs_of(args) -> list[Path]:
    """One spec, or every spec in a directory that carries `--tag`. The tag
    is how a gate runs the fast journeys on a pull request and everything on
    a nightly, without a second list to keep in step with this one."""
    target = Path(args.spec)
    if target.is_file():
        return [target]
    # Recursive and sorted: chapters are directories, and the numeric prefix
    # is what puts a reader at the start of the story rather than in the
    # middle of it. Nothing at run time depends on the order — every journey
    # builds its own world — so the numbers are for people.
    found = sorted(target.rglob("*.yml")) + sorted(target.rglob("*.yaml"))
    if tag := getattr(args, "tag", None):
        found = [spec for spec in found if tag in (load(spec).get("tags") or [])]
    if shard := getattr(args, "shard", None):
        found = found[shard[0] - 1 :: shard[1]]
    if not found:
        die(
            f"{target}: no journey to run"
            + (f" tagged {args.tag!r}" if getattr(args, "tag", None) else "")
        )
    return found


def command_run_all(args) -> int:
    specs = specs_of(args)
    if len(specs) == 1:
        return run_one(args, specs[0])
    failed = []
    for spec in specs:
        if run_one(args, spec) != 0:
            failed.append(spec.name)
    print()
    if failed:
        print(
            f"{RED}{len(failed)} of {len(specs)} journeys failed{OFF}: {', '.join(failed)}"
        )
        return 1
    unsupported = sum(1 for spec in specs if unsupported_here(load(spec)))
    if unsupported:
        say(
            f"{len(specs) - unsupported} journeys held, "
            f"{unsupported} unsupported on {machine.PLATFORM}"
        )
    else:
        say(f"{len(specs)} journeys held")
    return 0


def run_one(args, path: Path) -> int:
    spec = load(path)
    if problems := validate(spec, path):
        for problem in problems:
            print(f"{RED}✕{OFF} {problem}")
        return 1
    if reason := unsupported_here(spec):
        print(f"\n{BOLD}{spec['journey']}{OFF}")
        print(f"{YELLOW}−{OFF} unsupported on {machine.PLATFORM}: {reason}")
        return 0

    world = build_world(spec, path.stem, binary_path(), keep=args.keep)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    evidence = EVIDENCE / f"{path.stem}-{stamp}"
    try:
        evidence.mkdir(parents=True, exist_ok=True)
    except OSError as error:
        # A traceback is poor evidence from a tool whose whole argument is
        # that a failure should tell you what to do. In a container this
        # means the mounted directory belongs to another user: run as the
        # one who owns it (`--user "$(id -u):$(id -g)"`).
        die(
            f"cannot write evidence to {evidence}: {error}\n"
            f"  the evidence directory is {EVIDENCE}; if this is a container, its mount is "
            f'owned by whoever created it — pass --user "$(id -u):$(id -g)" so the run '
            f"writes as that user."
        )
    cast = None
    if args.record:
        if shutil.which("asciinema"):
            cast = evidence / "take.cast"
        else:
            print(f"{YELLOW}!{OFF} asciinema is not installed; running without a cast")

    runner = Runner(world=world, binary=binary_path(), cast=cast, title=spec["journey"])
    checker = Checker(runner)
    transcript: list[str] = []

    def log(line: str = "") -> None:
        print(line)
        transcript.append(re.sub(r"\033\[[0-9;]*m", "", line))

    record = {
        "journey": spec["journey"],
        "spec": str(path),
        "world": str(world.root),
        "binary": str(binary_path()),
        "uze_version": subprocess.run(
            [str(binary_path()), "--version"], capture_output=True, text=True
        ).stdout.strip(),
        "started_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
        "scenes": [],
    }
    # Monotonic, not wall clock: a duration must not be able to come out
    # negative because the host adjusted its time mid-run, which is exactly
    # what a container on a suspended laptop does. Wall clock stays for the
    # timestamps, where it is the right answer.
    began = time.monotonic()

    log(f"\n{BOLD}{spec['journey']}{OFF}")
    log(f"{DIM}world {world.root}{OFF}\n")
    failures = 0
    try:
        for index, scene in enumerate(spec["scenes"], 1):
            name = scene.get("scene", f"scene {index}")
            entry = {"scene": name, "gestures": [], "checks": []}
            record["scenes"].append(entry)
            log(f"{BOLD}▪ {name}{OFF}")
            try:
                for step in scene.get("when", []):
                    at = time.monotonic()
                    runner.perform(step)
                    entry["gestures"].append(
                        {
                            "did": Runner.label(step),
                            "seconds": round(time.monotonic() - at, 2),
                            "gate": step.get("expect") or step.get("until"),
                        }
                    )
                    log(f"  {DIM}·{OFF} {Runner.label(step)}")
            except Failed as error:
                failures += 1
                entry["gestures"].append(
                    {"did": Runner.label(step), "failed": str(error)}
                )
                log(f"  {RED}✕ {error}{OFF}")
                # The frame is captured before leaving: a gesture that did
                # not land is exactly when the screen is worth keeping.
                entry["screen"] = capture_frame(runner, evidence, index)
                # And printed, because the log is the evidence of last
                # resort. An artifact can fail to upload, a container's
                # mount can go nowhere, and the world is a temp directory
                # the next run deletes — but whoever is reading a red job
                # always has the log.
                for line in failure_context(runner):
                    log(f"  {DIM}│{OFF} {line}")
                break
            for check in scene.get("then", []):
                ok, detail = checker.check(check)
                verb = next((name for name in VERBS if name in check), "?")
                entry["checks"].append(
                    {
                        "about": check.get("about") or detail,
                        "verb": verb,
                        "asked": {
                            key: value for key, value in check.items() if key != "about"
                        },
                        "read": detail,
                        "held": ok,
                    }
                )
                mark = f"{GREEN}✓{OFF}" if ok else f"{RED}✕{OFF}"
                log(f"  {mark} {check.get('about') or detail}")
                log(
                    f"        {DIM}{detail}{OFF}"
                    if ok
                    else f"        {RED}{detail}{OFF}"
                )
                failures += 0 if ok else 1
            entry["screen"] = capture_frame(runner, evidence, index)
            if failures:
                break
            log()
    except Exception as error:
        # Anything but `Failed` is the runner breaking, not the product: it
        # still has to reach the verdict as a failure. Left to propagate
        # through `finally` alone, a gesture that crashed recorded `held`.
        failures += 1
        log(f"  {RED}✕ the runner failed: {error!r}{OFF}")
        raise
    finally:
        record["ended_at"] = time.strftime("%Y-%m-%dT%H:%M:%S")
        record["seconds"] = round(time.monotonic() - began, 1)
        record["verdict"] = "failed" if failures else "held"
        record["counts"] = {
            "scenes": len(record["scenes"]),
            "gestures": sum(len(scene["gestures"]) for scene in record["scenes"]),
            "checks": sum(len(scene["checks"]) for scene in record["scenes"]),
            "failed": failures,
        }
        write_evidence(runner, evidence, record, transcript)
        if runner.screen and not args.keep_session:
            runner.close_app()
        if not args.keep_session:
            stop_world_servers(world)

    log()
    if failures:
        log(f"{RED}{failures} failed{OFF} — evidence in {evidence}")
        return 1
    log(f"{GREEN}▸{OFF} {spec['journey']}: every scene held")
    log(
        f"{DIM}  {record['counts']['checks']} checks read the machine · "
        f"{record['seconds']}s · evidence in {evidence}{OFF}"
    )
    return 0


def failure_context(runner: Runner) -> list[str]:
    """The smallest thing worth printing into a failing job's log: the frame
    the gesture failed on, and what the machine looked like underneath it."""
    lines = ["── the screen ──"]
    if runner.screen is not None:
        frame = [row.rstrip() for row in runner.screen.pane().splitlines()]
        while frame and not frame[-1]:
            frame.pop()
        lines += frame or ["(nothing — the session is gone; the app exited)"]
    else:
        lines.append("(no session)")
    tasks = sorted(
        (runner.world.uze_home / "state" / "projects").glob("*/tasks.json"),
    )
    recorded = []
    for store in tasks:
        try:
            recorded += json.loads(store.read_text()).get("tasks", [])
        except (OSError, json.JSONDecodeError):
            continue
    lines.append("── what the machine recorded ──")
    lines += [
        f"{task['id']} {task['state']['state']} checkout={task.get('checkout')}"
        for task in recorded
    ] or ["(no tasks recorded)"]
    return lines


def capture_frame(runner: Runner, evidence: Path, index: int) -> str | None:
    """The settled frame each scene ended on — written whether it held or
    not, because a passing run is the baseline the next failure is read
    against."""
    if not runner.screen:
        return None
    name = f"screen-{index}.txt"
    (evidence / name).write_text(runner.screen.pane())
    return name


def write_evidence(
    runner: Runner, evidence: Path, record: dict, transcript: list[str]
) -> None:
    """What the run can be audited from once it is over: the verdict with
    what every check actually read, the transcript, the world's tree, and
    the processes it was holding."""
    (evidence / "verdict.json").write_text(json.dumps(record, indent=2) + "\n")
    (evidence / "run.log").write_text("\n".join(transcript) + "\n")
    world = runner.world
    (evidence / "world.txt").write_text(
        machine.list_tree([world.project, world.uze_home], 4)
    )
    # The small state documents themselves, not only their paths. These are
    # what a check reads, so a failure is undiagnosable without them — and
    # the world is a temp directory that the next run deletes, so "look at
    # the machine" is not available to whoever reads this afterwards.
    state = evidence / "state"
    for source in [
        *sorted((world.uze_home / "state" / "projects").glob("*/tasks.json")),
        *sorted((world.uze_home / "state" / "projects").glob("*/project.json")),
        world.uze_home / "cache" / "harnesses.json",
        world.uze_home / "state" / "attachments.json",
        world.uze_home / "state" / "marketplaces.json",
        world.project / "agents.yaml",
        world.project / "AGENTS.md",
    ]:
        if source.is_file() and source.stat().st_size < 256 * 1024:
            state.mkdir(exist_ok=True)
            (state / source.name).write_text(source.read_text(errors="replace"))
    processes = []
    for line in machine.process_listing():
        number = line.split(" ", 1)[0]
        environ = machine.process_environ(number)
        if environ and f"HOME={world.home}".encode() in environ:
            processes.append(f"{line}\n    cwd {machine.process_cwd(number) or '?'}")
    (evidence / "processes.txt").write_text("\n".join(processes) + "\n")


def stop_world_servers(world: World) -> None:
    """Stops every process this world started. The terminal server is a
    daemon by design — it outlives the client so a pane survives a client
    leaving — so nothing else would ever stop it."""
    # Ask before telling: the server exits cleanly on its own command, and a
    # process that exits cleanly runs the handlers a signalled one never
    # does. SIGTERM below stays as the fallback for a server that will not.
    subprocess.run(
        [str(binary_path()), "workspace", "stop"],
        cwd=world.project,
        env=world.shell_env(),
        capture_output=True,
    )
    stopped = []
    for pid in machine.pids_matching("uze"):
        environ = machine.process_environ(pid)
        if not environ or f"HOME={world.home}".encode() not in environ:
            continue
        if machine.terminate(int(pid)):
            stopped.append(int(pid))
    # Waited on, not fired and forgotten: the endpoint is named after the
    # world's UZE_HOME, so a server still shutting down when the next run
    # starts is a live socket the next client connects to and then watches
    # die — which shows up as a tab whose pane never paints.
    deadline = time.monotonic() + 10
    while stopped and time.monotonic() < deadline:
        stopped = [pid for pid in stopped if machine.process_alive(pid)]
        if stopped:
            time.sleep(0.2)
    for pid in stopped:
        machine.kill(pid)


def main() -> int:
    parser = argparse.ArgumentParser(prog="journey")
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("list", "validate", "seed", "probe", "run"):
        child = sub.add_parser(name)
        child.add_argument("spec")
        child.add_argument(
            "--keep", action="store_true", help="reuse the existing world"
        )
        child.add_argument("--keep-session", action="store_true", help="leave tmux up")
        child.add_argument(
            "--record",
            action="store_true",
            help="also record an asciinema cast of the run",
        )
        child.add_argument(
            "--tag", help="when SPEC is a directory, only journeys with this tag"
        )
        child.add_argument(
            "--shard",
            type=shard_of,
            metavar="I/N",
            help="when SPEC is a directory, only the I-th of N interleaved slices",
        )
    args = parser.parse_args()
    if args.command == "list":
        return command_list(args)
    if args.command == "validate":
        return command_validate(args)
    if args.command == "seed":
        command_seed(args)
        return 0
    if args.command == "probe":
        return command_probe(args)
    return command_run_all(args)


if __name__ == "__main__":
    machine.prepare_interpreter()
    for tool in machine.REQUIRED_TOOLS:
        if not shutil.which(tool):
            die(f"{tool} is required")
    for missing in machine.missing_tools():
        die(f"{missing} is required")
    raise SystemExit(main())
