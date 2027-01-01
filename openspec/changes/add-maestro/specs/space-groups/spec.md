## ADDED Requirements

### Requirement: A solution's space comes with its maestro
Opening a solution's space SHALL start its maestro by itself in the solution's directory,
once the solution is in place. Only the first opening or making SHALL ask its harness, where
it was asked for. Later ones SHALL resume its last conversation, and where that cannot be
resumed SHALL start a new one and say so. A solution SHALL have at most one maestro running.

#### Scenario: The first time
- **WHEN** the operator opens the solution `acme` and chooses a harness
- **THEN** its space holds the maestro running on it, and no directory was asked

#### Scenario: Cloned from a URL
- **WHEN** the operator clones a solution from the workspace
- **THEN** the dialog that asks its URL and name asks the harness too, and adding a repository by URL asks none

#### Scenario: The next times
- **WHEN** the operator closes the space and opens `acme` again
- **THEN** no harness is asked, and the maestro is running on the one chosen, in the conversation it was in

#### Scenario: The conversation is gone
- **WHEN** its harness no longer has that conversation
- **THEN** the maestro starts in a new one, and the reason is said once

### Requirement: A solution is open or closed as a whole
Leaving the workspace SHALL stop neither the maestro nor a worker. Closing the solution's
space SHALL stop both, keeping checkouts, records and conversations. Nothing SHALL stop the
maestro alone: its menu, the keyboard and the strip SHALL offer no way to. After a restart
of the machine an open space SHALL come back with the maestro as it was. No worker SHALL be
started again by UZE.

#### Scenario: The workspace is left
- **WHEN** the operator leaves the workspace with a maestro and a worker running
- **THEN** both go on, and are there when the operator returns

#### Scenario: Closed and opened
- **WHEN** the space is closed with one worker running and one waiting, and opened again
- **THEN** the first is there interrupted, with its changes in its checkout, the second still waits for its answer, and neither runs

#### Scenario: The machine restarts
- **WHEN** the machine restarts with the space open and a worker running, and the workspace is opened
- **THEN** the maestro is running in its conversation, and the worker is interrupted

#### Scenario: The maestro's menu
- **WHEN** the operator opens the menu of the maestro's row
- **THEN** it has neither a stop nor `Close tab`

### Requirement: A maestro that ended by itself waits for the person
When the maestro's process ends while its space is open, its row SHALL stay and say
`not running`, and Enter on it SHALL start it again in its conversation. Its workers SHALL go
on. UZE SHALL NOT start it again by itself until the space is closed and opened.

#### Scenario: The person leaves the harness
- **WHEN** the operator quits the maestro's harness while a worker runs
- **THEN** the row says `not running`, the worker goes on, and Enter brings the maestro back to it

#### Scenario: It cannot start after a restart
- **WHEN** the machine restarts and the maestro's program no longer starts
- **THEN** the row says `not running`, whatever its pane holds

#### Scenario: A harness that fails at once
- **WHEN** the harness exits with an error each time it starts
- **THEN** it was started once, and the row says `not running`

### Requirement: Nobody opens another agent in a solution's space
In a solution's space `add` SHALL stand where a free space has `new`, and SHALL add a
repository and nothing else. No key, menu or resumed work SHALL open an agent there. A
space of no solution SHALL keep `new` and SHALL offer no maestro.

#### Scenario: Adding a repository
- **WHEN** the operator chooses `add` in the space of `acme`
- **THEN** a clone on disk or a Git URL is taken, and no agent is started

#### Scenario: Resuming work of its projects
- **WHEN** the operator resumes from recent an agent of `back`, with the space of `acme` in front
- **THEN** it opens in a free space, one working in `back` where there is one, and a new one where no free space is open

#### Scenario: A free space
- **WHEN** a space is opened on no solution
- **THEN** it has `new` as today, and no maestro

## MODIFIED Requirements

### Requirement: Closing a space asks only when it would interrupt something
Closing a space SHALL ask first when an agent of it is working or has uncommitted
changes, naming those agents, what ends and what is kept. Otherwise it SHALL close at once.
It SHALL decide from what the sidebar has read, and wait on no repository. Every way of closing a space
SHALL ask alike. Of a solution's space it SHALL say that the maestro and its workers stop, with
their checkouts, records and conversations kept.

#### Scenario: Nothing to lose
- **WHEN** the operator closes a space whose agents are idle with everything committed
- **THEN** it closes with no question

#### Scenario: Uncommitted work
- **WHEN** an agent there has uncommitted changes in a checkout of its own
- **THEN** the question names it and says the changes are shelved and the agent can be resumed from recent

#### Scenario: Declined
- **WHEN** the operator declines
- **THEN** nothing is closed and nothing ends

#### Scenario: A solution's space
- **WHEN** the space of the solution `acme` is closed
- **THEN** its directory, clones and record are as they were, and opening `acme` again makes its space

#### Scenario: Workers are running
- **WHEN** the operator closes the space of `acme` with two workers running
- **THEN** the question names both, says they stop and what is kept, and after a yes their changes are in their checkouts, not shelved

### Requirement: Resumed work lands where its project is
Work resumed from the preserved list SHALL open in a free space working in its
project, preferring the space the operator is looking at when it is one,
and otherwise in the space the operator is looking at, or, where that is a
solution's, in another free one. Resuming SHALL create a space only where no
free one is open.

#### Scenario: A space already holds the project
- **WHEN** the operator, looking at one space, resumes work of a project another space holds an agent of
- **THEN** the agent opens in the space holding the project, and the operator is left looking at it

#### Scenario: No space holds the project
- **WHEN** the operator, looking at a free space, resumes work of a project no open space works in
- **THEN** the agent opens in the space the operator is looking at
