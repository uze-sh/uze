## Why

A solution says which projects a team works on together (`add-dots`), and the workspace
opens one as a space (`open-solutions`). Splitting a
piece of work across them is still the person's: they start each agent, copy the
task into it, watch for the one that is waiting and answer it. An agent can do
that coordination, if it can start others within limits the person sets and read
what they report.

## What Changes

- **A maestro** is the one agent of a solution's space. It comes with the space, asked once
  for its harness, and nobody opens another agent there by hand: `new` becomes `add`, for
  repositories. It starts with the space each time, in its
  last conversation, and stops with it. It works in the solution's own directory, `~/.uze/dots/<name>/`. It reads the projects, wherever they are
  cloned, splits the work and follows it. It never edits code. `AGENTS.md`, the skills
  and the agents there are its own, and no worker's.
- **A worker** is an agent the maestro asks for in one project. It always works in a
  worktree of its own from the project's pool, like every other isolated agent, and
  follows that project's instructions. It runs headless, and UZE keeps its state in a
  record with a guarded lifecycle.
- **UZE starts it, outside the maestro's harness.** The maestro's command records a
  request. A small UZE process, one per solution, in a pane of the terminal server that
  no client lists, reads the requests, takes the checkouts and starts the harnesses.
- **`uze agent team`** is the grammar for the agents one started: `add`, `list`, `show`,
  `wait` and `answer`. `uze agent work` gains `done` and `waiting`, and its `split`,
  `join` and `list` stay as they are.
- **Limits.** A worker edits in its checkout, commits, and runs the project's approved
  commands, and nothing else. The first worker of a solution needs the operator's
  grant, and at most eight run at once unless the person's `config.toml` says otherwise.
- **Delivery is the one of today**, and signs a worker's commits where commits are signed
  (`sign-delivered-commits`). Work is held back when the repository's configuration, hooks or
  `info` changed while the worker ran. A branch that moved meanwhile is shown, and holds nothing. UZE pushes, and the person opens the request.
- **The team is on screen**: each worker under its maestro in the sidebar, with the maestro's
  second line summing it up. Selecting one gives its status, diff, review and delivery, as any
  agent's, and a read-only record of it in the pane.
- **A dots is open or closed as a whole.** Leaving the workspace stops nothing. Closing the space
  stops the maestro and its workers, and keeps their checkouts, records and conversations. UZE
  never starts a worker again by itself.
- **What needs the person is one line above the maestro**: a command to approve, a
  worker to answer once the maestro stopped, work held, a worker to recover, work to deliver.
- **The harness's own subagents** stay allowed, for reading and research. They
  carry the maestro's instructions and none of the project's, so they never change
  a project.

What is UZE's is deterministic once asked for: the checkout, the start, the record,
the screen and the outcome. Whether to delegate is the model's choice, so what UZE
does is close the wrong paths and name the right one.

Left for `ask-finished-workers`: one more turn for a worker that finished. Until then a click on
its status opens a shell in its checkout.
Left for `extend-maestro`: the detailed history of a worker, a drawer of the team by request,
and a worker on another harness than its maestro's.
In none: publishing several repositories at once, messages between workers, roles a portable agent declares, a worker with no
checkout, and taking over a worker's session.

The eighth of the ten deliveries of ADR-063. It replaces the maestro half of the
earlier `add-dots-and-maestro` proposal, whose maestro ran in the root of a
repository holding the clones and started its workers itself.

## Capabilities

### New Capabilities

- `agent-team`: the maestro, its workers, `uze agent team`, `work done` and
  `waiting`, who starts a worker, what it may do, the lifecycle, answers, and where the
  team is seen.

### Modified Capabilities

- `agent-context-channel`: a maestro is given the map of the projects and the checkouts that
  exist in them; a worker's task travels with its launch.
- `agent-isolation`, `recent-work`: a worker has no pane, so its record says when it ended,
  and recent leaves it out while it stands under its maestro.
- `space-groups`: a solution's space comes with its maestro and stops as a whole, and `add` takes the place of
  `new`; closing it names the workers that stop.
- `space-overview`: how many workers run at once, set on this machine.
- `status-actions`: with a maestro in front the strip reads the solution's own repository.

## Impact

- `uze-workspace`: the worker's record and lifecycle, the requests, the cap and the
  grant; what is compared around a worker's turn.
- `uze-application`: the team service, used by the CLI, the client and the process that
  starts workers.
- `uze-terminal`: a pane its clients are told not to list. Nothing of agents.
- `uze-integrations`: per harness, the headless turn with its posture, and the resume.
- `src/cli`, `src/ui`: the verbs, the maestro's row, `add`, the team in the sidebar, a
  worker's record, and the line above the maestro's pane.
- The launch instructions, the docs reference, journeys, the Lab's probes and the
  `cli-commands` rule, for the new verbs.
