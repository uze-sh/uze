## Why

UZE assumes one project, one `.git`, and a person who starts each agent by
hand. Work now spans ten or fifteen repositories, most of them in teams
where nobody else uses UZE, so an `agents.yaml` cannot be committed to them,
and what is left over (the roles, the rules, which repositories belong
together) is shared by the team but belongs to no repository.

## What Changes

- **A dots is a Git repository a team shares and the directory an agent is
  opened in.** It holds `agents.yaml`, `AGENTS.md`, `.agents/roles`,
  `.agents/rules`, `.agents/skills`, and the clones of the repositories it
  declares, which it ignores. It is not a new file format: it is a project
  whose manifest declares `repos:`.
- **`agents.yaml` gains a `repos:` section** whose entries read like a
  marketplace's: where it comes from (`git`, `ref`, `path`) and, in the same
  entry, how agents work there (the policy keys, `setup`, `roles`). An entry
  overrides the manifest's common policy key by key. There is no `dots.yaml`
  and no `dots.lock`.
- **`agents.local.yaml` is a personal overlay** of the same shape, ignored by
  Git, that wins over `agents.yaml` and is never pushed.
- **`uze dots init | add | pull | push | check`** create, fetch, sync and
  validate a dots. `uze install` clones the repositories the manifest
  declares. `uze dots` maintains the ignore list; `check` reports what is
  out of step.
- **Roles are files**, `.agents/roles/<name>.md`: instructions as prose, and
  frontmatter for the harness, the access profile (`read`, `review`,
  `write`) and the context scope (`project`, `workspace`).
- **A maestro is one agent that runs in the dots root**, is not isolated, is
  given the dots' `AGENTS.md` at launch (never written into a checkout), and
  spawns role agents on demand with `uze agent spawn`. A spawned `write`
  agent is always isolated in a checkout of its own; the choice is not a
  setting.
- **Creating a space in the workspace can load a dots**: the popup lists the
  dots the machine knows, and loading one shows per-item progress (fetch,
  each clone, plugins) and asks the operator to approve the commands the
  dots declares.
- **BREAKING (follow-up change):** the `workspace:` section is renamed
  `defaults:`, because "workspace" now names the client. This change leaves
  the section as it is; twelve capability specs name it, so the rename is
  its own change (see design.md).

## Capabilities

### New Capabilities

- `dots`: the shared repository, the `repos:` section, the local overlay,
  the verbs that keep it, and how the repositories it declares are cloned.
- `agent-roles`: roles as files, access profiles and the placement each
  implies, the maestro, and how a maestro spawns agents.

### Modified Capabilities

- `command-grammar`: `uze install` also clones the declared repositories;
  `uze dots` is a verb family.
- `space-groups`: a space can be created from a dots.
- `agent-context-channel`: a maestro's launch is given the dots' `AGENTS.md`.

## Impact

- `uze-core`: `agents.yaml` carries a new root section, `repos:`, read by
  the part of UZE that uses it, like `workspace:`.
- `uze-workspace`: roles, placement by access profile, the spawn grant and
  cap.
- `uze-application`: the dots service the CLI and the client both call.
- `src/cli`, `src/ui`: the `dots` verbs, the `agent spawn` verb, the
  "load a dots" step of creating a space.
- Not touched: the package store, `agents.lock`, the harness integrations.
