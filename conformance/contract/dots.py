"""What reaches an agent in a dots, on every harness.

A dots keeps its declaration in a directory of its own,
`$UZE_HOME/dots/<name>/`, and its projects wherever they are cloned. Two
kinds of agent work in it: one that coordinates, in that directory, and the
workers, each in a checkout of one project. UZE's promise is a level each:

- the dots' rules, and those of the plugins it declares, reach its own
  directory and its projects;
- the plugins a person installed for themselves reach the checkouts of no
  dots, and only those;
- nothing else the dots authors (its `AGENTS.md`, its Skills, its
  agents) reaches a worker, and nothing is written in a project.

Every scene is one machine and one agent the workspace launched, through
UZE's own launcher, in the continuity scene's slot. The agent's turn is
scripted: write a file no rule matches, then one every glob rule matches.
The scene's project has an always-on and a glob rule of its own.

- `worker`: the dots holds the project. The turn carries the project's
  rules, the dots' and its plugin's, once each, and nothing of the
  person's plugin. The process then ends and another resumes
  the conversation, whose own turn still works under the rules.
- `undeclared`: the same machine, the project held by no dots. The
  person's plugin arrives; nothing of the dots does.
- `maestro`: an agent in the dots' directory. Its rules arrive, and its
  plugin's.

The dots is what `uze dots add` brought from a repository, and the clone
it holds, its plugin and the record are what that command left, but for the
person's agreement to what it carries (`agreement`). The person's own plugin is
the only one installed by name.

The provider's structural summary is the evidence. What a model does with a
rule is not measured.
"""

import copy
import json
import subprocess

from contract import continuity, declared
from contract.rules import (
    AFTER_MATCH,
    CONTROL,
    MATCHING,
    SETUP,
    carries,
    count,
    evidence,
    model_requests,
    results,
    rule_file,
    write_call,
)
from shared import vocabulary
from shared.common import (
    check,
    check_absence,
    concurrently,
    describe,
    harness_files,
    provider_struct,
    start_provider,
)
from shared.markers import DOTS_AUTHORED, RULES, RULES_TURNS

DOTS = f"{continuity.UZE_HOME}/dots/payments"
CLONES = f"{continuity.UZE_HOME}/state/clones.json"
#: Where the prelude leaves what the scene reads back.
REPORT = "/work/dots-report"

#: Where the scene's repositories are served, and by what: Git's own HTTP
#: backend, since UZE acquires from a remote and reads no person's Git
#: configuration to do it.
SERVED = "/work/served"
FORGE = "http://127.0.0.1:4180"
FORGE_SOURCE = f"""
const {{ spawn }} = require("child_process");
require("http").createServer((request, response) => {{
  const [path, query] = request.url.split("?");
  const git = spawn("git", ["http-backend"], {{ env: {{
    PATH: process.env.PATH,
    GIT_PROJECT_ROOT: "{SERVED}",
    GIT_HTTP_EXPORT_ALL: "1",
    GIT_PROTOCOL: request.headers["git-protocol"] || "",
    HTTP_CONTENT_ENCODING: request.headers["content-encoding"] || "",
    REQUEST_METHOD: request.method,
    PATH_INFO: path,
    QUERY_STRING: query || "",
    CONTENT_TYPE: request.headers["content-type"] || "",
  }} }});
  request.pipe(git.stdin);
  const answered = [];
  git.stdout.on("data", (chunk) => answered.push(chunk));
  git.on("close", () => {{
    const all = Buffer.concat(answered);
    const end = all.indexOf("\\r\\n\\r\\n");
    for (const line of all.subarray(0, end).toString().split("\\r\\n")) {{
      const [name, value] = line.split(": ");
      if (name === "Status") response.statusCode = parseInt(value);
      else response.setHeader(name, value);
    }}
    response.end(all.subarray(end + 4));
  }});
}}).listen(4180, "127.0.0.1");
"""


def declaration(project):
    return f"""marketplaces:
  uze-lab:
    git: {FORGE}/market.git
    plugins: [rules-plugin]
projects:
  {project}:
    git: {FORGE}/{project}.git
"""


def publish(name, source):
    """The shell that serves the repository at `source` as `name`."""
    return f"git clone -q --bare {source} {SERVED}/{name}.git"


#: The glob rules of each level that reaches a worker, and the always-on ones.
WORKER_GLOBS = ("glob", "dots_glob", "plugin_glob")
WORKER_ALWAYS = ("always", "dots_always")


#: What the dots brings that a harness loads as its own configuration.
CARRIED = (".agents/skills/house/SKILL.md", ".agents/agents/reviewer.md")


def agreement():
    """The person's yes to what the dots carries, as the record holds it.

    The one thing of the scene no command wrote: UZE takes that answer from a
    person alone, and a container that can gain no privilege is never one.
    Asking for it is proven where a person can be played,
    `tests/acceptance/dots.rs`.
    """
    agreed = ", ".join(
        f'"{file}": "sha256:\'$(sha256sum {DOTS}/{file} | cut -d" " -f1)\'"'
        for file in CARRIED
    )
    return (
        f"jq '.dots.payments.agreed = {{{agreed}}}' {CLONES} > {REPORT}/clones"
        f" && cp {REPORT}/clones {CLONES}"
    )


def prelude(bindings, held):
    """The project and its slot, the dots `uze dots add` brings, which
    holds that project or another one, and the person's own plugin."""
    author = "/work/authors/payments"
    own = [
        rule_file(
            "ui.md",
            ["trigger: glob", "globs: **/ui/**"],
            f"Every view follows {RULES['glob']}.",
        ),
        rule_file(
            "always.md",
            ["trigger: always_on"],
            f"Every answer follows {RULES['always']}.",
        ),
    ]
    dots = [
        rule_file(
            "ui.md",
            ["trigger: glob", "globs: **/ui/**"],
            f"Every view follows {RULES['dots_glob']}.",
        ),
        rule_file(
            "always.md",
            ["trigger: always_on"],
            f"Every answer follows {RULES['dots_always']}.",
        ),
    ]
    scene = continuity.prelude(bindings.launcher_name())
    # The rules are in the first commit, so the slot is cut with them.
    added = "git add . && git commit -q -m init"
    assert scene.count(added) == 1, "the continuity prelude commits otherwise"
    scene = scene.replace(added, "\n".join(["mkdir -p .agents/rules", *own, added]))
    return "\n".join(
        [
            scene,
            f"mkdir -p {SERVED} {REPORT}",
            f"git remote add origin {FORGE}/project.git",
            publish("project", continuity.PROJECT),
            publish("front", continuity.PROJECT),
            publish("market", "/work/market"),
            f"mkdir -p {author}/.agents/rules {author}/.agents/agents "
            f"{author}/.agents/skills/house",
            f"cd {author}",
            "git init -q -b main .",
            "git config user.name lab && git config user.email lab@uze.invalid",
            f"printf '# Payments\\n\\n{DOTS_AUTHORED['agents_md']}\\n' > AGENTS.md",
            "printf -- '---\\nname: house\\ndescription: Notes "
            f"{DOTS_AUTHORED['skill']}\\n---\\nNotes.\\n' > .agents/skills/house/SKILL.md",
            "printf -- '---\\nname: reviewer\\ndescription: Reviews "
            f"{DOTS_AUTHORED['agent']}\\n---\\nReview.\\n' > .agents/agents/reviewer.md",
            *dots,
            f"cat > dots.yaml <<'UZE_EOF'\n{declaration('project' if held else 'front')}UZE_EOF",
            "git add -A && git commit -q -m init",
            publish("payments", author),
            f"cat > {SERVED}/forge.js <<'UZE_EOF'{FORGE_SOURCE}UZE_EOF",
            f"(node {SERVED}/forge.js > {REPORT}/forge 2>&1 &)",
            f"curl -s --retry 20 --retry-connrefused --retry-delay 1 -o /dev/null {FORGE}/",
            # Away from every project, so none declares the person's plugin.
            "mkdir -p /work/away && cd /work/away",
            # The Lab registers its marketplace by path; the dots names
            # the repository.
            f"(uze market remove uze-lab && uze market add {FORGE}/market.git"
            f" && uze dots add {FORGE}/payments.git /work"
            f" && uze add rules-personal@uze-lab -m) > {REPORT}/install 2>&1",
            continuity.in_place(DOTS, bindings.launcher_name()),
            SETUP,
            agreement(),
            f"cd {continuity.PROJECT}",
        ]
    )


#: What the turns left in the person's repositories, asked while the
#: harness still runs. The calls' own writes are expected.
LEFT = f"""
for place in {continuity.PROJECT} {continuity.SLOT} {DOTS}; do
  git -C "$place" status --porcelain --untracked-files=all | grep -v ' src/' | sed "s|^|$place |"
done > {REPORT}/left 2>&1
"""


def assert_contract(cfg, prov_ip, bindings):
    with describe("dots"):
        found = concurrently(
            cfg,
            {
                "dots-worker": lambda world: _turns(
                    world, bindings, "worker", continuity.SLOT, held=True
                ),
                "dots-undeclared": lambda world: _turns(
                    world, bindings, "undeclared", continuity.SLOT, held=False
                ),
                "dots-maestro": lambda world: _turns(
                    world, bindings, "maestro", DOTS, held=True
                ),
            },
        )
        _assert_worker(bindings, found["dots-worker"])
        _assert_undeclared(bindings, found["dots-undeclared"])
        _assert_maestro(bindings, found["dots-maestro"])
        # What the agent that coordinates is given is what proves its
        # absence from a worker means anything.
        given = _authored(found["dots-maestro"])
        check(
            "dots-maestro-given-what-the-dots-authors",
            given == set(DOTS_AUTHORED),
            f"in its requests: {sorted(given)}",
        )
        _assert_never(
            "worker",
            "what-the-dots-authors",
            found["dots-worker"],
            list(DOTS_AUTHORED.values()),
            "dots_markers",
            bool(given),
        )
    start_provider(cfg, "static")


def _turns(world, bindings, scene, place, held):
    """The scripted turn of an agent in `place`, then the same agent's next
    process with a turn of its own. Returns what the requests carried."""
    driver = copy.copy(bindings)
    driver.hook_project = place
    expected = vocabulary.load_expectation(bindings.harness)
    calls = [write_call(driver, expected, path) for path in (CONTROL, MATCHING)]
    mode, env = driver.sequence(calls, RULES_TURNS[0])
    prov_ip = start_provider(world, mode, env)
    out = {"ready": False, "turn": None, "resumed": None, "files": {}}
    with driver.relaunch_in(world, prov_ip, place, prelude(bindings, held)) as tui:
        plain, ready = driver.prepare(tui)
        out["ready"], out["plain"] = bool(ready), plain[-160:].replace("\n", " ")
        if ready:
            out["turn"] = driver.hook_turn(tui, f"{RULES_TURNS[0]} make the edits")
            tui.snapshot(f"dots-{scene}-turn", out["turn"].plain)
            _, ended = continuity.end_the_process(tui, driver)
            if ended and driver.rejoin(tui, "")[1]:
                driver.await_input(tui)
                tui.type(f"{RULES_TURNS[1]} and then?")
                tui.submit()
                tui.snapshot(f"dots-{scene}-resumed", tui.collect(reads=8))
            _in_container(world, LEFT)
            out["files"] = harness_files(world, REPORT)
    out["requests"] = model_requests(provider_struct(world))
    with open(f"{world.outdir}/dots-{scene}.json", "w") as f:
        json.dump(
            {"requests": evidence(out["requests"]), "files": out["files"]}, f, indent=1
        )
    return out


def _in_container(world, script):
    subprocess.run(
        ["docker", "exec", world.harness_container, "sh", "-c", script],
        capture_output=True,
        check=False,
    )


def _turn_requests(out, turn):
    return [r for r in out["requests"] if carries(r, RULES_TURNS[turn])]


def _ran(scene, out):
    """Whether the scripted turn came to its end, as the first check."""
    requests = _turn_requests(out, 0)
    ran = any(results(r) >= AFTER_MATCH for r in requests)
    check(
        f"dots-{scene}-turn-ran",
        ran,
        f"{len(requests)} model requests, both writes returned"
        if ran
        else f"ready: {out['ready']}; {out['turn'].detail if out['turn'] else out['plain']}",
    )
    return requests if ran else None


def _assert_globs(bindings, scene, requests, kinds):
    """Each glob rule of `kinds` arrives once, after the matching write."""
    early = [
        kind
        for kind in kinds
        for r in requests
        if results(r) < AFTER_MATCH and carries(r, RULES[kind])
    ]
    counts = {
        kind: max(count(r, RULES[kind]) for r in requests if results(r) >= AFTER_MATCH)
        for kind in kinds
    }
    reached = not early and all(n == 1 for n in counts.values())
    declared.presence(
        bindings,
        f"dots-{scene}-glob-rules-reach-model",
        "dots-glob-rules-reach-model",
        reached,
        f"each glob rule is in the request after the matching write, once, and in "
        f"none before it (times: {counts}; early: {early})",
    )
    return reached


def _assert_always(bindings, scene, request, kinds):
    missing = [kind for kind in kinds if not carries(request, RULES[kind])]
    declared.presence(
        bindings,
        f"dots-{scene}-always-on-rules-reach-model",
        "dots-always-on-rules-reach-model",
        not missing,
        f"the always-on rules are in the turn's first request (missing: {missing})",
    )
    return not missing


def _assert_never(scene, what, out, markers, field, proof):
    """No request of the scene carries any of `markers`."""
    leaked = sorted(
        marker
        for marker in markers
        if any(r.get(field, {}).get(marker) for r in out["requests"])
    )
    check_absence(
        f"dots-{scene}-never-given-{what}",
        not leaked,
        bool(out["turn"] and out["turn"].settled),
        proof=proof,
        detail=f"in no request: {', '.join(markers)}" if not leaked else f"{leaked}",
    )


def _assert_untouched(scene, out):
    left = out["files"].get("left")
    check(
        f"dots-{scene}-nothing-written-in-a-repository",
        left == "",
        "the project, its slot and the dots hold what their commits do"
        if left == ""
        else f"left: {left}",
    )


def _assert_worker(bindings, out):
    requests = _ran("worker", out)
    if requests is None:
        return
    arrived = _assert_globs(bindings, "worker", requests, WORKER_GLOBS)
    _assert_always(bindings, "worker", requests[0], WORKER_ALWAYS)
    _assert_never(
        "worker",
        "the-persons-rules",
        out,
        [RULES["personal_glob"]],
        "rule_markers",
        arrived,
    )
    _assert_untouched("worker", out)
    resumed = _turn_requests(out, 1)
    check(
        "dots-worker-resumed",
        bool(resumed) and carries(resumed[0], RULES_TURNS[0]),
        f"{len(resumed)} requests of the resumed conversation's own turn",
    )
    if resumed:
        _assert_always(bindings, "worker-resumed", resumed[0], WORKER_ALWAYS)


def _assert_undeclared(bindings, out):
    requests = _ran("undeclared", out)
    if requests is None:
        return
    arrived = _assert_globs(bindings, "undeclared", requests, ("glob", "personal_glob"))
    _assert_never(
        "undeclared",
        "the-dots-rules",
        out,
        [RULES[kind] for kind in ("dots_glob", "dots_always", "plugin_glob")],
        "rule_markers",
        arrived,
    )


def _assert_maestro(bindings, out):
    requests = _ran("maestro", out)
    if requests is None:
        return
    arrived = _assert_globs(bindings, "maestro", requests, ("dots_glob", "plugin_glob"))
    _assert_always(bindings, "maestro", requests[0], ("dots_always",))
    _assert_never(
        "maestro",
        "the-persons-rules",
        out,
        [RULES["personal_glob"]],
        "rule_markers",
        arrived,
    )


def _authored(out):
    """Which pieces of what the dots authored beside its rules the
    scene's requests carried."""
    return {
        kind
        for kind, marker in DOTS_AUTHORED.items()
        if any(r.get("dots_markers", {}).get(marker) for r in out["requests"])
    }
