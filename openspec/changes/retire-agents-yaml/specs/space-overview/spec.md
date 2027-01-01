## ADDED Requirements

### Requirement: A change says which projects it reaches
The Settings section SHALL let the operator choose whether a change reaches this
project or all of them: a solution's projects, or outside one every project in
no solution. It SHALL start where the value came from, and on all for one nobody
declared. An agent in a checkout of its own SHALL see and change the same
settings. It SHALL say when `dots.yaml` has a change not committed.

#### Scenario: Changing an exception
- **WHEN** the operator changes `target` in `back`, whose exception declares it
- **THEN** `projects.back.target` changes, and no other project's target does

#### Scenario: An agent in a worktree
- **WHEN** the operator changes `delivery` in the overview of an agent working in `.worktrees/a1`
- **THEN** the declared file changes, nothing in the checkout does, and the next agent is placed by it

#### Scenario: A change nobody committed
- **WHEN** the operator changed `delivery` for all projects and `dots.yaml` is not committed
- **THEN** the section says so and names the solution's directory

#### Scenario: A command added
- **WHEN** the operator adds a `gate` line for all projects
- **THEN** it reads as waiting for approval in each project that takes it

## MODIFIED Requirements

### Requirement: The Settings section shows every key
The Settings section SHALL list every key a project's settings
accept (`workspace-settings`), each with its value, where that value comes
from (this project, all projects or the default), and a one-line
description in the drawer. `actions` SHALL be shown by name and read-only.

#### Scenario: An undeclared workspace section
- **WHEN** no setting is declared for the project
- **THEN** every key is shown with its default, marked as such

#### Scenario: An exception
- **WHEN** the solution declares `delivery: push` and the project's exception declares `target: develop`
- **THEN** `delivery` reads as from all projects and `target` as from this one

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
