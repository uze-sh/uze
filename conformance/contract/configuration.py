"""What a harness loads from the directory it is started in, against what UZE
shows a person before it starts one in a repository somebody sent them.

A dots is a repository a team shares, and a harness started in it loads the
hooks, servers and settings it finds there. UZE lists those files and waits
for a yes (`IntegrationPort::configuration_in_a_directory`). A kind of file a
vendor adds and UZE does not list is one that runs unseen, so the list is
held against the release: it runs one turn in a directory, the kernel says
which paths of it the release looked for, and each has to be one UZE names or
one that only instructs.

UZE's answer is its own refusal. Every path looked for is put in a dots, the
launcher is run there with nobody to ask, and it names what waits for a yes.

A path is seen when the release asks for it by name. One it would meet only by
listing a directory is not, which is why an integration names the whole
directory where its harness lists one.

The trace is held against the integration too: every path that one names is
looked for, or the binding says why it is not seen. So a trace that was cut, or
a turn that never started, is a failure and not a release that loads little.

What is traced is one headless turn: the start, and the reading of one file in
a directory below, which has the same directories in it. What a harness loads at
another moment, such as an edit there, a delegated agent, or a command of its
own, is not seen here.
"""

import os
import re
import shlex
import subprocess

from contract.bindings import Bindings
from shared import vocabulary
from shared.common import HARNESS_IMAGE, check, describe, start_provider

#: Where a scripted read is, for every binding.
PROJECT = Bindings.hook_project
#: A directory of it the turn reads a file in, for what a harness loads from
#: there only then.
BELOW = "below"
PROMPT = "UZE_LAB_CONFIGURATION read the file I name"
INTEGRATIONS = "crates/uze-integrations/src"
TRACE = "/work/configuration-trace"
LOOKED_FOR_BEGIN = "UZE_LOOKED_FOR_BEGIN"
LOOKED_FOR_END = "UZE_LOOKED_FOR_END"

#: Where the harnesses keep a project's configuration. Each is there and
#: empty, since a harness looks for nothing under a directory that is not.
DIRECTORIES = (
    ".agent",
    ".agents",
    ".claude",
    ".codex",
    ".gemini",
    ".opencode",
    "_agent",
    "_agents",
)

#: What a harness looks for and nothing of it runs: a repository's own
#: bookkeeping, instructions, and the rules UZE's engine reads.
RUNS_NOTHING = (
    r"(.*/)?\.git(/.*)?",
    r"HEAD|(.*/)?\.(gitattributes|gitignore|gitmodules|ignore|rgignore|hg|jj|repo|citc)",
    r"(.*/)?(AGENTS|AGENTS\.override|CLAUDE|CLAUDE\.local|GEMINI)\.md",
    r"(.*/)?\.(agents|claude)/rules(\.json)?",
    rf"{BELOW}/README\.md",
)

#: A traced call's first path, and the directory it is relative to when the
#: call was handed one. A link's first argument is what it will say, and a
#: mount's is no path of the directory.
CALL = re.compile(r'^(?!symlink|mount)\w+\((?:\w+<([^>]*)>, )?"((?:[^"\\]|\\.)*)"')


def assert_contract(cfg, prov_ip, bindings):
    with describe("configuration"):
        launcher = bindings.launcher_name()
        expected = vocabulary.load_expectation(bindings.harness)
        reads = [bindings.read_call(expected, f"{PROJECT}/{BELOW}/README.md")]
        prov_ip = start_provider(cfg, *bindings.sequence(reads, PROMPT))
        output = bindings.project_turn(
            cfg, prov_ip, _prelude(launcher), PROMPT, PROJECT
        )
        with open(os.path.join(cfg.outdir, "configuration.out"), "w") as f:
            f.write(output)
        seen = traced(output)
        sought = looked_for(seen)
        check(
            "configuration-looked-for",
            f"{BELOW}/README.md" in seen,
            f"the release read below, and looked for {len(sought)} paths"
            if seen
            else f"no whole trace: {output[-200:]}".replace("\n", " "),
        )
        odd = unaccounted(named(bindings.harness), seen, bindings.not_looked_for)
        check(
            "configuration-named-is-looked-for",
            not odd,
            "the release looks for every path UZE names, but those the binding explains"
            if not odd
            else f"named and not looked for, or explained and looked for: {', '.join(odd)}",
        )
        runs = [path for path in sought if not bindings.reads_as_data(path)]
        refusal = _refusal(launcher, runs)
        with open(os.path.join(cfg.outdir, "configuration-refusal.out"), "w") as f:
            f.write(refusal)
        unseen = [
            path for path in runs if not says(refusal, path, bindings.display_name)
        ]
        check(
            "configuration-waits-for-a-yes",
            bool(runs) and "not started" in refusal and not unseen,
            f"UZE names every one of them that may run something: {', '.join(runs)}"
            if not unseen
            else f"looked for, and not said to be loaded by {bindings.display_name}:"
            f" {', '.join(unseen)}",
        )


def named(harness):
    """Every path the integration says its harness loads from a directory."""
    root = os.path.join(os.path.dirname(__file__), "..", "..", INTEGRATIONS)
    with open(os.path.join(root, f"{harness}.rs")) as f:
        source = f.read()
    listed = re.search(
        r"fn configuration_in_a_directory\(.*?\{\s*&\[(.*?)\n\s*\]", source, re.S
    )
    return re.findall(r'^\s*"([^"]+)",', listed.group(1), re.M)


def unaccounted(names, seen, explained):
    """The names no traced path is at or under and nothing explains, and the
    explained ones that were looked for after all."""
    found = {
        name
        for name in names
        if any(path == name or path.startswith(f"{name}/") for path in seen)
    }
    return sorted((set(names) - found) ^ set(explained))


def says(refusal, path, harness):
    """Whether one row of the refusal is `path`, loaded by `harness`."""
    return any(
        row.split()[:1] == [path] and harness in row for row in refusal.splitlines()
    )


def _prelude(launcher):
    """The directory, and the release under a tracer in front of it on
    `PATH`. The tracer stands apart (`-D`), so a daemon the harness leaves
    behind does not keep the turn from ending. The trace goes to an output
    opened anew: a harness may leave the one it shared non-blocking, and a
    long trace written there is cut."""
    return f"""
mkdir -p /work/traced {TRACE} {PROJECT} && cd {PROJECT}
mkdir -p {" ".join(DIRECTORIES)} {" ".join(f"{BELOW}/{name}" for name in DIRECTORIES)}
printf '# Below\n' > {BELOW}/README.md
git init -q -b main .
printf '# Lab project\\n' > AGENTS.md
real=$(command -v {launcher})
cat > /work/traced/{launcher} <<UZE_EOF
#!/bin/sh
exec strace -D -ff -qq -s 4096 -y -e trace=%file -o {TRACE}/of "$real" "\\$@"
UZE_EOF
chmod +x /work/traced/{launcher}
export PATH=/work/traced:$PATH
trap '{{ echo {LOOKED_FOR_BEGIN}; cat {TRACE}/of.* | grep -e {PROJECT} -e "^[a-z0-9_]*(\\"[^/]"; echo {LOOKED_FOR_END}; }} > /dev/stdout' EXIT
"""


def traced(output):
    """Every path of the project the traced calls name, or none when the trace
    does not end: what it lacks would read as never looked for."""
    lines, end, _ = output.rpartition(LOOKED_FOR_BEGIN)[2].partition(LOOKED_FOR_END)
    found = set()
    for line in lines.splitlines() if end else []:
        call = CALL.match(line)
        if not call:
            continue
        path = os.path.normpath(
            os.path.join(PROJECT, call.group(1) or "", call.group(2))
        )
        if path.startswith(f"{PROJECT}/"):
            found.add(os.path.relpath(path, PROJECT))
    return found


def looked_for(found):
    """The deepest of the paths `found`, without what only instructs."""
    empty = {*DIRECTORIES, *(f"{BELOW}/{name}" for name in DIRECTORIES)}
    return sorted(
        path
        for path in found - empty
        if not any(other.startswith(f"{path}/") for other in found)
        and not any(re.fullmatch(pattern, path) for pattern in RUNS_NOTHING)
    )


def _refusal(launcher, paths):
    """What the launcher says in a dots that holds a file at each of `paths`,
    with no terminal to ask at."""
    placed = "\n".join(
        f"mkdir -p {shlex.quote(os.path.dirname(path) or '.')}"
        f" && echo '{{}}' > {shlex.quote(path)}"
        for path in paths
    )
    script = f"""
set -e
uze dots init lab >/dev/null
cd "$UZE_HOME/dots/lab"
{placed}
mkdir -p "$UZE_HOME/shims"
ln -sf "$(command -v uze)" "$UZE_HOME/shims/{launcher}"
"$UZE_HOME/shims/{launcher}" </dev/null
"""
    ran = subprocess.run(
        ["docker", "run", "--rm", "--network", "none", "-e", "NO_COLOR=1"]
        + [HARNESS_IMAGE, "sh", "-c", script],
        capture_output=True,
        text=True,
        timeout=120,
    )
    return ran.stdout + ran.stderr
