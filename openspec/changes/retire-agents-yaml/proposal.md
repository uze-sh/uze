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
  `agents.yaml` and its table in `config.toml`, and the workspace offers the former to a
  project that stays alone.
- **What an earlier release left stays where it is.** An `agents.yaml` and copied rules
  are in the project's Git. UZE names them as no longer read and no longer kept up, and
  deletes nothing.
- **Agents in a solution's projects start in a checkout of their own**: `worktree` is
  `always` there unless the solution says `manual`. Outside a solution nothing changes.

The fifth of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

- `workspace-settings`: which settings apply to a project, in a solution and
  outside one.

### Modified Capabilities

- `dots`: the `workspace` section, and carrying a project's configuration over.
- `plugin-convergence`: no copy of a rule left to compare.
- `command-grammar`: what a root verb acts on; where `add` declares; what
  `install` reproduces.
- `module-boundary`, `agent-isolation`, `worktree-policy`, `status-actions`,
  `checkout-accounting`, `resource-usage`: a setting is read from the project's
  settings, no longer from its manifest.
- `space-overview`: the Settings section writes to `dots.yaml` or `config.toml`.
- `architect-surface`: where artifacts are declared, and a check that takes
  directories.
- `spec-surface`: nothing is declared in the project.
- `project-labels`: what a project's root is.

## Impact

- `uze-core`: `project/manifest.rs`, project-root resolution and the code that copies
  rules go; `project/earlier.rs` gains what is left behind.
- `uze-dots`: the `workspace:` section, carried unread, and carrying over.
- `uze-workspace`: `declaration.rs` reads settings it is handed, instead of a file.
- `uze-application`: the root verbs and the settings resolver.
- `src/cli` and `src/ui`: the verbs, the Settings section and the policy popup.
- Docs (`project-files.mdx` becomes the page for settings), journeys, the Lab.
