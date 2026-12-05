## ADDED Requirements

### Requirement: A spawned agent is placed by its spawn, not by the project's default
`workspace.worktree` SHALL NOT govern an agent a maestro spawns: it SHALL be
isolated as `agent-spawn` says, whether the project declares `always`,
`manual` or nothing. An agent the operator starts keeps the default the
project declares.

#### Scenario: A manual project
- **WHEN** a project declares `workspace.worktree: manual` and a maestro spawns an agent into it
- **THEN** the agent is placed in a checkout of its own at launch

## MODIFIED Requirements

### Requirement: A space has no kind, and its agents choose their directory
The system SHALL give a space no kind to choose. A space is a named group
of agents, and an agent of it MAY run in any directory, a Git repository or
not. A directory SHALL NOT identify a space, except the root of a preset a
space was created with: otherwise the projects a space works in are the
directories its agents were started in.

#### Scenario: Creating a space asks nothing but its name
- **WHEN** the operator creates a space without a preset
- **THEN** they give it a name and nothing else, and the space exists

#### Scenario: Creating a space with a preset
- **WHEN** the operator creates a space and chooses a preset
- **THEN** the space exists with that preset's root, and no kind was chosen

#### Scenario: A directory that is not a repository is a directory like any other
- **WHEN** the operator starts an agent in a directory that is not a Git working tree
- **THEN** the agent starts there, in the space the operator is in
