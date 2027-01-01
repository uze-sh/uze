## Context

See proposal.md for why, and ADR-063. After `add-solution-rules` a solution has its
plugins, its projects and its rules. A project still takes its settings from its own
`agents.yaml`, which also still declares plugins where there is no solution.

- `config.toml` already has `[projects."<path>"]`, holding `label`.
- A project's commands wait for the operator's approval, a record per project
  over the exact lines (ADR-055).

## Goals / Non-Goals

**Goals:** no file of UZE's in a project; a person with one repository loses nothing,
and can later share what they have; one precedence, said where each value is shown.

**Non-Goals:** a personal override of a team's setting; syncing `config.toml`; deleting
anything in somebody's repository.

## The files

```yaml
# ~/.uze/dots/acme/dots.yaml, what this change adds
projects:
  back:
    git: git@git.example.com:team/back.git
    target: develop          # an exception, only when needed
workspace:                   # every project
  delivery: push
  recommends: [board@acme]
  actions:
    on_change: Commit with the git:commit skill.
```

```toml
# ~/.uze/config.toml: this person's preferences, for projects in no solution
[workspace]
delivery = "push"

[projects."/home/me/src/tool"]
target = "develop"
```

## Settled decisions

### D1. One file, sections by owner

`marketplaces:` and `projects.<name>.git` are the package manager's and the
dots's; `workspace:` and the exceptions are the workspace's, carried unread as in
`agents.yaml`, so a mistyped setting never fails `uze install`.

### D2. `agents.yaml` leaves with its replacement

It stops being read in the release that carries it over, and not before.

### D3. Nothing of UZE's in a project

Checkouts of agents stay under `.worktrees/` in the project's clone, kept out of
its `git status` as today. Everything else UZE has to say to an agent goes
through its launch or the rules engine.

### D4. A file left behind is named, and nothing is deleted or asked

`agents.yaml` and rule copies are in the project's Git. Once what they say was carried,
or nobody wanted it carried, they are inert. One `Earlier` entry each names them, as
`remove-agents-lock` does with the lock. Committed copies are still rules in an open
format, and the engine goes on handing them over as the project's own.

### D5. In a solution every agent has a checkout of its own

Decided by the operator. A solution is work over several repositories at once, often by
several agents in one. In the clone itself nothing is isolated, no work is anybody's and
nothing is delivered. So `dots.yaml` has no `worktree`, for the solution or for a project: it
refuses the key and says why. Outside a solution the setting stays as it is, `manual` unless
the person says `always`.

*What a person does who wants otherwise.* Opening the project in a free space changes nothing,
because settings follow the project. They work in another clone of it, one no solution has
recorded, which takes their own settings; or they take the project out of the solution. A
shell in the clone, and a harness started there by hand, are theirs as always.

*Cost:* a new checkout has no file Git does not track, such as `.env`, unless `link` or
`setup` brings it, and its first build is cold. A project that was fine with no settings can
need some. An agent's first launch says what was left out.

`uze dots init` in a project says that its agents will now start in a checkout of their own,
and that a `worktree` the project declared is not carried.

### D6. What belongs to a machine is the person's, in a solution too

Decided by the operator. How many checkouts a project may have (`slots`) and for how many days
an unused one is kept (`idle_days`) depend on a disk, not on a team. `dots.yaml` refuses both,
naming `config.toml`, and every project takes them from there: its own table, then
`[workspace]`. They are the only settings of `config.toml` that reach a solution's project.
`init` offers the ones a project declared to `config.toml`.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator. The specs and tasks
are written as if accepted.

### R2. One precedence, and never two files for one project

In a solution: the project's exception in `dots.yaml`, then its `workspace:`, then
UZE's default, D6 apart. Outside one: the project's table in `config.toml`, then its
`[workspace]`, then UZE's default. A personal default that silently changed how a
team's project delivers would be the surprise this file exists to remove.

Commands in `config.toml` wait for approval like any other, since an agent can
edit that file too.

### R3. The Settings section

The form edits one thing at a time, and what it edits is where the person stands. No control
asks whether a change is for this project or for all, and no column says where a value came
from: a value that is inherited is dim, one declared here is not, and `d` on a key gives it
back. On an item of a list `d` removes the item, as today.

- *A project alone*: today's form, for that project, in its table of `config.toml`. The drawer
  says where the key is saved and links to the defaults for all the person's projects, the same
  form over `[workspace]`.
- *A solution*: a list at the left with the solution's defaults, then each project with how many
  exceptions it has. The form edits the row chosen: `workspace:` or the project. Seen from an
  agent in one of its projects it opens on that project, and the link leads to the list.
- *`Only on this machine`*: the group of D6, apart from the rest, which says it is not in
  `dots.yaml`. On the defaults row it writes `[workspace]`, which the person's other projects
  take too, and the drawer says that.

It says when `dots.yaml` has a change nobody committed, with the file's path, since that directory is
one people do not open by habit. Committing it is the person's: UZE commits nothing in a solution.

### R4. Carrying the earlier configuration

In a project, `init` proposes what the project already has: its `agents.yaml`, and
its table in `config.toml`, which wins where both say something. It shows what it
would write before writing. Personal defaults from `[workspace]` are offered
apart, because a taste is not a team's rule. A marketplace declared by `path:` is
carried as its repository's remote, and named when it has none.

`add` and `install` do not carry an `agents.yaml` of a project that enters: the
solution already decided. They name it.

### R5. `uze agent artifacts check` takes directories

Today it finds them through `agents.yaml`, which CI has because it is in the
checkout. With nothing in the checkout, a pipeline says where to look.

## Order

After `add-solution-rules`, which gives a solution's plugins another way to bring rules
before the copies stop. Of `project-agent-environment`, archived by `remove-agents-lock`
1.1, this change takes the `agents-manifest` capability and the requirements about a
project's desired state, and it gains the `REMOVED` and `MODIFIED` deltas for what that put
in main. Its tasks 11.2 and 11.4 to 11.6, a policy popup over `agents.yaml`, are void. The
same goes for the copies of `plugin-rules`, and for the one line of `machine-uninstall` that
names `agents.yaml`. `keep-agents-md-the-operators` modifies three requirements modified or
removed here, and these deltas start from its text.

## Diagrams

`core-components.mmd` loses the manifest. `system-context.mmd` and `containers.mmd` lose
the project's file. `install-sequence.mmd` clones.

## Candidate ADRs

None beyond ADR-063.

## Risks / Trade-offs

- [A team already committing `agents.yaml` has to move] → `init` carries it, and
  an unread `agents.yaml` is named wherever it is found.
- [A pull of the solution brings a new command] → it waits for approval.
- [A team wants one project without worktrees] → it is not offered (D5), and a second clone is
  what there is.
- [The personal defaults are changed from inside a solution] → the drawer says whom they reach.
- [A lone project loses a plugin's rules on a new clone] → a plugin only
  `agents.yaml` declared has nobody on record as asking for it, so once its copies are no longer
  written the person runs `uze add` (`add-solution-rules`, D5), and the report that says
  which plugin and what to run.
- [The largest removal of the ten] → its inventory is section 6, and it moves before it
  deletes.

## Migration Plan

One release. An `agents.yaml` left in a project stays as an unread file, so an earlier
binary keeps working in it: rolling back loses nothing that was not moved.

**An act of the operator, outside the pull request:** this repository's own `agents.yaml`
says how its agents deliver. Before the release is used on it, the operator makes a
solution for it, or carries the file to `config.toml`, and then removes the file in a
commit of its own. `make artifacts` takes directories by then, so nothing in CI reads it.

## Open Questions

None that block the work.
