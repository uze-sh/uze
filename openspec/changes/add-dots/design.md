## Context

See proposal.md for why and ADR-063 for the decision, its alternatives and what
the proofs of concept measured. This design says how, and keeps apart what is
settled from what was proposed and nobody has confirmed.

What exists in main:

- `agents.yaml` is "one file, sections by owner": `marketplaces:` is read by the
  package manager, and `workspace:` is carried unread to `uze-workspace`.
- Everything in UZE's home belongs to a tier decided by what deleting it costs
  (ADR-052). `uze uninstall` keeps the home, and `--purge` removes it.

What does not: no `dots.yaml` is read, no clones record is written or named in
`UzeHome`, and no engine looks for one. The proof of concept, on branch
`test/dots-poc` and not in main, has a rules engine that finds a checkout's solution
in a record its scene wrote by hand. This change writes the record, and
`add-solution-rules` brings that engine.

## Goals / Non-Goals

**Goals:** one place a team edits; no clone moved; no file of UZE's in a project for
what a solution says; the package manager still works without the workspace.

**Non-Goals, here:** settings in `dots.yaml` and the end of `agents.yaml`
(`retire-agents-yaml`); rules (`add-solution-rules`); opening a solution in the
workspace (`open-solutions`); the maestro (`add-maestro`). **At all:** plugins per
project, syncing `config.toml` between machines, settings beside the code for an
open-source project.

## The files

```yaml
# ~/.uze/dots/acme/dots.yaml: shared, in Git, no path of anybody's machine
marketplaces:
  acme:
    git: https://git.example.com/team/market
    plugins: [openspec, web]
projects:
  back:
    git: git@git.example.com:team/back.git
  front:
    git: git@git.example.com:team/front.git
```

```json
{
  "schema_version": 1,
  "solutions": {
    "acme": {
      "path": "/home/me/.uze/dots/acme",
      "read": "sha256:5d41…",
      "projects": { "back": "/home/me/src/back", "front": "/home/me/work/front" }
    }
  }
}
```

`read` is the digest of the `dots.yaml` the entry was last brought in step with (D6).
Later deliveries add `rules` to the record (`add-solution-rules`), and `workspace`
(`retire-agents-yaml`) and `specs` (`open-solutions`) to the file.

## Settled decisions

### D1. A solution is an ordinary Git repository in UZE's home

What is shared is versioned, reviewed and pushed with Git, by the person. That
is why `uze dots` has no verb for sharing: `pull` and `push` would be second spellings of
Git's. `dots/` is a new root of the home in the authored tier: no sweep, collector
or retirement may enter it.

*Alternative:* a hidden `.dots/` beside the clones. ADR-063 says why not.

### D2. Paths are this machine's, and live in `state/clones.json`

`dots.yaml` refuses a path. The record is a JSON document because the rules engine
will read it, and that is a shell script that already uses `jq`. It is in the record
tier, since nothing else knows where somebody keeps a clone, and it has a shape and a
ladder like any record. `config.toml` stays the operator's preferences and holds no
clone.

### D3. The record is also what says a checkout belongs to a solution

A checkout is a solution's when its repository's main clone is listed there. No
directory is climbed and no name is compared, so an undeclared repository next to
a declared one is nobody's. A project `dots.yaml` no longer declares is no longer the
solution's, and where its clone is stays noted apart, for when it is declared again.

### D4. One clone belongs to one solution

A project may be in two solutions. Its clone is in one: two teams' settings and rules
over one working tree have no right answer. A command that would record a clone
another solution holds refuses it, names that solution and offers to clone the project
again. At a prompt the answer is a folder. With nobody to ask it is a failure of that
project alone.

So nothing anywhere has to ask which solution a checkout is meant for. The second
proof of concept measured the other way, with a map naming the solution of each
checkout: it worked, and it cost a third state, "none named", in which a project gets
nothing, a question in the workspace, a key in the record to collect, and branches in
the engine. A second clone costs disk.

### D5. A clone is made where the person says, once, and never moved

`init` in a project references the clone that is there. `add` clones into the
folder named, as `git clone` does.

### D6. The record is refreshed when a session starts

A plain `git pull` in the solution runs nothing of UZE's. UZE brings the record in step
in two places: any `uze` command that runs for a solution, and the launcher, before it
starts a harness in a solution's directory or in a project of one. The launcher
compares `dots.yaml` with `read` and does nothing when it is the same. It clones
nothing, asks nothing and never stops a launch: where it cannot, the session starts
with the record as it was, and `uze status` says it is behind.

A harness started without the launcher still reads the older record until a command
runs. That is the gap left.

### D7. Plugins are flat

Decided by the operator: a solution has one flat list of plugins, with no list per
repository. A plugin installs for the machine, whatever declares it, and a list under a
project would promise something no harness does.

### D8. A section arrives with what reads it

`dots.yaml` refuses a key nothing reads yet, naming it, so nobody declares a `workspace:`
that changes nothing. `retire-agents-yaml` and `open-solutions` each add theirs.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator. The specs and tasks
are written as if accepted.

### R1. What a purge does

A purge checks every solution first, before it detaches anything from a harness. One
with uncommitted changes, or with a commit no remote of it is known to hold, stops the
purge, named, with nothing removed. `--force` goes on. UZE looks at what Git already
knows and asks no network. Clones of projects are never removed by either.

`uninstall.rs` removes the home in two ways, entry by entry when the vendor stores are
kept and whole when they are not, and the check stands before both. `install.sh` and
`install.ps1` run `uze uninstall --yes --purge`: `--yes` is not `--force`, so an
installer shows the refusal, exits non-zero and names the command that forces it.

### R2. Names and folders

- A solution's name is one directory name. `add` takes it from the repository, as
  `git clone` does, or from `--name`, and refuses one already in use.
- Without a folder, `add` clones into one named after the solution, in the current
  directory.
- A project added to `dots.yaml` later is cloned by `uze install` beside the
  solution's other clones when they share a folder. Otherwise UZE asks.
- UZE matches clones it was told about, in the folder named and in its own
  records. It never searches a disk.

### R3. A new crate, `uze-dots`

It keeps "the package manager works without the workspace" something the
compiler says, and the three tools visible in the tree.

### R4. Listing, and adding a project, are verbs

Nothing else lists the solutions, now that they are in a directory people do not open.
`project add` is a noun under `dots` because `uze dots add <git>` already brings a whole
solution, and guessing which a URL means would be wrong half the time. Taking a project
out is deleting its lines.

### R5. A marketplace in `dots.yaml` is a Git URL

`agents.yaml` also takes a `path:`, which is a place on somebody's machine. A
marketplace being worked on is linked on that machine (`uze market link`), and the
declaration stays the same for everybody.

### R6. What a shared solution brings for a harness waits for a yes

A repository may hold a harness's own configuration: its hooks, MCP servers, plugins or
permissions. A harness started in the solution's directory would load them. `add` lists what it found and runs
none of it, and no launch UZE makes in that directory starts before the person agreed to the
list. The answer is kept as a digest of those files, beside the approval of commands, and asked
again when they change. A launch with nobody to ask says so and does not start. A harness
started by hand, without the launcher, is the vendor's own question. Each integration says which
files its harness reads, so the core names none.

Each integration also says which directories its arguments name (`codex --cd`, `claude --add-dir`,
`agy --add-dir`, the one argument of `opencode`), and the launcher asks for each of those in a dots.
An argument it cannot parse is not guessed at. Neither is a file named to be loaded
(`--settings`, `--mcp-config`, `--plugin-dir`), a variable of the environment, or the directory a
resumed conversation returns to.

## Decisions taken while building `uze-dots`

The plan was silent on these. Each can be changed without moving data.

- **Who knows the paths.** The crate is handed the directory of the solutions, the record and
  the locks. `UzeHome` names them (task 2.2).
- **A name is ASCII**: letters, digits, `-`, `_` and `.`, up to 100, no leading `.` or `-`, no
  trailing `.`, and no Windows device. The file is shared, so the strictest platform decides.
  Two projects that differ only by case are refused, and `next.js` is a name. Marketplaces and
  plugins keep the rule they have.
- **An address is HTTPS or SSH**, or plain HTTP to this machine, as `uze add` already has it. A
  local path, `file://`, `git://`, a transport helper, a query and any credential are refused,
  and a refusal never repeats a credential. It is kept as written and compared reduced.
- **One repository is one project of a solution.** Declaring it under two names is refused, since
  a clone would have no single answer.
- **The marketplace built into UZE has no `git`**, as in `agents.yaml`: `uze:` lists plugins alone.
- **Bounds.** `dots.yaml` is at most 256 KiB, is a file inside the solution once links are
  followed, and has no YAML alias. Past the parser's strict limits it is refused.
- **An edit is checked before it is written.** The result has to read back as the change asked
  for and nothing else. Otherwise the file keeps its bytes and the person is asked to edit it.
  Where a marketplace is declared already, adding a plugin never changes its source.
- **A busy solution is refused after two seconds**, not waited for: the other command may be
  cloning for minutes. So the second of two `uze install` says to run again.
- **A record that does not read is never set aside**, unlike others: nothing can say again where
  a person keeps their clones. It is named, left as it is, and nothing is recorded meanwhile.
- **`dots.yaml` is read under the record's lock**, and a project is declared there before its
  clone is recorded. In the other order, a launch in between would take the clone out.
- **A solution whose directory is gone holds no clone**, so another may take it. What nobody took
  stays recorded, should the directory come back.
- **A clone holds its own `.git`.** A submodule, a bare repository and a Git directory kept apart
  are none, as for the rules engine and the workspace's checkouts. A worktree named by a person
  is recorded as its clone.

- **A clone is never forgotten because the file says less.** `dots.yaml` may be read empty, half
  written or at an older commit. A project it stops declaring moves to `undeclared`, beside
  `projects` in the solution's entry, and belongs to nothing there: whoever asks where a checkout
  belongs, the rules engine included, reads `projects` alone. It returns when the project is
  declared again and the clone is of the repository declared. Any solution may take the clone meanwhile, which removes it from there.
- **One directory has one name.** Another name for a recorded solution, by a link or by case, is
  refused and names the first. When the first no longer leads there, the directory was renamed
  and the clones follow it.
- **No clone is recorded inside the directory of the solutions**, whether or not the solution it
  is in was ever recorded.

- **A clone is its project's by its remote, not by its name.** Any remote of the clone may be the
  declared one, so a person who works from a fork keeps the team's as a second. It is compared as
  the clone spells it, and after this machine's `insteadOf`. A project declared for another
  repository loses its clone to `undeclared`, whether its `git` was edited or it left and came
  back. Once the clone's remote is corrected, the next command or launch gives it back. A clone
  that is not there to be asked stays as it was.
- **A project is declared by `origin`**, or by the only remote there is. A credential in the clone's
  address is left out of `dots.yaml`.
- **Each project is in one of four places**: cloned, gone from where it was, a clone of another
  repository, or not cloned. A caller asks whether a clone may be recorded before it writes
  `dots.yaml` (`ClonesRecord::admits`), and a clone another solution holds is the one refusal a
  second clone answers.
- **`init` makes the repository beside its place and renames it**, so a failure leaves no solution.
  `add` clones the same way, prepares an empty repository there, and refuses one with commits and
  no `dots.yaml`.
- **Not shared** is a change not committed, or a commit on any branch or tag, detached or stashed,
  that no remote is known to hold. A tag fetched for a commit its remote has on no branch counts
  too, since Git does not say where a tag came from. A remote inside UZE's home holds nothing, as it
  leaves with the home. A file marked `skip-worktree` or `assume-unchanged` is compared with the
  index when it is there. What Git ignores is told apart, for the purge.
- **A submodule is asked the same**, at any depth. What does not answer is an error. So is a
  repository under `.git/modules` that is checked out nowhere, since nobody can say what of it
  matters.

## Decisions taken while building the verbs

- **People read "dots".** "Solution" is the code's word for one of them, and no message says it.
- **In a dots' own directory** the package verbs act on `dots.yaml`, and `-m` is still the machine
  alone. The plugin built into UZE is declared nowhere. A marketplace only this machine has is
  refused, since nobody else could reach it. `remove` leaves the plugin on the machine.
- **Plugins install one at a time**, each failure said alone. A command that left something out
  exits 1.
- **A clone is made where the others are** when they share a folder. Otherwise the person is
  asked once. A clone already in that folder with the declared remote is used. Another repository
  of that name is said and never cloned over. A folder inside the dots is refused before cloning.
- **`project add`** takes the dots from `--dots`, or from the directory it runs in. With neither it
  is a usage error that names them. An address is cloned before it is declared, so one that does
  not answer leaves the file as it was. Given the address of a project whose clone is gone, it
  clones it again, beside the others or where it was, which is the way out with no terminal.
- **`marketplaces:` stays with its comments** when its last entry goes, as `init` writes it.
- **`init` removes what it made** when the project cannot be declared.
- **A launch is never stopped by `dots.yaml`**: one that does not read starts on the record as it
  was, and `uze status` names it.
- **R6 is asked in the dots' own directory and its worktrees**, by the launcher, before anything
  else it does. What the person told Git to ignore (`.git/info/exclude`, their global excludes) is
  not asked about. What the repository's `.gitignore` names is, since whoever wrote it wrote the
  rest. An agent, a pane that
  belongs to one and a launch with no terminal are refused. The yes is a digest for each file, in
  the dots' entry of the clones record.
- **What each harness loads is measured.** The Lab traces which paths of a directory a release looks
  for, and fails on one its integration does not name. Where a harness lists a directory, the
  integration names it whole, since a trace shows no name it would only meet there.
- **Below the directory it starts in**, only Claude Code was seen to load anything, the skills of a
  directory it reads a file in, so those are asked about from above. That trace is of one read and
  one turn. What a harness loads from below at another moment, such as an edit or a delegated
  agent, is not known, and is a limit of R6.
- **A purge never deletes what nobody was shown.** Every entry of `dots/` is looked at, and one
  that is not a repository, has no valid name or does not answer blocks it. An empty one and a
  `.DS_Store` are nothing. What a cut off `init` or `add` left is said with the command that clears
  it. A link loses only the link. Files Git ignores are named in the plan and go with the person's yes to it; `--yes` alone
  refuses. The check runs again under the lock, and nothing the plan did not name is lost.

## Open requirements

- **`dots.yaml` and the clones record from end to end.** The proof of concept's scene
  wrote the record by hand, and no command read a `dots.yaml`.

## Order

After `remove-agents-lock` and `marketplace-surfaces`, because `dots.yaml` has no lock
and declares plugins alone. `keep-agents-md-the-operators` and
`vendor-stores-and-uninstall` were archived by `remove-agents-lock` 1.1. The first
modifies "A directory is a project only on evidence", and this delta starts from its
text. The second puts `machine-uninstall` in main, and this change then gains `MODIFIED`
deltas for "Purge removes every trace by receipt", which a solution may now stop, and
"The installers delegate to uninstall", which shows the refusal.

`~/.uze/dots/` and `uze dots` wait on the name: another surface of UZE still uses it,
and pull request #440 changes that.

## Diagrams

`containers.mmd`, `system-context.mmd` and `crate-layering.mmd` gain the solution
and `uze-dots`.

## Candidate ADRs

None beyond ADR-063, which already decides the location and the record.

## Risks / Trade-offs

- [UZE's home now holds work nobody else has] → the authored tier, R1, and a status
  that names what was not pushed.
- [A build older than this one purges the home without checking] → named in the
  release notes. An earlier binary does not know the directory.
- [A clone is moved or deleted] → it is named as missing, asked for, and accepted
  only with the declared remote.
- [Two solutions on one machine disagree about a plugin] → accepted in ADR-063.
  The disagreement is named (`plugin-convergence`).
- [Two solutions share a project] → two clones, which D4 says and the disk pays.
- [A shared solution carries a harness's own configuration] → R6.
- [Until `retire-agents-yaml` a project in a solution still has an `agents.yaml`] → it
  is read as today, and nothing in `dots.yaml` contradicts it, because D8 refuses what
  would.

## Migration Plan

Additive. Nothing reads a solution until somebody makes one, and an earlier binary
ignores the directory.

## Open Questions

- Whether a project whose remote was renamed where it is hosted is recognized, or
  the person edits `dots.yaml`.
