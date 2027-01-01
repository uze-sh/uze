# Product journeys

A journey performs a user's flow — through the CLI, through the TUI, or both
— in a disposable world, and then checks the **machine it left behind**.

The rule that makes this tier worth having: a journey never asks UZE whether
UZE is happy. Every `then` check reads the filesystem, Git, the recorded task
state or the process table. Screen text appears only as `expect` — the gate
that a gesture landed — never as an assertion. A command that exits zero and
reports an artifact it did not write fails here, and passes everywhere else.

Where this sits: `tests/` proves the domain deterministically against fake
harnesses; `conformance/` proves what a *vendor harness* does; a journey
proves what **UZE** does, including the more than 40k lines of `src/ui/` no Rust
test can click.

```bash
python3 journeys/journey.py list     journeys/suites                  # what is proven, in order
python3 journeys/journey.py run      journeys/suites --tag gate       # everything the gate runs
python3 journeys/journey.py run      journeys/suites/04-workspace     # one chapter
python3 journeys/journey.py run      journeys/suites/04-workspace/01-agents-and-slots.yml
python3 journeys/journey.py seed     <spec>                           # build the world only
python3 journeys/journey.py probe    <spec>                           # leave it up to poke at
python3 journeys/journey.py validate <spec|dir>
```

A spec carries `tags:`. `--tag gate` is what a pull request runs; a nightly
runs the directory with no tag at all. CI splits either across runners with
`--shard I/N`, an interleaved slice each (five on Linux, four on macOS, four
on Windows x64 and two on Windows Arm),
which is only sound because no journey depends on another having run.

`run` builds the world, performs every scene in order, and stops at the first
failure. Every run — passing or failing — writes its evidence under
`journeys/.evidence/<journey>-<stamp>/`.

## Evidence

What proves a journey is **what each check read off the machine**, kept after
the run is over. Not a picture: a screenshot proves what a screen showed,
and the claim here is about the filesystem, Git and the recorded state.

| file | what it is |
|---|---|
| `verdict.json` | the run: binary and version, world, timings, and per check the `asked` (the check as written) against the `read` (the value found on the machine) and whether it `held` |
| `run.log` | the transcript, as the terminal showed it |
| `screen-<n>.txt` | the settled frame each scene ended on — written for a passing run too, because that is the baseline the next failure is read against |
| `world.txt` | the project and UZE state trees as the run left them |
| `processes.txt` | what the world was still holding, with each process's cwd |
| `take.cast` | only with `--record`, and only if `asciinema` is installed |

A cast is for a person to watch — a review, a bug report, a demo. It is
never what proves a check. Render one with the `tui` plugin's `tui-record`
if you want a GIF; the journey does not carry a renderer.

Two runs of the same journey are diffable: `verdict.json` holds the same
shape with different generated identifiers, so a regression shows up as a
`read` that changed.

## How the suite is organized

```
journeys/suites/
  01-first-run/     a machine with nothing on it: it opens, it reports itself
  02-packages/      a plugin arrives, is delivered, is taken back
  03-context/       AGENTS.md, and the bridges each harness reads
  04-workspace/     spaces, agents, checkouts, slots
  05-delivery/      handing the work back
  06-recovery/      drift, a lost checkout, a rebase that stopped
  07-upgrade/       the previous release and this one, meeting on one disk
      NN-<the claim, in kebab>.yml
```

**The numbers are the reading order, not a dependency.** Every journey builds
its own world from nothing, so `04` does not need `01` to have run. The
prefix exists so that someone opening the folder meets the product the way a
user does — install it, configure it, work in it, deliver, recover — instead
of alphabetically. Chapters appear when their first journey does; an empty
one is a promise, not a plan.

The index is `journey list`, read from the files themselves. Do not keep a
table of what the suite proves — that is the same trap as a hand-copied test
matrix: correct the day it is written.

Naming: the file is the claim in kebab-case, the `journey:` field is the same
claim as a sentence, and `about:` is the paragraph a reader needs before the
first scene makes sense.

## Scene, file, or chapter?

**A scene continues the story; a file starts one over.** If you would join
the two with *"and then"*, it is a scene. If you would join them with
*"also"*, it is a file.

Write a new **file** when any of these is true:

- **the world differs** — a different fixture, harness set, or manifest;
- **the claim does not depend on the story so far** — it would pass just as
  well first;
- **the two would run at different cadences** — one on the gate, one nightly;
- **one failing would hide the other.** A run stops at the first failure, so
  claims sharing a file share a fate. Two claims you would want proven
  independently do not belong in one.

Write a new **scene** when the claim needs what the last one left behind —
"the next agent takes the freed slot" means nothing without "an agent was
closed".

Write a new **chapter** when a group of files shares a stage of use, not when
it shares a subsystem.

### A scene must be load-bearing

Delete it: a later scene must break, or its checks must be the only proof of
its own claim. A scene that survives its own deletion was a step, not a
claim — fold it into its neighbour. This is what keeps a journey from
drifting into a script that clicks a lot and proves little.

### Tags say when it runs, numbers say where it sits

`gate` is the pull-request set: fast, deterministic, no real harness.
Everything runs nightly. `cli` / `tui` name the surface, and a domain tag
(`workspace`, `packages`, `context`) is how you run a slice while working on
one. Cadence never goes in the folder name — a journey that becomes slow
should change its tag, not move.

### A journey can name the page it backs

```yaml
proves: web/content/docs/workspace.mdx
```

`journey validate` fails a `proves:` that no longer resolves, and
`journey list` prints it. That is the whole mechanism, and its limits are
worth stating: it catches a page that moved or was deleted, and it tells
whoever changes a flow which page to re-read. It cannot tell you the prose
stopped being true — no check can, and pretending otherwise is worse than
not having one.

The direction is journey → page, not page → journey: the suite changes far
more often than the site, the link belongs where the change happens, and the
site's frontmatter schema stays untouched.

### A journey can say where it cannot run

```yaml
unsupported:
  windows: |
    No Windows release exists yet to upgrade from.
```

A platform (`linux`, `macos`, `windows`) and the reason, in the journey,
where the claim is written. `run` prints the reason instead of performing
it, `list` prints the platform, and `journey validate` refuses a platform it
does not know or one with no reason. It is a statement that the suite stops
proving a claim somewhere, so it is never decided by the runner on a
journey's behalf.

### Worlds repeat before they deserve a name

The `world:` block stays in the journey, where a reader can see it without
opening another file. When a third journey needs the same fixture, and not
before, lift it into `journeys/worlds/<name>.yml`.

## A journey

```yaml
journey: <what this proves, as a sentence>
world:
  project: demo-app          # a Git fixture with a believable past
  harnesses: [claude, codex] # stand-in binaries on PATH
  manifest: |                # agents.yaml written into the fixture
    workspace: { worktree: always, target: main, slots: 4 }
  first_run: true            # a machine where `uze setup` never ran
scenes:
  - scene: <what this scene proves>
    when: [ ...gestures... ]
    then: [ ...checks... ]
```

### Gestures (`when`)

| verb | what it does |
|---|---|
| `open` | launches the app in a tmux-held pty — `{uze}` is the binary under test (`in:` its directory, default the project); `tap: <path>` appends every byte the app writes to its terminal to that file, the witness of what it asked of the terminal itself (a clipboard write) |
| `click` / `rclick` / `dclick` | an SGR mouse event written into the pty — indistinguishable from a hand |
| `drag` | the left button pressed on the target, moved across `span:` cells (default the target's width) and released; `shift: true` holds Shift throughout |
| `wheel` | the wheel turned over the target, `notches:` times (default 1), down unless `up: true` |
| `type` | one character at a time; `submit: false` to leave Enter out, `clear: all` to empty a field |
| `key` | one key or a list (`Escape`, `C-g`, `BSpace`) |
| `shell` | a command in the world (what an agent would do to its own checkout), with a controlling terminal nobody answers and 120s to finish (see stand-ins); `inherit: { from: <pattern>, names: [...] }` runs it with those variables from the newest matching process's environment, as that process |
| `kill` | ends every process of the world whose command line matches the pattern, at once and without asking, as a reboot does, and waits until they are gone |
| `wait` | `screen` / `file` / `shell` with `until:`, or `agents` with `agents:` as the `agents` check states it (what a reconciliation records after the screen moves on), and a `timeout:` |

Aiming a click: `in:` bands the search (`strip`, `bar`, `sidebar`, `pane`),
`occurrence:` picks among hits (`first`, `last`, or an index), `glyph:` aims
at any character in a set, and `offset:` / `row_offset:` move from the hit —
which is how you click a menu row by its popup's title instead of by text the
pane behind it happens to share.

**Every click states an `expect`.** `journey validate` fails one that does
not: an untimed gesture is the single largest source of flake in a suite like
this, and the linter refuses it rather than the reviewer. Synchronization is
`expect` or `wait`, never a sleep. An `expect` (and a screen `wait`'s
`until`) is a regular expression, so escape what it means literally —
`'\+ new'`; `journey validate` refuses one that does not compile.

It names what only the gesture puts on the screen. Text that was already
there is matched at once, and the checks then read the machine before the
gesture has finished.

### Checks (`then`)

| verb | reads |
|---|---|
| `dir` | directories matching a glob: `count`, `exists`, `same_as: <capture>` |
| `file` | files matching a glob: `count`, `exists`, `contains`, `excludes` |
| `launcher` | launchers matching a glob, each of which must run the `uze` under test (a link on Unix, a copy named `<name>.exe` on Windows): `exists: false` for none |
| `json` | values in JSON files matching a glob, walked by `at:` (`*` for every key): `count`, `exists`, `equals` (every value), `includes` |
| `git` | `worktrees:` count, `branches:` pattern + `count:`, `dirty:`, `in:` |
| `tasks` | the task store UZE writes: `count`, `states`, `checkouts`, `newest_state`, `any_state`, `newest_checkout_is_its_own`, `one_task_per_checkout`, `newest_branch`, `newest_label` |
| `agents` | every agent UZE recorded for the world, isolated or not: `count`, `live` (not ended), `isolated` (holding a checkout of its own) |
| `process` | `matching:` + `alive:`, scoped to this world's processes; `count:` where one thing is one process, `same_as:`/`more_than: <capture>` where it is not — a login shell forks a child on some hosts |
| `cmd` | runs a command: `exit:`, `stdout_contains:` — the *subject*, asserted beside the filesystem checks |
| `tree` | every path under the given roots, by content: `same_as: <capture>` for a "nothing moved" claim, `except:` to drop paths by glob (a lock every command takes and drops is about the command having run, not about what it left behind) |
| `capture` | remembers `dirs:`, `tree:` (with the same `except:`), `processes:` or `task_checkouts:` under a `name:` for a later scene |

`about:` on a check is what the report prints — write the outcome, not the
mechanism.

## In a container

```bash
make journey-docker                 # build the image, run against this build
make journey-docker JOURNEY=journeys/suites/other.yml
```

The image is a **runtime**, not a build: `git`, `tmux`, `python3` and the
locale, with the binary under test mounted in and named by `JOURNEY_UZE`.
Building `uze` a second time inside an image would double the slowest step of
the run for nothing — CI's cargo cache has already built it.

**This is for your machine, not for CI.** A journey drives tmux and writes a
world; on your own laptop the container is what keeps it away from your tmux
server, your `HOME` and your terminal. CI has nothing to protect — a hosted
runner is already disposable, and `journey.py` builds its own world with a
guard that refuses one overlapping a real home — so every CI job runs the
journeys natively.

The pinning the image also gave is not lost. What it pins is the Ubuntu
release, via its `FROM`; `runs-on: ubuntu-24.04` pins exactly the same thing
and costs nothing, and `LANG`/`TERM` are set in the workflow. Neither pins a
tmux *version* — `apt-get install tmux` on `ubuntu:24.04` takes whatever that
release currently carries, the same as the runner does.

There is a second reason CI runs natively: macOS runners have no Docker.
A containerised Linux run and a native macOS run would be proving the same
journeys two different ways, and a difference between them would be about
the two runtimes rather than about the two platforms.

Same journey, same numbers: 26.4s on the host, 26.7s in the container.

## The world

Built, never inherited: HOME, UZE_HOME, XDG_RUNTIME_DIR, PATH and the Git
identity are constructed for the run, and the app is launched under `env -i`.
An inherited `UZE_PANE` alone would make the app believe it is nested inside
a pane of the developer's own running workspace.

Worlds live under `/tmp/uze-journeys/<journey>` (override with
`JOURNEY_WORLDS`), **outside the repository on purpose**: UZE reads any path
containing `.worktrees/<id>` as an isolated checkout of the repository above
it, so a world nested under a checkout of this repo opens a space rooted at
*this* repo rather than at the fixture.

A run refuses to start if its sandbox could contain the developer's real
`~/.uze`, `~/.claude`, `~/.codex`, `~/.agents` or `~/.config/opencode`, and it
stops every process its world started — the terminal server is a daemon by
design, and waiting for it to actually exit is what keeps the next run from
connecting to a socket that is about to die. One run holds a world at a time:
a second run of the same journey waits for the first to finish, because two
runs in one world share a HOME, a terminal server and a task store, and each
then tears the other down mid-scene.

A world whose first `open` is `{uze}` is a machine where `uze setup` has
run: on one it has never run on, `uze` asks which harnesses to set up
before it opens, and that question is the first run's own journey — the one
whose world says `first_run: true`. A journey that only runs commands, or
that opens the previous release first, gets the machine that left it.

A journey addresses the world through `{world}`, `{home}`, `{uze_home}`,
`{project}`, `{repo}`, `{uze}`, `{python}` (the interpreter running the
suite, for a journey that stands a server up in its world or reads a
document in a check), `{fake_harness}` (the stand-in writer, for a
journey that stages one of its own), `{shell}` (the shell a pane opens,
as the process table names it) and `{prompt}` (a pattern for that shell's
prompt, which an `expect` waits on before a check reads the shell's
process: the sidebar names the project before the pane's shell is up) — plus
`{shell_rc}`, which is the file the
world's shell actually reads its startup from. That one is a placeholder
rather than a path because the answer differs by platform: bash reads
`.bashrc` for the interactive non-login shell a Linux terminal opens, and
`.bash_profile` for the login shell every macOS terminal window is. A journey
naming either directly would assert the wrong file on one of the two, and
report a bug that is not there.

## Harness stand-ins

A stand-in is a shell script named after the harness binary, because
`/proc/<pid>/comm` reports a script by its own file name — which is how UZE
recognizes the agent running in a pane. It prints a banner and echoes what it
is sent. No network, no credentials, no model.

Each vendor's update verb, and every installer the stand-in `curl` serves,
asks a question on `/dev/tty` the way the Codex installer does. `shell` and
`cmd`, and the `uze setup` a world is built with, run with a controlling
terminal while stdin and the captured streams stay off it, so `uze setup` is
always met by a vendor that asks: one that lets its child reach the terminal
hangs, and the 120s deadline fails it.

### The browser

Every world names its browser with `BROWSER`, as a person does:
`journey-browser`, one more program `uze-fake-harness` writes. It opens
nothing and appends its arguments to `{world}/opened.jsonl`, one JSON array a
start, so a check reads how many pages were asked for, and that each came as
one argument, byte for byte. No world is without it: a journey run on a
person's own machine never opens a page there.

## On Windows

The runner asks every platform question of one module, chosen once at
import: `unix.py` (tmux, `/proc` or `ps`/`lsof`, a controlling terminal
nobody answers) or `windows.py`. A journey is the same file on both.

```powershell
python -m pip install --only-binary :all: -r journeys/requirements-windows.txt
python journeys/journey.py run journeys/suites --tag gate
```

| question | Unix | Windows |
|---|---|---|
| the screen | a tmux session | a ConPTY (`pywinpty`) read into a `pyte` screen, which answers the cursor-position query ConPTY asks at startup |
| keys and clicks | `tmux send-keys` | the same tmux key names, written as the sequences a terminal sends; clicks as SGR reports, which ConPTY turns into the app's mouse events |
| the process table | `/proc`, `ps`, `lsof` | `psutil` |
| a `shell:` step | `/bin/sh` with a terminal nobody answers | Git's MSYS bash by absolute path (`C:\Program Files\Git\usr\bin\bash.exe`, or `JOURNEY_BASH`), the world's `PATH` first and Git's POSIX tools after it, stdin closed, the tree ended at the deadline |
| a recorded path a `json` check reads | as written | a drive path UZE wrote with backslashes (`C:\\…`) compared with forward slashes, as the placeholders spell it |

Placeholders spell paths with forward slashes, which Git Bash and every
Windows program read, and the world's `PATH` is its own `bin`, the binary
under test, Git and the system's directories: the shell a step runs in is
runner tooling, never part of the machine the `uze` under test meets.
Worlds live under `C:\uze-journeys`, where the PowerShell prompt a pane
shows is short enough to keep a typed command on one line.
Every world's PowerShell reads one module cache, built once per run at
`C:\uze-journeys\.powershell\ModuleAnalysisCache` (`PSModuleAnalysisCachePath`):
without it, the first command typed into a pane walked every module on the
machine, 33-40 seconds on a hosted runner, which no person's shell does.

A check's path names what UZE was asked to write, and on Windows a colon
in it is read as the `-` UZE names that file with, since NTFS reads a
colon as a stream separator: `skills/flow:commit` is `skills/flow-commit`
on disk. `{shell}` is the shell a pane opens, as the process table names
it: `bash`, or a command line that starts with `powershell.exe`, which
leaves out the process hosting the pane that names it as an argument.

The packages are pinned and installed from wheels only; each publishes
`win_amd64` and `win_arm64` wheels for CPython 3.12 and 3.13.

`tap:` reads what ConPTY emits, which carries a request the app makes of
the terminal itself (an OSC 52 clipboard write) through unchanged.
