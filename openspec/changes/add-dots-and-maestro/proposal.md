## Why

UZE assumes one project, one `.git`, and a person who starts each agent by
hand. Work now spans ten or fifteen repositories, most of them in teams
where nobody else uses UZE, so an `agents.yaml` cannot be committed to them,
and what is left over (which repositories belong together, the team's
rules, the instructions for coordinating them) is shared by the team but
belongs to no repository.

## What Changes

- **A dots is a Git repository a team shares and the directory an agent is
  opened in.** It holds `agents.yaml`, `AGENTS.md`, `.agents/` (rules,
  skills, portable agents) and the clones of the repositories it declares,
  which it ignores. It is not a new file format: it is a project whose
  manifest declares `repos:`. There is no `dots.yaml` and no `dots.lock`.
- **`agents.yaml` gains a `repos:` section** whose entries read like a
  marketplace's: where a repository comes from (`git`, `ref`, `path`) and,
  in the same entry, the policy that applies there. An entry overrides the
  manifest's common policy key by key.
- **A directory inside a declared clone belongs to the dots**: it inherits
  the dots' policy, and policy edits for it go to the dots' entry, never
  into the clone. A repository the manifest does not list stays a project
  of its own.
- **`agents.local.yaml` is a personal overlay**, ignored by Git, limited to
  a few named keys, and never part of the lock or an approval.
- **`uze dots init | add | pull | push | check`** create, fetch, sync and
  validate a dots; `uze install` clones what the manifest declares.
- **A space may be created with a preset**: a dots, or a single project's
  root. A preset space has that root, its new-agent step asks for the
  harness only, and the agent it starts is a **maestro**. A space without a
  preset is unchanged.
- **A maestro starts other agents with `uze agent spawn`**: a repository and
  a task, optionally `--from <ref>` and `--no-checkout`. A spawned agent is
  isolated like any agent UZE isolates, the task travels with its launch,
  and spawning is bounded by a cap per dots and the operator's grant. The
  core has no roles: what an agent is for is its task text and the
  maestro's instructions.
- **Loading a preset in the client shows each step** (fetch, each clone,
  plugins, approval) and survives one failing.
- **BREAKING (follow-up change):** the `workspace:` section is renamed
  `defaults:`, because "workspace" now names the client. This change leaves
  the section as it is (see design.md).

## Capabilities

### New Capabilities

- `dots`: the shared repository, `repos:`, membership, the local overlay,
  clones, and the verbs that keep it.
- `agent-spawn`: the maestro and the one verb it starts agents with.

### Modified Capabilities

- `command-grammar`: the project root crosses a `.git` into a declaring
  dots; `uze install` clones declared repositories; `uze dots` is a verb
  family.
- `space-groups`: a space may carry a preset and its root; loading a preset.
- `agent-isolation`: a space may be created with a preset; the project's
  `worktree` default does not govern spawned agents.
- `agent-context-channel`: a maestro is given the map of the repositories;
  a spawned agent's task travels with its launch.

## Impact

- `uze-core`: `agents.yaml` carries a new root section, `repos:`; the core
  reads only the source half (`git`, `ref`, `path`), the workspace reads the
  policy half.
- `uze-workspace`: membership, the overlay, spawn, the cap and the grant.
- `uze-application`: one dots service that the CLI and the client both call.
- `src/cli`, `src/ui`: the `dots` verbs, `agent spawn`, the preset choice
  and the loading steps.
- Not touched: the package store, `agents.lock`, the harness integrations.
