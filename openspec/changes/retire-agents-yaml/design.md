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

### D5. In a solution, `worktree` is `always` unless declared

Decided by the operator. A solution is work over several
repositories at once, often by several agents in one. In the clone itself nothing is
isolated, no work is anybody's and nothing is delivered, so that is the choice to declare:
`worktree: manual`, for the solution or for one project. The workspace shows which applies
and where it comes from, the built-in default included. Outside a solution the default stays
`manual`.

*Cost:* a new checkout has no file Git does not track, such as `.env`, unless `link` or
`setup` brings it, and its first build is cold. A project that was fine with no settings can
need some. An agent's first launch says what was left out.

`uze dots init` in a project says it when the project enters: its agents will start in a
checkout of their own, and `worktree: manual` under the project or under `workspace:` is how to
declare otherwise.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator. The specs and tasks
are written as if accepted.

### R2. One precedence, and never two files for one project

In a solution: the project's exception in `dots.yaml`, then its `workspace:`, then
UZE's default. Outside one: the project's table in `config.toml`, then its
`[workspace]`, then UZE's default. A personal default that silently changed how a
team's project delivers would be the surprise this file exists to remove.

Commands in `config.toml` wait for approval like any other, since an agent can
edit that file too.

### R3. The Settings section

It writes to `dots.yaml` or `config.toml` and names the file. A switch says what a
change reaches: this project or all. It says where each value comes from, and that
`dots.yaml` has a change nobody committed, since that directory is one people do
not open by habit.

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
- [A lone project loses a plugin's rules on a new clone] → a plugin only
  `agents.yaml` declared has nobody on record as asking for it, so once its copies are no longer
  written the person runs `uze add` (`add-solution-rules`, D5), and the report that says
  which plugin and what to run.
- [The largest removal of the eight] → its inventory is section 6, and it moves before it
  deletes.

## Migration Plan

One release. An `agents.yaml` left in a project stays as an unread file, so an earlier
binary keeps working in it: rolling back loses nothing that was not moved.

**An act of the operator, outside the pull request:** this repository's own `agents.yaml`
says how its agents deliver. Before the release is used on it, the operator makes a
solution for it, or carries the file to `config.toml`, and then removes the file in a
commit of its own. `make artifacts` takes directories by then, so nothing in CI reads it.

## Open Questions

None beyond R1.
