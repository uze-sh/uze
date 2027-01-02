# What a team shares is a Git repository in UZE's home, and its projects stay where they are

Status: Accepted
Supersedes in part: [016](016-project-agent-environment.md) (`agents.yaml` and `agents.lock` in the project), [054](054-scope-is-reported-not-positional.md) (a project's files maintained by the root verbs)

Built in part: `agents.lock` is gone (`remove-agents-lock`). Each other part,
and each other supersession above, takes effect when the change named under
Consequences lands.

## Context

UZE asks a repository to carry its files: `agents.yaml`, `agents.lock` and
copies of every declared plugin's rules. Not everyone who works in a repository
uses UZE, so people avoid committing them, and then nothing is shared. **A
project's repository should not have to carry UZE's files.**

Work also spans repositories. Which ones belong together, which plugins a team
uses and how its agents deliver are shared by a team and belong to none of its
repositories.

Two habits had stopped paying for themselves. A plugin is installed once per
machine, in one version, so a lock in each project could only be a floor: two
projects locking two revisions never got two. And `uze add` installed
extensions, which no harness reads and only the workspace runs, through a
pipeline made for what harnesses read.

## Decision

**UZE is three tools over one machine, and what a team shares is a Git
repository at `~/.uze/dots/<name>/`. Where its projects are cloned is each
person's own business, and is never in it.**

- **`uze`** is the package manager: plugins, marketplaces, harnesses.
- **`uze workspace`** is where agents run, and the only place an extension is
  installed, because it is the only thing that runs one.
- **`uze dots`** makes and brings a *solution*: the repository a team shares,
  and the projects it names. *Solution* is the word of these documents. What a person
  reads, on screen or in a command, says `dots`.

```
~/.uze/
  dots/acme/             a Git repository the team shares
    dots.yaml            plugins, projects by remote, workspace settings, specs
    AGENTS.md            for the maestro
    .agents/             rules for everyone, skills and agents for the maestro
  state/clones.json      where this machine has each project; never shared
  config.toml            this person's preferences

~/src/back/              a clone, wherever the person keeps it,
~/work/front/            which holds nothing of UZE's
```

1. **One file, `dots.yaml`.** It replaces `agents.yaml`. The operator decided on one flat
   list of plugins per solution, with none per repository, because they are installed per
   machine. Workspace settings apply to every project, with exceptions under a project. What
   depends on a machine, such as how many checkouts a project may have, is not among them.
   Specs are named by pointer. It never holds a path of somebody's machine.
2. **Where the clones are is a record of the machine**, `state/clones.json`. It is
   also what says a checkout belongs to a solution: no directory is climbed to
   find out. A solution made in an existing project references that clone and
   moves nothing. One somebody shared clones its projects into a folder the
   person names, as `git clone` does. One clone belongs to one solution: a project two
   solutions share is cloned twice.
3. **No lock anywhere.** A marketplace's `ref:` is the pin.
4. **Extensions leave `uze add`.** One marketplace has two lists, plugins and
   extensions. A solution recommends extensions and never installs them.
5. **The maestro is born in the solution's directory.** `AGENTS.md`, the skills and the
   agents there are its own. It reads the projects, coordinates and never
   edits code. A worker always runs in a worktree of its own of one project, started by a
   UZE process of that solution and not by the maestro's harness, and follows that
   project's own instructions, inheriting none of the maestro's. It commits unsigned, UZE
   signs when it delivers and pushes, and the person opens the request.
   A space of the workspace is either free, with agents a person opens, or a solution's, where
   the maestro is the one agent a person talks to. A solution has one maestro at a time, and
   its workers are the solution's, so each launch of it finds them. A solution is open or closed
   as a whole: leaving the workspace stops nothing, closing its space stops the maestro and the
   workers and keeps their work, and opening it brings the maestro back to its conversation. UZE
   never starts a worker again without being asked.
6. **A rule applies where it was put**, as the operator decided:
   - *the person's*: those of plugins installed with `uze add` apply in every checkout of no
     solution, and never inside one;
   - *the solution's*: the files directly under its `.agents/rules/`, and those of the plugins
     `dots.yaml` declares, apply in all its projects and to the maestro;
   - *the project's*: its own `.agents/rules` always apply there.

   The project's come first, then the solution's, then the plugins'. All are added and none
   replaces another. A plugin's are read from where UZE has it installed, the record of the
   clones names the folders, and nothing is copied into a repository. Handwritten personal
   rules go in each harness's own file, and UZE has no folder for them.
7. **Changes are read from the agent's checkout.** UZE records each checkout it makes and for
   which agent, so a change is its checkout's agent's, measured by Git and shown where that
   agent or worker is selected. In a solution every agent has a checkout of its own. There is
   no list of changes across repositories.

### Rejected

- **A hidden `.dots/` in the folder that holds the projects.** It keeps the shared
  files in sight, and a deletion of UZE's home cannot reach them. But it asks a
  person to gather their clones under one folder, so a project already cloned has
  to move or be named in a second, unshared file; finding the solution means
  climbing directories; and nothing lists the solutions a machine has. A folder
  above the projects is also read by some harnesses (see the last row below).
- **Clone paths in `dots.yaml` or `config.toml`.** The first is shared, and a path
  is not. The second is the person's own text, and the rules engine, a shell
  script, cannot read it.
- **`agents.yaml` kept in projects**, alone or beside `dots.yaml`. It is the
  file people avoid committing, and two places for one decision need a rule for
  which wins.
- **`agents.lock` as a floor.** It raised an old machine to a revision and
  promised a reproduction that one version per machine cannot give. An explicit
  `uze update` and a `ref:` say both things plainly.
- **The maestro in a folder above the projects.** In a first proof of concept
  nothing of the solution's reached it there on the three harnesses measured, and
  its files left loose in that folder reached the workers on two.
- **Workers as the harness's own subagents.** They carried the maestro's
  instructions and nothing of the project's on all four harnesses.
- **Plugin rules copied**, into each repository or into the solution. A copy per
  repository is exactly the file this decision removes. One per solution was measured
  first, and it is one more thing to keep in step with the installed plugin.
- **The solution's own rules for the maestro alone.** A team's one-line convention would
  need a plugin to reach its projects, and `AGENTS.md` already holds what is the maestro's.
- **The person's own rules inside a solution.** Two people on one team would have agents
  that follow different conventions in the same project.
- **A worker in a clone of its own that borrows the project's objects** (`git clone
  --shared`). It is the measured alternative to a worktree, and it leaves nothing of the
  person's clone writable. It needs its own guard, record, collection and way back for the
  work, so it is taken up if a worktree proves not enough.
- **One clone in two solutions**, with the one meant named for each checkout. It was
  measured and it worked, at the price of a state in which a project gets nothing, a
  question when an agent starts and a record to collect. A second clone costs disk.
- **A list of a solution's changes by repository**, with one act to publish them all. It was
  specified and not built: each worker already stands in the sidebar with its project and its
  mark, and is reviewed and delivered from there.
- **Agents opened by hand beside a maestro.** The maestro would not know of their work, and one
  list would hold two ways of working. The free space is where that is done.
- **Observing what each agent touches**, to find changes anywhere. It needs a hook per
  harness with its own gaps, a trust answer given on the person's behalf in Codex and
  contents copied before each write, and no kernel mechanism does it on every platform.

### What the proof of concept measured

The Conformance Lab ran the real binaries against its synthetic provider
on Linux, at the versions `conformance/evidence/` names: Claude Code 2.1.358, Codex
0.180.0, OpenCode 2.6.7 and Antigravity CLI 1.6.7. The experiments
and the rules engine they ran are a prototype that is not in main; what each delivery
builds is proven again by its own Lab check. The solution was under UZE's home, the projects
were far from it, and the scene wrote `clones.json` by hand. The rows on the solution's
rules, the installed plugin and the person's own are one run per harness,
with nothing copied; Antigravity's by hooks are told below.

| | Claude Code | Codex | OpenCode | Antigravity |
| --- | --- | --- | --- | --- |
| Maestro: its instructions, skill, agent, always-on rule | yes | yes | yes | yes |
| Maestro: its glob rule | yes | yes | yes | no |
| Maestro: anything a project authors | no | no | no | no |
| Maestro: reads a file of a distant project | yes | yes | yes | yes |
| Worker: its project's instructions, skill, agent, always-on rule | yes | yes | yes | yes |
| Worker: its project's glob rule | yes | yes | yes | by hooks |
| Worker: the maestro's `AGENTS.md`, skills or agents | no | no | no | no |
| Worker: the solution's own always-on and glob rules | yes | yes | yes | by a file and by hooks |
| Worker: a glob rule of the solution's plugin, read where it is installed | yes | yes | yes | by hooks |
| Worker: a rule of a plugin only the person installed | no | no | no | no |
| Maestro: the solution's plugin's rule, and not the person's | yes | yes | yes | not measured |
| Agent in a repository of no solution: the person's plugin's rule, and nothing of the solution | yes | yes | yes | not measured |
| The same, its project in two solutions and none named (a variant not used) | no | no | no | not applicable |
| The same, one named: only that one's (a variant not used) | yes | yes | yes | not applicable |
| Maestro's files loose above the projects, seen by a worker | `AGENTS.md` | nothing | the skill | nothing |

- Antigravity by itself applied no glob rule at all, in a solution or out of one
  (google-antigravity/antigravity-cli#1349). Two hooks in the directory added to its launch
  made the same engine serve it: one asks after a tool call and keeps the answer, the other
  hands it over before the next model call. Three runs alike, headless and signed in; without the hooks none arrived. Hooks run only while signed in.
- Always-on and on-demand rules reached its worker as real files in that directory. A
  symbolic link there to the solution's rule did not. The scene wrote the directory's rules
  and hooks; UZE does not yet.
- Adding the projects to the maestro's session (`--add-dir`) loaded their
  instructions into it on Antigravity and not on Claude Code. Neither needed it to
  read them.

With real models, on Linux alone, on a small stand-in for the command that starts a
worker, one request and one valid round per harness. The service was a loop outside the
harness, which watched a directory the command wrote requests to:

| | Claude Code | Codex | OpenCode | Antigravity |
| --- | --- | --- | --- | --- |
| Two workers started by a service outside the harness, each in its checkout, using its project's own skill and committing | yes | yes, once the clone's whole `.git` was writable to it | yes | yes |
| Workers started as children of the maestro's shell | yes | no checkout was made | yes | no checkout was made |
| The harness's own subagent: whose instructions it had | the maestro's | the maestro's | the maestro's | the maestro's |

Then, with the same stand-in and the request given only to the maestro:

| | Claude Code | Codex | OpenCode | Antigravity |
| --- | --- | --- | --- | --- |
| The worker asks and ends its turn, is answered, and its same session goes on and commits; asked again after that, it recalls its first turn | yes, one round | yes, in one of four rounds | yes, one round | yes, one round |
| A write in a project refused: by the file tool, by the shell, by a native subagent | yes | yes | yes, with a shell allowed only `echo` | yes, and a headless turn ends at its first refusal |

Of Codex's other three rounds, two proved nothing: the worker could not run the command
that registers its question, and in one of them the maestro had also put an invented value
in the task. In the third the question, the answer and the resuming worked, and the commit
failed because its sandbox does not reach the key that signs it. Writes were measured in
one round per harness, against a launch with no refusal, in which all of them wrote. What
was refused is a write in a project. Refusing the maestro's writes to the solution's own
`.agents/` and `dots.yaml` was not measured, nor was a worker that builds or tests, nor
anything with a real model on macOS or Windows.

What a worker may write of the person's `.git` was measured apart, in the sandbox of Codex
0.174.0 on Linux, with no model. In a worktree with only the objects, the branches under
`agent/`, their logs and the worktree's own folder writable, it commits, and hooks, config
and `main` are refused. A repository whose refs are a reftable has no such folders. In a clone of its own that borrows
the objects it commits with nothing of the person's clone writable, and UZE fetches the
branch from outside.

One round shows that it can work, not how often it does. Why the children of the
maestro's shell failed on two harnesses was not established.

## Consequences

Nobody has to commit a file of UZE's to a repository others share, nobody moves a
clone, and a solution of one project is as valid as one of ten. A rule change is
reviewed once, in the solution or where the plugin is written.

Costs accepted:

- **UZE's home now holds work nobody else may have.** `dots/` is the person's
  own, so uninstalling keeps it, no sweep enters it, and a purge has to refuse
  while something in it was not pushed.
- The shared repository is in a directory people do not open by habit, so UZE has
  to say where it is and when it has a change to commit.
- A clone that moves is lost to its solution until the person says where it went.
- A project two solutions share is cloned once for each.
- Two solutions on one machine share its plugins, in one version each.
- Two machines can hold different revisions of a plugin, until each updates or
  the marketplace pins a `ref:`.
- Settings for a project outside any solution live in the person's own
  `config.toml`, which UZE syncs to no other machine.
- Changes an agent makes outside its own checkout are not shown.
- A solution's projects start every agent in a checkout of its own, and a team cannot declare
  otherwise. It costs the files Git does not track and a cold first build. Settings follow the
  project and not the space, so who wants to work in the clone itself uses one no solution has
  recorded.
- A worker shares the `.git` of the person's clone. UZE compares its configuration, hooks
  and branches around each turn: a change in the first two holds the delivery until the person goes
  on, and a branch that moved is shown. What a worker's launch does not restrict is stated on the maestro's page in
  the docs.
- A project that wants its agent settings beside its code is not served. UZE's
  own repository is one: its settings move to the operator's `config.toml`, or to a solution.

The parts land in this order, each one pull request and one change:
`remove-agents-lock`, `marketplace-surfaces`, `add-dots`, `add-solution-rules`,
`retire-agents-yaml`, `open-solutions`, `sign-delivered-commits`, `add-maestro`,
`ask-finished-workers`, `extend-maestro`. `sign-delivered-commits` depends on none of them and
may land at any time before `add-maestro`. No release is cut from `open-solutions` until
`ask-finished-workers` lands.
`agents.yaml` leaves only with `retire-agents-yaml`, in the release that gives its
settings another home. One question to the person moves a project's file to their `config.toml`
and removes it, and UZE commits nothing.

Each part removes what it leaves unused, in the same delivery: no module, verb,
test or page waits for a later cleanup. What reads files an earlier release left on
a machine is not unused. It is an `Earlier` entry that says when it goes.

The name `dots` waits on a name already in use elsewhere in UZE, handled in
pull request #440.

Source changes: openspec/changes/remove-agents-lock/,
openspec/changes/marketplace-surfaces/, openspec/changes/add-dots/,
openspec/changes/add-solution-rules/, openspec/changes/retire-agents-yaml/,
openspec/changes/open-solutions/, openspec/changes/sign-delivered-commits/,
openspec/changes/add-maestro/, openspec/changes/ask-finished-workers/,
openspec/changes/extend-maestro/
