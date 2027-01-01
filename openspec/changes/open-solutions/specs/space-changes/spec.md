## Purpose

What the repositories of a space are waiting for: the changes in each checkout,
whose they are, and what can be asked or delivered from there.

## ADDED Requirements

### Requirement: A space's changes are grouped by repository
The workspace SHALL offer, for a space, one list of changes grouped by
repository. Under each it SHALL show one entry per checkout with changes: its
branch, the agent it belongs to, the lines changed and where the work stands. A
repository with no change SHALL NOT be listed. What an entry shows SHALL be read
with Git from that checkout, and no agent SHALL be watched for it.

#### Scenario: Two projects changed
- **WHEN** one agent changed `back` and another changed `front`, each in its checkout
- **THEN** both repositories are listed, each with its entry, branch, agent and lines changed

#### Scenario: Two agents in one repository
- **WHEN** two agents changed `back`, each in its own checkout
- **THEN** `back` is listed once, with two entries

#### Scenario: Nothing changed
- **WHEN** no checkout of `front` has a change
- **THEN** `front` is not listed

#### Scenario: Opening one
- **WHEN** the operator opens an entry
- **THEN** the code surface opens on that checkout's changes, and the selected agent stays selected

### Requirement: The list covers the projects a solution declares
In a space opened on a solution, the list SHALL cover each declared project with
a clone on this machine, with the checkouts UZE made of it and the clone itself, and
the solution's own repository. A recorded clone that is gone SHALL show as missing.
Outside a solution it SHALL cover the checkouts UZE made of the repositories the
space works in. Changes in any other place SHALL NOT be listed.

#### Scenario: A change in the clone itself
- **WHEN** the clone of `front` has uncommitted changes
- **THEN** `front` is listed with an entry for the clone

#### Scenario: A project with no clone here
- **WHEN** the solution declares `mobile`, which this machine has not cloned
- **THEN** `mobile` is not listed, and the others are

#### Scenario: A clone that is gone
- **WHEN** the clone of `front` was moved or deleted
- **THEN** `front` is listed as missing, with the folder it was in and how to say where it is

#### Scenario: The solution's own repository
- **WHEN** a maestro changed a spec in the solution's directory
- **THEN** the solution is listed with an entry for its repository, naming no agent

#### Scenario: A space of no solution
- **WHEN** the agents of a space opened on no solution work in `back`
- **THEN** the list covers the checkouts UZE made of `back`

#### Scenario: A repository the solution does not declare
- **WHEN** an agent of the space changes a file of `web-components`, which the solution does not declare
- **THEN** that change is not listed

### Requirement: A change belongs to its checkout's agent, or to none
An entry SHALL name the agent UZE made the checkout for. For the clone itself,
the solution's own repository, or a checkout more than one agent works in, it SHALL name
no agent and SHALL say which it is. UZE SHALL NOT infer who wrote a change.

#### Scenario: A checkout made for an agent
- **WHEN** a checkout of `back` was made for one agent and has changes
- **THEN** the entry names that agent, also after it ended

#### Scenario: The clone, with one agent in it
- **WHEN** one agent works in the clone of `front` and the clone has changes
- **THEN** the entry says it is the clone and names no agent

#### Scenario: A checkout two agents share
- **WHEN** two agents work in one checkout of `back`, which has changes
- **THEN** the entry says two agents share it and names neither as the author

### Requirement: What a repository needs is sent to its checkout's agent
A commit, conflict or failed-check instruction for a listed checkout SHALL be
sent to the agent its entry names, under the rules of `status-actions`, and to no
other agent. UZE SHALL NOT commit for an agent.

#### Scenario: A failed check in one of two repositories
- **WHEN** the gate fails in `back`'s checkout while `front`'s is delivered
- **THEN** the instruction goes to the agent of `back`'s checkout, and nothing is sent to the other

### Requirement: A change with no agent offers to start one
Where an entry names no agent, UZE SHALL offer to start one in that directory and
SHALL send no instruction, to it or to any agent working there. Neither the clone
itself nor the solution's own repository SHALL be delivered from the list.

#### Scenario: Changes in the clone
- **WHEN** the operator acts on the entry of `front`'s clone
- **THEN** the new agent's popup opens with that clone as its directory, and no instruction is sent and no delivery offered

#### Scenario: A checkout two agents share
- **WHEN** the operator acts on the entry of a checkout two agents work in
- **THEN** neither is sent anything, and starting an agent there is offered

### Requirement: An agent that ended is resumed to answer
Where the agent an entry names has ended, sending it an instruction SHALL first
resume it, as resuming its work does, and SHALL send the instruction once it is
ready. Where it cannot be resumed, nothing SHALL be sent, the reason SHALL be
shown, and starting an agent in that checkout SHALL be offered.

#### Scenario: A commit asked of an ended agent
- **WHEN** the operator asks for a commit in a checkout whose agent ended
- **THEN** the agent is resumed on its own conversation and work, and receives the instruction once

#### Scenario: Its conversation is gone
- **WHEN** the agent cannot be resumed
- **THEN** nothing is sent, the entry says why, and it offers to start an agent there

### Requirement: Each repository is delivered alone
Delivering from the list SHALL deliver one checkout, by its project's own
settings, as `worktree-policy` says. One failing SHALL change nothing in
another, and the list SHALL NOT present several deliveries as one.

#### Scenario: One of two is refused
- **WHEN** the operator delivers `back`, whose gate fails, and then `front`
- **THEN** `front` is delivered, and `back` stays as it was with its failure shown
