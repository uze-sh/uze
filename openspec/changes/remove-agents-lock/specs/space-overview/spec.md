## MODIFIED Requirements

### Requirement: The overview has five sections, each with its state
The overview SHALL show five sections, Agent, Settings, Plugins, Memory and
Worktrees, in that order, one at a time, chosen from a section bar. Each tab
SHALL carry the worst state among its section's parts, and each section's
first line SHALL name the cause of that state. A drawer SHALL show the
selected row of a section in full.

#### Scenario: A section with a problem
- **WHEN** a declared plugin is not installed
- **THEN** the Plugins tab warns and the section's first line says how many are missing

#### Scenario: Opening a row
- **WHEN** the operator selects a plugin in the Plugins section
- **THEN** the drawer shows that plugin's installation, commit and freshness

### Requirement: The overview reports readiness from the status read model
The overview SHALL report the project's state from the read model `uze
status` renders, composed once in the application: the declared plugins,
with what is missing and what is held differently, under Plugins; commands
that wait for approval or have no spelling for this machine under Settings.

#### Scenario: Status and the overview agree
- **WHEN** `uze status` reports a plugin missing from the Store
- **THEN** the overview's Plugins section reports the same thing

#### Scenario: Commands awaiting approval
- **WHEN** a project's commands wait for approval
- **THEN** the Settings section marks those lines and its Review opens the approval dialog for that project

### Requirement: The overview never waits on a read
Every read and validation behind the overview SHALL run off the frame and
answer through a channel, one at a time per agent, and an answer for an
agent no longer shown SHALL be dropped. Status SHALL be read again only
when the overview opens, when asked, after a written change, or when the project's
manifest or instructions change.

#### Scenario: A slow read
- **WHEN** a read behind the overview takes seconds to answer
- **THEN** the overview draws what it has, marks the section as loading, and the client keeps answering input

#### Scenario: Walking the agents
- **WHEN** the operator walks past several agents quickly
- **THEN** a status read is made only for the agent the walk stops on
