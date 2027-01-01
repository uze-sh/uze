## ADDED Requirements

### Requirement: A solution is opened as a space
The operator SHALL be able to open a solution as a space: one this machine
has, or one at a Git URL with the folder to clone its projects into, brought as
`uze dots add` brings it. The space SHALL be named after the solution. Opening
one that is already open SHALL go to its space.

#### Scenario: A solution somebody shared
- **WHEN** the operator gives a Git URL and a folder
- **THEN** the solution is brought, its projects are cloned in the folder, and a space named after the solution opens on it

#### Scenario: Already open
- **WHEN** the operator opens the solution `acme` while a space is open on it
- **THEN** that space comes to the front, and no second one is made

### Requirement: Opening a solution shows each step and survives a failure
Opening SHALL list its steps (the solution, its plugins, each project's clone
and the commands to approve), each with its state, and SHALL keep answering
input meanwhile. A failed step SHALL show its reason and be retried alone,
without stopping the steps that do not need it.

#### Scenario: One clone fails
- **WHEN** `front` cannot be cloned and `back` can
- **THEN** `back` shows as done and can be worked in, and `front` shows its reason and a retry

#### Scenario: Commands wait to be read
- **WHEN** the solution declares `setup: pnpm install`
- **THEN** the approval step shows that line, and nothing has run

### Requirement: A new agent in a solution's space is offered its projects
In a space opened on a solution, the new agent's popup SHALL list the solution's
cloned projects before any other directory, and SHALL still accept any. Where no
agent of the space is in front, it SHALL be prefilled with the first project.

#### Scenario: Choosing a project
- **WHEN** the operator starts a new agent in a space opened on a solution with `back` and `front`
- **THEN** both are listed first, and the one chosen is where the agent starts, placed by its settings

#### Scenario: Another directory
- **WHEN** the operator types a directory of no project of the solution
- **THEN** the agent starts there, in the same space

## MODIFIED Requirements

### Requirement: A space is a named group of agents
A space SHALL be a label and the agents and shells it holds, bound to no
directory. One opened on a solution SHALL remember which. Two
spaces MAY hold agents of one project, and one space MAY hold agents of several.
The projects a space works in SHALL be those its agent tabs, tabs launched with
a program rather than a shell, stand in; a shell's directory SHALL NOT count,
wherever it moved.

#### Scenario: One space, three projects
- **WHEN** the operator starts agents in `front`, `back` and `landing` from one space
- **THEN** the three agents are listed under that space, each running in its own directory

#### Scenario: Two spaces on one project
- **WHEN** two spaces each start an agent in the same project
- **THEN** both spaces keep their agent, and neither is merged into the other

#### Scenario: A shell does not make a project the space's
- **WHEN** a shell of a space with no agent `cd`s into `back`
- **THEN** the space works in no project, and resuming work of `back` does not land in it

#### Scenario: A space opened on a solution
- **WHEN** a space was opened on the solution `acme`
- **THEN** it is known as `acme`'s, and the projects it works in are still those its agents stand in
