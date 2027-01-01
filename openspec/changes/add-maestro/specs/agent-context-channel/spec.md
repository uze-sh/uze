## ADDED Requirements

### Requirement: A maestro's launch is given the map of the projects
When the agent launched is a maestro, the composed context SHALL include one
section naming each declared project with where it is cloned and its target. Past the
byte bound it SHALL drop projects from the end of the declared order and say how many.
It SHALL tell the maestro to give a worker the person's own words, to mark as open what
they did not say rather than fill it in, and to start only as many workers as the task needs.

#### Scenario: The map is given
- **WHEN** a maestro is launched in a solution declaring `front`, `back` and `landing`
- **THEN** its context names the three with their paths and targets, and no file changed

#### Scenario: A project with no clone
- **WHEN** `landing` is declared and not cloned on this machine
- **THEN** it is named as not cloned, and no path is given for it

#### Scenario: The map is too large
- **WHEN** the projects exceed the section's share of the context
- **THEN** it lists those that fit and states how many were left out

### Requirement: A worker's task travels with its launch
A worker's task SHALL be given with its launch, as a context section or the harness's
initial prompt, and never afterwards. Starting one SHALL count as a launch UZE owns.

#### Scenario: The task is given at launch
- **WHEN** a maestro starts a worker with a task
- **THEN** the worker's launch carries the task, and its first turn begins with it

#### Scenario: A worker is not given the map
- **WHEN** a worker is started in `back`
- **THEN** its composed context holds its task and not the map of the solution's projects
