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
"""

import os
import re
import shlex
import subprocess

from shared.common import HARNESS_IMAGE, check, describe, start_provider

PROJECT = "/work/configuration-project"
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
    r"HEAD|\.(gitattributes|gitignore|gitmodules|hg|jj|repo|citc)",
    r"(.*/)?(AGENTS|AGENTS\.override|CLAUDE|CLAUDE\.local|GEMINI)\.md",
    r"\.agents/rules(\.json)?",
)

#: A traced call's first path, and the directory it is relative to when the
#: call was handed one. A link's first argument is what it will say, and a
#: mount's is no path of the directory.
CALL = re.compile(r'^(?!symlink|mount)\w+\((?:\w+<([^>]*)>, )?"((?:[^"\\]|\\.)*)"')


def assert_contract(cfg, prov_ip, bindings):
    with describe("configuration"):
        prov_ip = start_provider(cfg, "static")
        launcher = bindings.launcher_name()
        output = bindings.project_turn(
            cfg, prov_ip, _prelude(launcher), "hello", PROJECT
        )
        with open(os.path.join(cfg.outdir, "configuration.out"), "w") as f:
            f.write(output)
        sought = looked_for(output)
        check(
            "configuration-looked-for",
            any(path.startswith(DIRECTORIES) for path in sought),
            f"the release looked for {len(sought)} paths of the directory"
            if sought
            else f"nothing was traced: {output[-200:]}".replace("\n", " "),
        )
        runs = [path for path in sought if not bindings.reads_as_data(path)]
        refusal = _refusal(launcher, runs)
        with open(os.path.join(cfg.outdir, "configuration-refusal.out"), "w") as f:
            f.write(refusal)
        unseen = [path for path in runs if path not in refusal.split()]
        check(
            "configuration-waits-for-a-yes",
            bool(runs) and "not started" in refusal and not unseen,
            f"UZE names every one of them that may run something: {', '.join(runs)}"
            if not unseen
            else f"looked for, and not named by UZE: {', '.join(unseen)}",
        )


def _prelude(launcher):
    """The directory, and the release under a tracer in front of it on
    `PATH`. The tracer stands apart (`-D`), so a daemon the harness leaves
    behind does not keep the turn from ending."""
    return f"""
mkdir -p /work/traced {TRACE} {PROJECT} && cd {PROJECT}
mkdir -p {" ".join(DIRECTORIES)}
git init -q -b main .
printf '# Lab project\\n' > AGENTS.md
real=$(command -v {launcher})
cat > /work/traced/{launcher} <<UZE_EOF
#!/bin/sh
exec strace -D -ff -qq -s 4096 -y -e trace=%file -o {TRACE}/of "$real" "\\$@"
UZE_EOF
chmod +x /work/traced/{launcher}
export PATH=/work/traced:$PATH
trap 'echo {LOOKED_FOR_BEGIN}; cat {TRACE}/of.* | grep -e {PROJECT} -e "^[a-z0-9_]*(\\"[^/]"; echo {LOOKED_FOR_END}' EXIT
"""


def looked_for(output):
    """The deepest paths of the project the traced calls name, without what
    only instructs."""
    traced = output.rpartition(LOOKED_FOR_BEGIN)[2].partition(LOOKED_FOR_END)[0]
    found = set()
    for line in traced.splitlines():
        call = CALL.match(line)
        if not call:
            continue
        path = os.path.normpath(
            os.path.join(PROJECT, call.group(1) or "", call.group(2))
        )
        if path.startswith(f"{PROJECT}/"):
            found.add(os.path.relpath(path, PROJECT))
    return sorted(
        path
        for path in found
        if path not in DIRECTORIES
        and not any(other.startswith(f"{path}/") for other in found)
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
