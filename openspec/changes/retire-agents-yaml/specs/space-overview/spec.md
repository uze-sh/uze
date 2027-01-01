## ADDED Requirements

### Requirement: The Settings section edits one scope, and says which
For a project in no solution the section SHALL edit that project's table in `config.toml`,
and SHALL lead to the same form over the defaults of all the operator's projects. In a
solution it SHALL edit the row chosen in its list. No control SHALL ask whom a change
reaches: the drawer SHALL say where each key is saved and whom it reaches. Every checkout of
a project SHALL show and change the same settings.

#### Scenario: A project alone
- **WHEN** the operator changes `delivery` in the overview of an agent of `blog`, which is in no solution
- **THEN** `config.toml` holds it under `blog`'s table, and no other project changes

#### Scenario: The defaults of every project
- **WHEN** the operator follows the drawer's link and changes `delivery` there
- **THEN** `[workspace]` holds it, and `blog` keeps its own

#### Scenario: An agent in a worktree
- **WHEN** the operator changes `delivery` in the overview of an agent working in `.worktrees/a1`
- **THEN** the declared file changes, nothing in the checkout does, and the next agent takes it

### Requirement: A solution's settings are a list of its defaults and its projects
For a solution the section SHALL list the solution's defaults and then each project with
how many exceptions it declares. The form SHALL show the row chosen, whose changes are
written to `workspace` or to that project in `dots.yaml`. Opened from an agent in one of its
projects, that project SHALL be chosen.

#### Scenario: Changing a default
- **WHEN** the defaults row is chosen and the operator sets `delivery` to `merge`
- **THEN** `workspace.delivery` is `merge`, and a project with its own `delivery` keeps it

#### Scenario: Making an exception
- **WHEN** `back` is chosen and the operator sets `target` to `develop`
- **THEN** `projects.back.target` is `develop`, and `back` counts one exception more

#### Scenario: A command added
- **WHEN** the operator adds a `gate` line on the defaults row
- **THEN** it reads as waiting for approval in each project that takes it

### Requirement: Settings of this machine stand apart
`slots` and `idle_days` SHALL be grouped as `Only on this machine`, apart from the rest, and
written to `config.toml` in a solution too. Changed on a solution's defaults row, the drawer
SHALL say that all the operator's projects take it.

#### Scenario: In a solution
- **WHEN** the operator changes `slots` on `back` in a solution
- **THEN** `back`'s table in `config.toml` holds it, and `dots.yaml` does not change

### Requirement: An uncommitted `dots.yaml` is said where it was changed
While `dots.yaml` differs from its last commit, a solution's settings SHALL say so, with its
path. UZE SHALL NOT commit it.

#### Scenario: A change made there
- **WHEN** the operator changes a solution's default
- **THEN** its settings say `dots.yaml` has a change not committed and where the file is, until somebody commits it

## MODIFIED Requirements

### Requirement: The Settings section shows every key
The Settings section SHALL list every key the scope it edits accepts
(`workspace-settings`), each with its value and a one-line description in the
drawer. A value inherited from the defaults or built in SHALL be drawn dim, and one
declared in that scope SHALL NOT. Giving a key back SHALL remove it from that
scope. `actions` SHALL be shown by name and read-only.

#### Scenario: An undeclared workspace section
- **WHEN** no setting is declared for the project
- **THEN** every key is shown with its default, dim

#### Scenario: An exception
- **WHEN** the solution declares `delivery: push` and the project's exception declares `target: develop`
- **THEN** with that project chosen `delivery` is dim and `target` is not

#### Scenario: Giving a key back
- **WHEN** the operator presses `d` on that `target`
- **THEN** the exception leaves `dots.yaml`, and the value shown is the inherited one, dim

#### Scenario: A key a solution has not
- **WHEN** the scope is a solution or one of its projects
- **THEN** no `worktree` is listed

### Requirement: The Settings section saves each change where the setting is declared
The operator SHALL be able to change, add, remove and reorder workspace
values in place, and each committed change SHALL be written to
`dots.yaml` or `config.toml` as it is made, keeping the operator's comments, with no
Save and no diff to confirm. Nothing SHALL be written while a value is
still being typed. Edits SHALL be validated by the parser that reads the
section; a refused edit SHALL NOT be written, and SHALL stay marked with
each problem shown at its key until it is changed or discarded.

#### Scenario: A change is saved as it is made
- **WHEN** the operator chooses `merge` for `delivery`
- **THEN** the solution's `dots.yaml`, or `config.toml` outside one, holds it, and a toast names the change and the file

#### Scenario: An invalid value
- **WHEN** the operator sets `slots` to 0
- **THEN** nothing is written, and the key stays edited with the parser's reason under it

#### Scenario: Changing a command asks for approval again
- **WHEN** the operator changes a `setup` line
- **THEN** it is written, the toast says it waits for approval, and it does until approved

#### Scenario: A file changed meanwhile
- **WHEN** the file changes on disk before the operator's next change
- **THEN** that change is written over the file as it is, keeping what else changed

#### Scenario: A file UZE will not edit
- **WHEN** `dots.yaml` uses a YAML anchor
- **THEN** the Settings section is read-only and says why

## REMOVED Requirements

### Requirement: The Settings section edits the agent's own checkout
**Reason**: Settings are no longer a file in the checkout, so an agent's branch carries none.
**Migration**: The requirement above. A change made in an undelivered checkout before the upgrade is in that branch's `agents.yaml`, which is no longer read.

## RENAMED Requirements

- FROM: `### Requirement: The Settings section saves each change to agents.yaml`
- TO: `### Requirement: The Settings section saves each change where the setting is declared`
