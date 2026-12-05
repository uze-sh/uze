## ADDED Requirements

### Requirement: A space may be created with a preset
Creating a space SHALL ask for its name and MAY take a preset: a dots the
machine knows, a Git URL, or a project's root. A space with no preset SHALL
be created and behave as it did, asking the name only. A space with a preset
SHALL have that preset's root.

#### Scenario: No preset
- **WHEN** the operator creates a space and gives only a name
- **THEN** the space exists, bound to no directory, and nothing else is asked

#### Scenario: A known dots is offered
- **WHEN** the operator creates a space on a machine that knows `team-dots`
- **THEN** `team-dots` is listed beside the field for a URL and the option of a project's root

### Requirement: In a preset space a new agent asks for the harness only
In a space with a preset, starting a new agent SHALL ask for the harness and
nothing else, and SHALL start a maestro in the preset's root. It SHALL be
unavailable until loading the preset has finished.

#### Scenario: The directory is not asked
- **WHEN** the operator starts a new agent in a preset space
- **THEN** the popup offers the harness, with no directory, and the agent starts in the preset's root

#### Scenario: Not before the load finishes
- **WHEN** a preset is still being loaded
- **THEN** starting a new agent in that space is unavailable and says it is loading

### Requirement: Loading a preset shows each step and survives a failure
Loading SHALL list its steps, the fetch, each clone, the plugins and the
approval, each with its state, and SHALL keep answering input while Git
works. A step that fails SHALL show its reason and be retryable alone,
without stopping steps that do not depend on it.

#### Scenario: One clone fails
- **WHEN** `front` cannot be cloned while `back` and `landing` can
- **THEN** `back` and `landing` show as done, `front` shows its reason and a retry

#### Scenario: The client stays responsive
- **WHEN** a clone takes a minute
- **THEN** the client keeps answering keys and other spaces meanwhile

### Requirement: Approval is a step of loading
The commands a preset declares SHALL be shown among the loading steps, with
a way to read them, and SHALL run only after the operator approves.

#### Scenario: Reading before approving
- **WHEN** a dots declares `setup: pnpm install` for `back`
- **THEN** the approval step shows that command and nothing has run

## MODIFIED Requirements

### Requirement: A space is a named group of agents
A space SHALL be a label and the agents and shells it holds, bound to no
directory unless it was created with a preset, whose root it then has: two
spaces MAY hold agents of one project, and one space MAY hold agents of
several. The projects a space works in SHALL be those its agent tabs, tabs
launched with a program rather than a shell, stand in; a shell's directory
SHALL NOT count, wherever it moved.

#### Scenario: One space, three projects
- **WHEN** the operator starts agents in `front`, `back` and `landing` from one space
- **THEN** the three agents are listed under that space, each running in its own directory

#### Scenario: Two spaces on one project
- **WHEN** two spaces each start an agent in the same project
- **THEN** both spaces keep their agent, and neither is merged into the other

#### Scenario: A shell does not make a project the space's
- **WHEN** a shell of a space with no agent `cd`s into `back`
- **THEN** the space works in no project, and resuming work of `back` does not land in it

#### Scenario: A preset space has its root
- **WHEN** a space was created from a dots
- **THEN** it has the dots' root, and the projects it works in are still those its agents stand in
