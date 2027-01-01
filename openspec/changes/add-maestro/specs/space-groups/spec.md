## ADDED Requirements

### Requirement: A solution's space comes with its maestro
Opening or making a solution's space SHALL ask once, where it was asked for, which harness its
maestro runs, and SHALL start it in the solution's directory once the solution is in place.
Its row SHALL stand in that space also while it is closed, saying so, and Enter on it SHALL
start it again. A solution SHALL have at most one maestro running: starting another SHALL go
to it.

#### Scenario: The first time
- **WHEN** the operator opens the solution `acme` and chooses a harness
- **THEN** its space holds the maestro running on it, and no directory was asked

#### Scenario: Cloned from a URL
- **WHEN** the operator clones a solution from the workspace
- **THEN** the dialog that asks its URL and name asks the harness too, and adding a repository by URL asks none

#### Scenario: The next times
- **WHEN** the operator opens it again
- **THEN** no harness is asked, and the maestro starts with the one chosen

#### Scenario: Closed
- **WHEN** the maestro's tab is closed
- **THEN** its row stays and says it is closed, and Enter starts it, in its last conversation where its harness has it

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
SHALL ask alike. Running workers SHALL be named as ending, with their checkouts kept and
recoverable.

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
- **THEN** the question names both, says they end and that their checkouts are kept, and after a yes and opening `acme` again both can be recovered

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
