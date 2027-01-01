## Why

A solution exists on disk (`add-dots`) and its projects take its settings
(`retire-agents-yaml`), but the workspace still starts from one directory at a time. A
person working across `front` and `back` opens each by hand, and nothing on screen says the
two belong together.

## What Changes

- **A space has two modes.** The free space stays as it is: agents opened by hand with `new`,
  `worktree` manual or always, the overview behind `…`. Nobody has to change. The other is a
  space opened on a solution.
- **`+ space` opens one picker for every kind of space**, in the sidebar's column: a new one by its
  name, or a solution this machine has. What is lit is what Enter does. One somebody shared is
  cloned from a dialog of its own, which the picker leads to.
- **The workspace opens a solution as a space.** Its steps are shown, and one that fails is retried alone.
- **`New dots from space…`**, a row of a free space's menu, makes a solution of the
  repositories its agents work in. It is born as a new space above. The old one, its agents,
  checkouts and shells are untouched.
- **The word `dots` stands beside such a space's name**, wherever a space is named. In a free
  space the Settings of a project of a solution say which one, because its rules and
  settings follow the project.
- **A repository is added from the workspace**: a dialog with a folder picker, since paths are
  long, which also leads to cloning one from a URL.
- **Closing a space asks** when an agent there is working or has uncommitted changes, and
  says what is kept. Today it closes at once. The item reads `Close space`, and no longer
  `Close tab`.
- **A solution's specs are read where they are**: `specs:` in `dots.yaml` points to
  directories of the solution or of its projects.

There is no list of changes across repositories. Review stays what it is, of the row that is
selected (design.md, D4).

The sixth of the ten deliveries of ADR-063. No release is cut from it until
`ask-finished-workers` lands.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `space-groups`: one picker for `+ space`; a solution is opened as a space, with its steps
  shown; a free space makes one; its name says it is a dots; adding a repository; closing
  asks.
- `agent-isolation`: a space may be opened on a solution.
- `spec-surface`: a solution's specs.
- `dots`: the `specs` section.

## Impact

- `uze-workspace`: the optional solution of a space in the persisted workspace.
- `uze-application`: opening, making and adding through the dots service, and what closing a
  space would interrupt.
- `uze-dots`: `specs:`.
- `uze-extensions`: the spec surface over several directories.
- `src/ui`: the picker, the steps, the menu row and its dialog, the word beside a name, the question on
  closing.
- `conformance/experiments`: the four launch-hook experiments go.
- Docs, journeys.
