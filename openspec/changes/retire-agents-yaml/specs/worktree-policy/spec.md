## ADDED Requirements

### Requirement: The workspace client shows the settings in effect and where they came from
The agent context popup SHALL name the completion behavior, the delivery target
and the gate commands in force for the project, and SHALL state for each whether
it comes from this project, from all projects or from the built-in default. A
policy that was never declared SHALL read as the default, not as absent.

#### Scenario: An undeclared policy reads as the default, attributed
- **WHEN** the popup opens in a project with no setting declared
- **THEN** it shows that no delivery is declared, attributed to the default rather than to the project

#### Scenario: A declared policy is attributed to where it is
- **WHEN** the popup opens in a project whose solution declares `delivery: push` for every project
- **THEN** it shows `push`, attributed to the solution's `dots.yaml`

### Requirement: Changing the policy from the popup names what it reaches
The popup SHALL let the completion behavior be changed directly. Before writing
it SHALL name the file it will change, the projects the change reaches, and that
agents launched afterwards take it. In a solution that file is in a repository
the team shares, and UZE SHALL NOT commit it.

#### Scenario: Changing it in a solution
- **WHEN** a completion behavior is chosen for all projects in the popup
- **THEN** `dots.yaml` records it as `workspace.delivery`, and no project has a changed file

#### Scenario: Changing it outside a solution
- **WHEN** it is chosen for this project, which no solution declares
- **THEN** `config.toml` records it under the project's table

#### Scenario: The consequence is stated before the write
- **WHEN** a completion behavior is chosen
- **THEN** the popup names the file, whom it reaches, and that agents launched afterwards take it

## MODIFIED Requirements

### Requirement: A completion behavior names where the work is put
`delivery:` SHALL be `merge`, putting the work into the local target, or `push`, putting it on the remote as the task's branch. Both SHALL first rebase the branch onto the target in its checkout and run the gate on the rebased commits, and SHALL write only what passed it. UZE SHALL NOT open a request: that is the agent's, asked through the project's instructions (`status-actions`).

#### Scenario: Push publishes exactly what passed the gate
- **WHEN** the operator delivers a ready task in a project declaring push
- **THEN** the branch is rebased onto the target, the gate passes, the rebased branch is pushed under its readable name, and the task reads as published
- **AND** no request is opened by UZE and the target is not written

#### Scenario: Merge advances the target linearly after the gate
- **WHEN** the operator delivers a ready task in a project declaring merge
- **THEN** the branch is rebased onto the target, the gate passes on the rebased commits, and the target moves to the branch's tip
- **AND** the target's history is linear and the task reads as delivered

#### Scenario: No behavior declared, no delivery
- **WHEN** the operator presses the deliver key in a project whose settings declare no `delivery`
- **THEN** nothing is rebased, run or written, and the operator is told that the project declares no delivery

### Requirement: Isolating an agent leaves the synchronized region behind
When an agent is isolated with a copy of the primary checkout's changes, a
change to `AGENTS.md` that only removes regions an earlier UZE wrote SHALL
NOT be copied; every other change is carried.

#### Scenario: Only the synchronized region stays behind
- **WHEN** an agent in the primary checkout is isolated while `AGENTS.md` differs from the last commit by a retired region's removal and by an edit outside it
- **THEN** the isolated checkout carries the edit outside the region and not the removal

#### Scenario: Isolating an agent does not carry the synchronized region
- **WHEN** an agent in the primary checkout is isolated while `AGENTS.md` differs from the last commit only by retired regions' removal
- **THEN** the isolated checkout's `AGENTS.md` is the committed one
- **AND** every other change is carried as before

## REMOVED Requirements

### Requirement: The workspace client shows the policy in effect and where it came from
**Reason**: A value now comes from one of two files, at one of two scopes, and none is in the project.
**Migration**: The requirement above.

### Requirement: Changing the policy from the popup is an explicit, versioned edit
**Reason**: The project has no manifest to edit.
**Migration**: The requirement above.
