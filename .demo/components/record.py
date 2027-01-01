#!/usr/bin/env python3
"""Records the component catalog's GIFs, every one from the real workspace.

    python3 .demo/components/record.py              every GIF
    python3 .demo/components/record.py button form  only these

Writes `docs/extensions/components/media/<scene>.gif`, one per scene of
`TAKES`. Run it again after a change to `extensions/` or to how the
workspace draws: a GIF is never edited by hand.

The other demos are one `tui-record` spec to one video. Here some forty short
ones share a few takes, one machine and one agent to each, and every scene opens
the workspace anew on it. The choices, drawers and scrolling of a surface live
in the client, so a scene starts from the same state whichever ran before it.
What leads up to a scene is painted at once in its first frame, and nothing is
dropped from within it. The look is `.demo/_shared/video.yml`'s.

The `links` take allows an extension its site, which uze takes from a person
alone: record it from a terminal of your own, never from an agent's.

Needs tmux, asciinema 2 and agg, the release build
(`cargo build --release --bin uze`), the harness stand-ins
(`cargo build --features dev-servers --bin uze-fake-harness`) and the Nerd
Font `video.yml` names.
"""

from __future__ import annotations

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MEDIA = REPO / "docs/extensions/components/media"
UZE = REPO / "target/release/uze"
STANDIN = REPO / "target/debug/uze-fake-harness"
FONTS = Path("~/.cache/nerd-fonts/v3.5.1/FiraCode").expanduser()
FONT = "FiraCode Nerd Font Mono,DejaVu Sans Mono"
# The ground `uze` paints: another shows as a border around the frame.
THEME = (
    "0a0c0d,e2e4e6,"
    "15181a,e06c75,98c379,e5c07b,61afef,c678dd,56b6c2,abb2bf,"
    "4b5263,f07178,b5e890,f0d399,7cc4ff,d7a3ea,7fdbd4,f2f4f6"
)
# How long a GIF rests on its last frame before it starts again.
REST = 2


class Missed(Exception):
    """A gesture that did not land: what follows would record a wrong screen."""


class Screen:
    """The recorded terminal: what it shows now, and the gestures sent to it."""

    def __init__(self, server: str) -> None:
        # A tmux server of the recording's own, without the person's settings.
        self.tmux = ["tmux", "-L", server, "-f", "/dev/null"]

    def text(self) -> str:
        return subprocess.run(
            [*self.tmux, "capture-pane", "-p"], capture_output=True, text=True
        ).stdout

    def send(self, *keys: str) -> None:
        subprocess.run([*self.tmux, "send-keys", *keys], check=True)

    def expect(self, pattern: str, seconds: float = 15) -> None:
        deadline = time.monotonic() + seconds
        while not re.search(pattern, self.text()):
            if time.monotonic() > deadline:
                raise Missed(f"never showed {pattern!r}:\n{self.text()}")
            time.sleep(0.1)

    def find(self, text: str, nth: int = 0, left: int = 0) -> tuple[int, int]:
        hits = [
            (row, column + 1)
            for row, line in enumerate(self.text().splitlines(), 1)
            for column in (m.start() for m in re.finditer(re.escape(text), line))
            if column >= left
        ]
        if not hits or nth >= len(hits):
            raise Missed(f"{text!r} is not on screen:\n{self.text()}")
        return hits[nth]

    def mouse(self, row: int, column: int, button: int = 0) -> None:
        self.send("-l", f"\033[<{button};{column};{row}M")
        if button < 32:
            time.sleep(0.07)
            self.send("-l", f"\033[<{button};{column};{row}m")

    def click(self, text: str, nth: int = 0, left: int = 0) -> None:
        row, column = self.find(text, nth, left)
        # The pointer arrives before it presses, as a hand's does.
        self.mouse(row, column + 1, 35)
        time.sleep(0.35)
        self.mouse(row, column + 1)

    def rest_pointer(self) -> None:
        self.mouse(1, 1, 35)

    def wheel(self, down: int) -> None:
        rows = self.text().splitlines()
        for _ in range(abs(down)):
            self.send(
                "-l", f"\033[<{65 if down > 0 else 64};{60};{len(rows) // 2 + 1}M"
            )
            time.sleep(0.09)

    def type(self, text: str) -> None:
        for character in text:
            self.send("-l", character)
            time.sleep(0.12)


@dataclass
class Scene:
    """One GIF: how its screen is reached, off camera, and what it shows."""

    name: str
    reach: Callable[[Screen], None]
    perform: Callable[[Screen], None]


def still(_: Screen) -> None:
    """A component that does not move: its GIF is one frame."""


def watch(seconds: float) -> Callable[[Screen], None]:
    return lambda _: time.sleep(seconds)


def tab(door: str, label: str, shows: str) -> Callable[[Screen], None]:
    """The screen behind `door`, on the tab `label`."""

    def reach(screen: Screen) -> None:
        open_door(screen, door)
        screen.click(label)
        screen.expect(shows)
        screen.rest_pointer()

    return reach


def open_door(screen: Screen, door: str) -> None:
    press_door(screen, door)
    screen.expect(rf"(?m)(^|│) *{door.capitalize()}\b")


def press_door(screen: Screen, door: str) -> None:
    rows = screen.text().rstrip("\n").splitlines()
    at = re.search(rf"(?<!\w){re.escape(door)}(?!\w)", rows[-1])
    if not at:
        raise Missed(f"no door {door!r} in the bar: {rows[-1]}")
    screen.mouse(len(rows), at.start() + 2)


def scrolled(door: str, rows: int, shows: str) -> Callable[[Screen], None]:
    def reach(screen: Screen) -> None:
        open_door(screen, door)
        screen.wheel(rows)
        screen.expect(shows)
        screen.rest_pointer()

    return reach


def press_deploy(screen: Screen) -> None:
    for key in ("Down", "Down", "Right", "Right"):
        screen.send(key)
        time.sleep(0.5)
    time.sleep(0.5)
    screen.send("Enter")
    screen.expect(r"Deploy billing\?")
    time.sleep(1)
    screen.send("Right")
    time.sleep(0.8)
    screen.send("Enter")
    screen.expect("The press arrived")
    time.sleep(1.2)


def flip_toggle(screen: Screen) -> None:
    screen.send("Right")
    time.sleep(0.8)
    for _ in range(2):
        screen.send("Space")
        time.sleep(1.2)


def choose(screen: Screen) -> None:
    for choice in ("Regions", "Names"):
        screen.click(choice)
        time.sleep(1.2)


def filter_rows(screen: Screen) -> None:
    screen.click("a name or a region")
    time.sleep(0.5)
    screen.type("eu-")
    time.sleep(1.4)


def send_form(screen: Screen) -> None:
    screen.click("a name")
    time.sleep(0.4)
    screen.type("Grace")
    time.sleep(0.4)
    screen.click("Writer")
    time.sleep(0.6)
    screen.click("invite")
    screen.expect(r"Invite Grace as writer\?")
    time.sleep(1.6)


def press_row(screen: Screen) -> None:
    # A docked drawer has the keys once it is pressed.
    screen.click("newest first")
    time.sleep(0.5)
    for _ in range(3):
        screen.send("Down")
        time.sleep(0.4)
    screen.send("Enter")
    screen.expect("The press arrived")
    time.sleep(1.4)


def switch_tabs(screen: Screen) -> None:
    for label in ("notes", "runs"):
        screen.click(label)
        time.sleep(1.2)


def scroll_under_head(screen: Screen) -> None:
    screen.wheel(14)
    time.sleep(0.8)
    screen.wheel(-14)
    time.sleep(0.4)


def press_day(screen: Screen) -> None:
    row, column = screen.find("■ ■ ■ ■ ■ ■")
    screen.mouse(row + 2, column + 20, 35)
    time.sleep(0.8)
    screen.mouse(row + 2, column + 20)
    screen.expect("The press arrived")
    time.sleep(1.2)


COMPONENTS = [
    Scene("stack", tab("layout", "stack", "Make it pass"), still),
    Scene("row", tab("layout", "row", "limiter"), still),
    Scene("box", tab("layout", "box", "framed"), still),
    Scene("grid", tab("layout", "grid", "ap-south"), still),
    Scene("text", tab("text", "text", "What the eye"), still),
    Scene("icon", tab("text", "icon", "git-branch"), still),
    Scene("badge", tab("text", "badge", "in review"), still),
    Scene("kbd", tab("text", "kbd", "asks again"), still),
    Scene("markdown", scrolled("blocks", 0, "Retry policy"), still),
    Scene("code", scrolled("blocks", 20, "fn backoff"), still),
    Scene("details", scrolled("structure", 0, "Resets in"), still),
    Scene("tabs", tab("runs", "runs", "run 120"), switch_tabs),
    Scene("table", tab("runs", "runs", "run 120"), press_row),
    Scene("list", tab("runs", "notes", "Note 1"), scroll_under_head),
    Scene("sticky", tab("runs", "runs", "run 120"), scroll_under_head),
    Scene("stat", scrolled("measures", 0, "Spent today"), still),
    Scene("gauge", scrolled("measures", 5, "Haiku"), still),
    Scene("chart", scrolled("measures", 30, "last hour"), still),
    Scene("progress", tab("status", "progress", "█"), still),
    Scene("pips", tab("status", "pips", "Reviews"), still),
    Scene("marks", tab("status", "marks", "Last builds"), still),
    Scene("activity", tab("status", "activity", "Building"), watch(2)),
    Scene("elapsed", tab("status", "elapsed", "Release in"), watch(3.2)),
    Scene("digits", tab("status", "digits", "██"), still),
    Scene("log", tab("status", "log", "FAILED"), still),
    Scene("button", tab("input", "button", "mailer"), press_deploy),
    Scene("toggle", tab("input", "toggle", "regions"), flip_toggle),
    Scene("select", tab("input", "select", "Names"), choose),
    Scene("field", tab("input", "field", "Filter"), filter_rows),
    Scene("form", tab("input", "form", "Access"), send_form),
    Scene("cells", tab("media", "cells", "■"), press_day),
    Scene("image", tab("media", "image", "▀"), still),
    Scene("sprite", tab("media", "sprite", "working"), watch(2)),
    Scene("each", tab("data", "each", "in Payments"), still),
    Scene("when", tab("data", "when", "index offline"), still),
    Scene("lookup", tab("data", "lookup", "degraded"), still),
    Scene("preference", tab("data", "preference", "On call"), still),
]


def open_card(screen: Screen) -> None:
    screen.click("3 ahead", nth=-1)
    screen.expect("As tall as this text")
    time.sleep(2)


def open_bottom(screen: Screen) -> None:
    open_door(screen, "bottom")
    time.sleep(2)


def open_header(screen: Screen) -> None:
    """The drawer with a title and controls at its end, wide enough for all."""
    press_door(screen, "headed")
    screen.expect("Checks")
    widen(screen, 16)
    screen.expect("Checks before merging +3 ahead")
    screen.rest_pointer()


def edge(screen: Screen) -> tuple[int, int]:
    """A cell of the edge the drawer on the right is sized by."""
    row, column = screen.find("build", nth=-1)
    line = screen.text().splitlines()[row - 1]
    return row + 5, line.rindex("│", 0, column - 1) + 1


def widen(screen: Screen, by: int) -> None:
    """Drags the drawer's edge `by` columns out, a column at a time."""
    row, column = edge(screen)
    screen.mouse(row, column, 35)
    time.sleep(0.35)
    screen.send("-l", f"\033[<0;{column};{row}M")
    step = 1 if by > 0 else -1
    for moved in range(0, by + step, step):
        screen.mouse(row, column - moved, 32)
        time.sleep(0.12)
    screen.send("-l", f"\033[<0;{column - by};{row}m")


def use_header(screen: Screen) -> None:
    screen.click("branch", nth=-1)
    time.sleep(1.2)
    screen.click("checks", nth=-1)
    time.sleep(1)
    screen.click("open", nth=-1)
    screen.expect("A card over the frame")
    time.sleep(1.4)


def narrow_header(screen: Screen) -> None:
    time.sleep(0.8)
    widen(screen, -16)
    time.sleep(1.2)


def headed_by(door: str, shows: str) -> Callable[[Screen], None]:
    def reach(screen: Screen) -> None:
        press_door(screen, door)
        screen.expect(shows)
        screen.rest_pointer()

    return reach


def switch_header(screen: Screen) -> None:
    for label in ("branch", "checks"):
        screen.click(label, nth=-1)
        time.sleep(1.2)


def open_overlay(screen: Screen) -> None:
    screen.click("open the overlay")
    screen.expect("A card over the frame")
    time.sleep(1.6)
    screen.send("Escape")
    time.sleep(1)


def nothing_open(screen: Screen) -> None:
    screen.expect("3 commits ahead")
    screen.rest_pointer()


SURFACES = [
    Scene("surface-drawer", nothing_open, open_card),
    Scene("surface-drawer-bottom", nothing_open, open_bottom),
    Scene("surface-overlay", nothing_open, open_overlay),
]


def press_link(screen: Screen) -> None:
    row, column = screen.find("Agents", nth=-1)
    screen.mouse(row, column + 1, 35)
    time.sleep(1.8)
    screen.mouse(row, column + 1)
    screen.expect("opening in your browser")
    time.sleep(2.2)


def press_read(screen: Screen) -> None:
    row, column = screen.find("read", nth=-1)
    screen.mouse(row, column + 1, 35)
    time.sleep(1.8)
    screen.mouse(row, column + 1)
    screen.expect("opening in your browser")
    time.sleep(2.2)


LINKS = [
    Scene("link", headed_by("links", "Press a name"), press_link),
    Scene("open-url", headed_by("links", "Press a name"), press_read),
]

# Docked on the right, which takes more columns than the sidebar leaves.
HEADERS = [
    Scene("surface-header", open_header, use_header),
    Scene("surface-header-narrow", open_header, narrow_header),
    Scene("surface-header-tabs", headed_by("switched", "checks · branch"), switch_header),
    Scene("surface-header-none", headed_by("bare", "The first row"), still),
]


@dataclass
class Take:
    """Scenes that share one workspace and one terminal size."""

    name: str
    columns: int
    rows: int
    focused: bool  # the layout without the sidebar
    # The one of the extensions installed: with more than one, the bar has
    # no room for every door's name at the width a GIF is read at.
    extension: str
    scenes: list[Scene]
    asks: bool = False  # whether it is allowed something before it is filmed


TAKES = [
    Take("components", 92, 20, focused=True, extension="showcase", scenes=COMPONENTS),
    Take("surfaces", 110, 30, focused=False, extension="surfaces", scenes=SURFACES),
    Take("headers", 110, 20, focused=True, extension="surfaces", scenes=HEADERS),
    Take("links", 110, 20, focused=True, extension="links", scenes=LINKS, asks=True),
]


class World:
    """A machine of the recording's own: HOME, UZE_HOME and PATH, and the
    checkout's extension recommended by its project, from a marketplace staged
    there, so what is filmed is the source as it stands."""

    def __init__(self) -> None:
        # Out of HOME and of the temporary directory: one names the person
        # recording, and an extension takes nothing in the other for a checkout.
        self.root = Path(tempfile.mkdtemp(prefix="uze-showcase-", dir="/var/tmp"))
        self.home = self.root / "home"
        self.project = self.root / "demo"
        self.env: dict[str, str] = {}

    def build(self, take: Take) -> None:
        for made in (self.home, self.project, self.root / "bin", self.root / "run"):
            made.mkdir()
        (self.root / "run").chmod(0o700)
        shell = self.root / "bin/shell"
        shell.write_text("#!/bin/sh\nPS1='$ ' exec /bin/sh\n")
        shell.chmod(0o755)
        self.env = {
            "HOME": str(self.home),
            "PATH": f"{self.root}/bin:/usr/local/bin:/usr/bin:/bin",
            "SHELL": str(shell),
            "XDG_RUNTIME_DIR": str(self.root / "run"),
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
            "LANG": "C.UTF-8",
            "TZ": "UTC",
            # One that opens nothing: what is pressed here is filmed, and no
            # page opens on the desktop of whoever records.
            "BROWSER": str(self.root / "bin/journey-browser"),
        }
        (self.home / ".gitconfig").write_text(
            "[user]\n\tname = Ada\n\temail = ada@example.invalid\n"
            "[init]\n\tdefaultBranch = main\n"
        )
        (self.project / "README.md").write_text("# demo\n")
        for command in ("init -q", "add README.md", "commit -qm 'docs: begin'"):
            self.run(["git", *shlex.split(command)])
        market = self.root / "market"
        shutil.copytree(REPO / "extensions" / take.extension, market / take.extension)
        # A countdown to the committed date reads in years.
        for sample in market.rglob("fixtures/sample.json"):
            data = json.loads(sample.read_text(encoding="utf-8"))
            data["release"] = f"{datetime.now(UTC) + timedelta(hours=1):%Y-%m-%dT%H:%M:%SZ}"
            sample.write_text(json.dumps(data), encoding="utf-8")
        (market / "marketplace.json").write_text(
            json.dumps(
                {
                    "name": "demo",
                    "description": "The showcase, from the checkout.",
                    "extensions": [
                        {"name": take.extension, "source": f"./{take.extension}"}
                    ],
                }
            )
        )
        # A marketplace is a repository: its commits are what UZE reads.
        for command in ("init -q", "add .", "commit -qm 'the showcase'"):
            self.run(["git", "-C", str(market), *shlex.split(command)])
        # A machine with no harness set up opens on the question of which.
        self.run(
            [str(STANDIN), "--bin-dir", str(self.root / "bin")]
            + ["--home", str(self.home), "--interactive"]
            + ["--state-dir", str(self.root / "stand-in")]
        )
        self.run(
            [str(STANDIN), "--bin-dir", str(self.root / "bin")]
            + ["--browser", str(self.root / "opened.jsonl")]
        )
        self.run([str(UZE), "setup"])
        # What the stand-in says of itself, its directory included, is not
        # what is being shown.
        claude = self.root / "bin/claude"
        claude.rename(self.root / "bin/stand-in")
        claude.write_text(
            "#!/bin/sh\n"
            f"[ -t 0 ] || exec {self.root}/bin/stand-in \"$@\"\n"
            "stty -echo\necho 'The agent in front works here.'\nexec cat\n"
        )
        claude.chmod(0o755)
        self.run([str(UZE), "market", "add", str(market)])
        (self.project / "agents.yaml").write_text(
            f"workspace:\n  recommends: [{take.extension}@demo]\n"
            f"marketplaces:\n  demo:\n    path: {market}\n"
        )
        self.run([str(UZE), "config", "theme", "set", "dark"])
        self.run([str(UZE), "config", "icons", "nerd"])
        self.settle_layout(take)

    def settle_layout(self, take: Take) -> None:
        """The layout every scene opens on: what the last one left is gone."""
        state = self.home / ".uze/state"
        state.mkdir(parents=True, exist_ok=True)
        (state / "layout.json").write_text(
            json.dumps(
                {
                    "workspace": {
                        "timeline_collapsed": True,
                        "focus_mode": take.focused,
                    },
                    "first_steps": {"collapsed": True, "closed": True, "taken": []},
                }
            )
        )

    def run(self, command: list[str]) -> None:
        ran = subprocess.run(
            command, cwd=self.project, env=self.env, capture_output=True, text=True
        )
        if ran.returncode:
            sys.exit(f"{shlex.join(command)} failed:\n{ran.stdout}{ran.stderr}")

    def close(self) -> None:
        if self.env:
            subprocess.run(
                [str(UZE), "workspace", "stop"],
                cwd=self.project,
                env=self.env,
                capture_output=True,
            )
        shutil.rmtree(self.root)


def record(take: Take, scenes: list[Scene]) -> None:
    world = World()
    try:
        world.build(take)
        with workspace(world, take, world.root / "agent.cast") as screen:
            start_agent(screen, world)
            if take.asks:
                allow(screen, take)
        for scene in scenes:
            print(f"  {scene.name}", flush=True)
            world.settle_layout(take)
            cast = world.root / f"{scene.name}.take"
            with workspace(world, take, cast) as screen:
                screen.expect("The agent in front works here")
                time.sleep(2)
                scene.reach(screen)
                time.sleep(1)
                begin = settled(cast)
                scene.perform(screen)
                end = settled(cast)
            render(scene, cast, begin, end)
    finally:
        world.close()


@contextmanager
def workspace(world: World, take: Take, cast: Path) -> Iterator[Screen]:
    """The workspace open in a terminal of its own, recorded to `cast`, until
    its client has quit: one still running when its server is stopped starts
    another, which nothing would end."""
    launcher = world.root / "launch"
    assigned = " ".join(f"{k}={shlex.quote(v)}" for k, v in world.env.items())
    launcher.write_text(
        f"#!/bin/sh\ncd {world.project}\nexec env -i {assigned} {UZE} workspace\n"
    )
    launcher.chmod(0o755)
    screen = Screen(world.root.name)
    subprocess.run(
        [*screen.tmux, "new-session", "-d"]
        + ["-x", str(take.columns), "-y", str(take.rows)]
        + [f"asciinema rec -q -c {launcher} {cast}"],
        check=True,
    )
    try:
        screen.expect("uze", 40)
        yield screen
    finally:
        for _ in range(20):
            alive = subprocess.run([*screen.tmux, "has-session"], capture_output=True)
            if alive.returncode:
                break
            # Apart: an Escape with a key right behind it is that key with Alt.
            for key in ("Escape", "C-q"):
                subprocess.run([*screen.tmux, "send-keys", key], capture_output=True)
                time.sleep(0.5)
        subprocess.run([*screen.tmux, "kill-server"], capture_output=True)


def settled(cast: Path) -> int:
    """How many lines the recorder has written: where a scene begins or ends.

    Counted in the cast rather than timed: the recorder runs behind the
    driver's clock under load, and a cut at a time would lose the last frames."""
    time.sleep(0.4)
    return cast.read_bytes().count(b"\n")


def render(scene: Scene, take: Path, begin: int, end: int) -> None:
    """Cuts `scene` out of what was recorded and draws it. Everything before it is
    written in the first instant: dropping it would leave the cells it
    painted, and nothing repaints, blank."""
    lines = take.read_text(encoding="utf-8").splitlines()
    header = json.loads(lines[0])
    events = [json.loads(line) for line in lines[1:end]]
    before, shown = events[: begin - 1], events[begin - 1 :]
    started = before[-1][0]
    kept = [[0, "o", "".join(event[2] for event in before)]]
    kept += [[round(at - started, 3), kind, data] for at, kind, data in shown]
    text = "\n".join(json.dumps(line) for line in (header, *kept)) + "\n"
    leaked = [
        word
        for word in (os.environ.get("USER", ""), str(Path.home()), os.uname().nodename)
        if word and word in text
    ]
    if leaked:
        sys.exit(f"{scene.name} shows {leaked}: nothing written")
    cast = take.with_suffix(".cast")
    cast.write_text(text, encoding="utf-8")
    MEDIA.mkdir(parents=True, exist_ok=True)
    out = MEDIA / f"{scene.name}.gif"
    subprocess.run(
        ["agg", "--quiet", "--theme", THEME, "--font-dir", str(FONTS)]
        + ["--text-font-family", FONT, "--font-size", "16", "--fps-cap", "15"]
        + ["--idle-time-limit", "10", "--last-frame-duration", str(REST)]
        + [str(cast), str(out)],
        check=True,
    )


def allow(screen: Screen, take: Take) -> None:
    """Allows the extension what it asks for, where a person does. Refused
    when an agent runs this, and then the take stops here."""
    press_door(screen, "uze")
    screen.expect("Overview")
    time.sleep(0.8)
    # By its number: at this width the other tabs are drawn as theirs alone.
    screen.send("2")
    screen.expect("filter plugins")
    time.sleep(0.8)
    screen.click("extensions")
    screen.expect("filter extensions")
    screen.click("demo")
    time.sleep(0.8)
    screen.click("Links")
    screen.expect("Installed")
    screen.send("Enter")
    screen.expect("Allow and enable")
    time.sleep(0.8)
    screen.click("Allow and enable")
    screen.expect("Enabled everywhere")
    screen.send("Escape")
    time.sleep(1)


def start_agent(screen: Screen, world: World) -> None:
    """An agent in the project: an extension runs where one stands. It is the
    harness stand-in the journeys use: no account, no model, no cost."""
    # The project's row offers it: in the sidebar, or in the menu that stands
    # for the sidebar where there is none.
    screen.click("demo")
    time.sleep(0.8)
    screen.click("new")
    screen.expect("new agent")
    screen.type(str(world.project))
    screen.expect("1/1")
    screen.send("Enter")
    screen.expect("agent 1", 40)
    time.sleep(1)
    # A press on the pane puts the menu away.
    screen.mouse(12, 80)
    screen.expect("The agent in front works here")
    # Only the workspace installs an extension, and the project's offer is
    # the shortest way to it.
    screen.click("Review")
    screen.expect("Install 1")
    screen.click("Install 1")
    screen.expect("extension installed")


def main() -> None:
    wanted = set(sys.argv[1:])
    known = {scene.name for take in TAKES for scene in take.scenes}
    if unknown := wanted - known:
        sys.exit(f"no scene named {', '.join(sorted(unknown))}; one of {sorted(known)}")
    for tool in ("tmux", "asciinema", "agg"):
        if not shutil.which(tool):
            sys.exit(f"{tool} is not on PATH")
    for needed in (UZE, STANDIN, FONTS):
        if not needed.exists():
            sys.exit(f"{needed} is missing: this file's first lines say what makes it")
    for take in TAKES:
        scenes = [scene for scene in take.scenes if not wanted or scene.name in wanted]
        if scenes:
            print(take.name)
            record(take, scenes)


if __name__ == "__main__":
    main()
