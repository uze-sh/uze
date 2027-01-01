## Why

`agents.yaml` is the file people avoid committing, and now there are two better homes
for what it says (ADR-063): a solution's `dots.yaml` for what a team shares, and the
person's own `config.toml` for a project nobody shares. While both the old file and a
solution exist, a project in a solution has two declarations. This change moves what is
left and ends the file, in one release, so nobody loses the place where a project is
configured before the next one exists.

## What Changes

- **BREAKING** `agents.yaml` is no longer read. Nothing of UZE's is written into a
  project's repository.
- **`dots.yaml` gains `workspace:`**, for every project of the solution, and exceptions
  under a project.
- **Preferences** for a project outside any solution live in the operator's
  `~/.uze/config.toml`: `[workspace]` for all of them, `[projects."<path>"]` for one.
- **The root verbs act on the solution**: `uze add` in a solution's project declares in
  `dots.yaml`, and outside one it installs on the machine and declares nothing.
- **The existing configuration is carried over**: `uze dots init` reads a project's
  `agents.yaml` and its table in `config.toml`.
- **One question moves what an earlier release left.** The first time a project with an
  `agents.yaml` is opened, or on `uze install` there, UZE asks once whether to move its settings
  to the person's `config.toml` and remove `agents.yaml`, `agents.lock` and the rule copies UZE
  wrote. It commits nothing, and on *Not now* the files stay, unread and named.
- **Agents in a solution's projects start in a checkout of their own**, always: `dots.yaml` has
  no `worktree`. Outside a solution the setting stays as it is.
- **What belongs to a machine stays personal**: `slots` and `idle_days` are read from
  `config.toml` for every project, and `dots.yaml` refuses them.
- **Settings edits where the person stands**: the project, or in a solution a list with its
  defaults and each project. Inherited values are dim, and a key is given back with `d`.

The fifth of the ten deliveries of ADR-063.

## Capabilities

### New Capabilities

- `workspace-settings`: which settings apply to a project, in a solution and
  outside one.

### Modified Capabilities

- `dots`: the `workspace` section, and carrying a project's configuration over.
- `plugin-convergence`: no copy of a rule left to compare; a leftover `agents.lock` leaves with
  `agents.yaml`, on a yes.
- `command-grammar`: what a root verb acts on; where `add` declares; what
  `install` reproduces.
- `module-boundary`, `agent-isolation`, `worktree-policy`, `status-actions`,
  `checkout-accounting`, `resource-usage`: a setting is read from the project's
  settings, no longer from its manifest.
- `space-overview`: the Settings section over `dots.yaml` and `config.toml`, a solution's
  list, what is only this machine's, and a `dots.yaml` not committed said there.
- `architect-surface`: where artifacts are declared, and a check that takes
  directories.
- `spec-surface`: nothing is declared in the project.
- `project-labels`: what a project's root is.

## Impact

- `uze-core`: `project/manifest.rs`, project-root resolution and the code that copies
  rules go; `project/earlier.rs` gains the names of what is left behind.
- `uze-dots`: the `workspace:` section, carried unread, and carrying over.
- `uze-workspace`: `declaration.rs` reads settings it is handed, instead of a file.
- `uze-application`: the root verbs, the settings resolver, and moving an `agents.yaml`.
- `src/cli` and `src/ui`: the verbs, the Settings section and the policy popup.
- Docs (`project-files.mdx` becomes the page for settings), journeys, the Lab.
