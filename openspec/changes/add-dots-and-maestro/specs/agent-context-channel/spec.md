## ADDED Requirements

### Requirement: A maestro's launch is given the map of the repositories
When the agent launched is a maestro, the composed context SHALL include one
section naming each declared repository with its `ref` and path, and SHALL
NOT repeat the dots' `AGENTS.md`, which the harness reads itself. Past the
byte bound the section SHALL be cut by dropping repositories from the end of
the manifest's order, keeping each name it shows whole, and SHALL say how
many were dropped.

#### Scenario: The map is given
- **WHEN** a maestro is launched in a dots declaring `front`, `back` and `landing`
- **THEN** its context names the three with their refs and paths, and no file changed

#### Scenario: The map is too large
- **WHEN** the repositories exceed the context's byte bound
- **THEN** the section lists those that fit and states how many were left out

### Requirement: A spawned agent's task travels with its launch
The task of a spawned agent SHALL be given with its launch, as a context
section or the harness's initial prompt, and SHALL NOT be typed into its
pane afterwards. A spawn SHALL count as a launch UZE owns.

#### Scenario: The task is given at launch
- **WHEN** a maestro spawns an agent with a task
- **THEN** the agent's launch carries the task and nothing is typed into its pane later

#### Scenario: A spawned agent has no dots section
- **WHEN** an agent is spawned for `back`
- **THEN** its composed context holds its task and not the map of the dots' repositories
