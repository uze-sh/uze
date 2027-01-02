## ADDED Requirements

### Requirement: A worker's record shows its history
A worker's record SHALL show its latest events from the harness's own session store,
read-only, with no copy kept by UZE. Nothing of this SHALL wait on that store. Where the
store cannot be read, the record SHALL show the rest and say so.

#### Scenario: A long session
- **WHEN** a session holds thousands of events
- **THEN** the record stays responsive and draws the most recent ones

#### Scenario: A store it does not know
- **WHEN** a release of the harness changed how it keeps a session
- **THEN** the task, state and last message are shown, and the history says it cannot be read

### Requirement: The team can be read by request
`uze agent team add --request <name>` SHALL record which request a worker is for. A drawer
opened from the row above the maestro SHALL group the workers by it, each group with its
workers' states and latest changes, and SHALL list what needs the operator. A worker with no
request SHALL stand apart. The drawer SHALL confirm nothing by itself.

#### Scenario: Two workers of one request
- **WHEN** the maestro started a worker in `back` and one in `front` for the request `coupon`
- **THEN** both are under `coupon`, each with its state

#### Scenario: Nobody named it
- **WHEN** a worker was started with no request
- **THEN** it is listed apart, and no request is guessed for it

### Requirement: A worker may run on another harness
`uze agent team add --harness <name>` SHALL start the worker on that harness. It SHALL be
refused, naming why, where the harness is not installed or workers are not offered on it.

#### Scenario: Another harness
- **WHEN** a maestro adds a worker with another installed harness
- **THEN** it runs there with its project's instructions, and the sidebar shows which one

#### Scenario: Not installed
- **WHEN** the harness named is not on this machine
- **THEN** nothing starts, and the reason says so
