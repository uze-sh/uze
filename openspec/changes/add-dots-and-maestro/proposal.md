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
  manifest declares `projects:`. There is no `dots.yaml` and no `dots.lock`.
- **`agents.yaml` gains a `projects:` section** whose entries read like a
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
- **The agent grammar has two nouns.** `uze agent work` is about the
  agent's own work and speaks upward (`name`, and the new `done "<summary>"`,
  the result left for whoever started it). `uze agent team` is about the
  agents it started and speaks downward: `add`, `list`, `show`, `merge`.
  `team add --project <name>` is how a maestro starts an independent agent
  in a project, optionally with `--from <ref>` or `--no-checkout`; `team add
  --here` is today's `work split`, and `team merge` is today's `work join`.
  An agent added to a project is isolated like any agent UZE isolates, its
  task travels with its launch, and adding is bounded by a cap per dots and
  the operator's grant. There is no channel between running agents: the
  reader asks with `team list` and `team show`, and no verb types into a
  pane. The core has no role kinds: what an agent is for is its task text, the
  maestro's instructions and, if the team wants, a portable agent's declared
  permissions.
- **An independent agent is a headless worker that UZE tracks as a record.**
  It has a lifecycle with guarded transitions, asks with `work waiting`, and
  is answered with `team answer`, which resumes its own session as a new
  turn. The maestro waits with `team wait` and is told when one finishes or
  asks. The client shows a read-only task view fed by the harness's own
  session store.
- **A portable agent may declare `nickname` and `permissions`** (`allow`,
  `deny`, `otherwise`) in its frontmatter, in UZE's vocabulary, carried to
  each harness natively and reported native or degraded. What the role did
  not foresee waits for the maestro or the operator, as the role says.
- **`agents.yaml` may declare `label:`**, the name a dots gives its space.
- **BREAKING:** `uze agent work split|join|list` become `uze agent team
  add --here|merge|list`, with no alias, and every surface that names them
  (launch instructions, the plugin's Skills, the docs reference, journeys,
  the Lab's probes, the CLI rule) moves with them.
- **Loading a preset in the client shows each step** (fetch, each clone,
  plugins, approval) and survives one failing.
- **BREAKING (follow-up change):** the `workspace:` section is renamed
  `defaults:`, because "workspace" now names the client. This change leaves
  the section as it is (see design.md).

## Capabilities

### New Capabilities

- `dots`: the shared repository, `projects:`, membership, the local overlay,
  clones, and the verbs that keep it.
- `agent-team`: the maestro, `uze agent team`, `uze agent work done` and
  `waiting`, the worker's lifecycle, answers and the read-only task view.
- `agent-roles`: a portable agent's nickname and permissions, and their
  translation to each harness.

### Modified Capabilities

- `command-grammar`: the project root crosses a `.git` into a declaring
  dots; `uze install` clones declared repositories; `uze dots` is a verb
  family; the agent grammar has `work` and `team`.
- `space-groups`: a space may carry a preset and its root; loading a preset.
- `agent-isolation`: a space may be created with a preset; the project's
  `worktree` default does not govern spawned agents.
- `agent-context-channel`: a maestro is given the map of the repositories;
  a spawned agent's task travels with its launch.

## Impact

- `uze-core`: `agents.yaml` carries a new root section, `projects:`; the core
  reads only the source half (`git`, `ref`, `path`), the workspace reads the
  policy half.
- `uze-workspace`: membership, the overlay, spawn, the cap and the grant.
- `uze-application`: one dots service that the CLI and the client both call.
- `src/cli`, `src/ui`: the `dots` verbs, `agent team`, `agent work done`, the preset choice
  and the loading steps.
- `uze-integrations`: per harness, the headless turn, the session reader and
  the translation of a role's permissions (the only crate that names one).
- `portable-agents` gains `nickname` and `permissions`, read by UZE and never
  projected.
- Not touched: the package store and `agents.lock`.
