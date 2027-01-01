## ADDED Requirements

### Requirement: `team ask` is a new run of a finished worker
`uze agent team ask <id> "<text>"` SHALL start a new run of a finished worker with the text,
in its own session, on its own branch and with the posture it first ran with. The earlier
run SHALL keep its state. It SHALL count against the cap, and SHALL be refused where asking
for a worker would be. Only the maestro that started the worker SHALL do it, or the operator
through the client.

#### Scenario: A failed check after the end
- **WHEN** a worker is done, its project's gate fails, and the maestro asks it to fix it
- **THEN** the worker runs again with its conversation and its branch, and its first run still reads as done

#### Scenario: A worker still running
- **WHEN** the maestro asks one that is running or waiting
- **THEN** it is refused, and nothing reaches the worker

#### Scenario: The session is gone
- **WHEN** the harness no longer has the worker's session
- **THEN** nothing starts, and the reason names `uze agent team add --from` with its branch

### Requirement: A worker resolves the conflict of its own work
Where delivering a worker's branch left a rebase paused in its checkout, `team ask` SHALL
tell that worker so with the files in conflict. Once it continued the rebase and its turn
ended, the work SHALL be offered for delivery again.

#### Scenario: The target moved
- **WHEN** a worker's branch conflicts with its target and the maestro asks it to resolve that
- **THEN** it resolves and continues in its checkout, and the next delivery takes the result

#### Scenario: Left half done
- **WHEN** its turn ends with the rebase still paused
- **THEN** the work is still shown as conflicted

### Requirement: A worker's session can be read
Opening a worker SHALL show its task, state and latest events from the harness's own session
store, read-only, with no copy kept by UZE. Nothing of this SHALL wait on that store. Where
the store cannot be read, the view SHALL show the rest and say so.

#### Scenario: A long session
- **WHEN** a session holds thousands of events
- **THEN** the view stays responsive and draws the most recent ones

#### Scenario: Typing
- **WHEN** the operator types in that view
- **THEN** nothing reaches the worker

### Requirement: Publishing all is one delivery per repository
The operator SHALL be able to publish a solution's ready work with one act, which lists each
checkout first and what is held back. UZE SHALL deliver each alone, by its project's
settings, and SHALL tell the maestro how each ended. One failing SHALL stop no other, and no
agent SHALL start the act.

#### Scenario: Two ready, one failing its gate
- **WHEN** the operator publishes all with `back` and `front` ready, and `back`'s gate fails
- **THEN** `front` is published, `back` is not, and the maestro is told both

#### Scenario: One address per repository
- **WHEN** both are pushed and each remote answers with an address to open a request
- **THEN** both addresses are shown, and the person opens the requests

#### Scenario: One held back
- **WHEN** `front`'s repository changed while its worker ran and nobody answered that
- **THEN** it is listed as held back with that reason, and is not delivered

### Requirement: A worker may run on another harness
`uze agent team add --harness <name>` SHALL start the worker on that harness. It SHALL be
refused, naming why, where the harness is not installed or workers are not offered on it.

#### Scenario: Another harness
- **WHEN** a maestro adds a worker with another installed harness
- **THEN** it runs there with its project's instructions, and the sidebar shows which one

#### Scenario: Not installed
- **WHEN** the harness named is not on this machine
- **THEN** nothing starts, and the reason says so
