## Why

A solution exists on disk (`add-dots`) and its projects take its settings
(`retire-agents-yaml`), but the workspace still starts from one directory at a time. A
person working across `front` and `back` opens each, and answers what each needs in the
agent that happens to be in front.

## What Changes

- **The workspace opens a solution as a space**: one this machine has, or one somebody
  shared, by URL. Its steps are shown, and one that fails is retried alone. A new agent
  there is offered the solution's projects.
- **A space's changes are listed by repository.** For each project the solution declares
  and this machine has, the list shows the checkouts UZE made of it, each with the agent it
  was made for, and the clone itself. The solution's own repository is listed too, and a
  clone that is no longer where it was shows as missing. UZE knows where to look because the projects are
  declared, and whose a checkout is because it made it: Git measures, and nothing
  watches an agent.
- **What a repository needs goes to its checkout's agent.** A commit, a conflict or a
  failed check is sent to that agent, resumed if it ended. Where a change has no agent,
  UZE offers to start one. Each repository is delivered alone.
- **A solution's specs are read where they are**: `specs:` in `dots.yaml` points to
  directories of the solution or of its projects.

Not in this delivery, nor planned: finding what an agent changed in a repository no
solution declares, or outside any repository (design.md, D5).

The sixth of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

- `space-changes`: a space's changes by repository, whose each is, and acting on one.

### Modified Capabilities

- `space-groups`: a solution is opened as a space, with its steps shown, and its
  projects offered to a new agent.
- `spec-surface`: a solution's specs.
- `dots`: the `specs` section.

## Impact

- `uze-workspace`: the optional solution of a space in the persisted workspace.
- `uze-application`: opening through the dots service, the read model of a space's changes,
  the routing of an instruction, resuming to answer.
- `uze-dots`: `specs:`.
- `uze-extensions`: the spec surface over several directories.
- `src/ui`: the steps, the new agent's popup, the list and its actions.
- `conformance/experiments`: the four launch-hook experiments go.
- Docs, journeys.
