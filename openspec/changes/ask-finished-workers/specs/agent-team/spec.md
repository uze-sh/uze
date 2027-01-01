## ADDED Requirements

### Requirement: `team ask` is a new run of a finished worker
`uze agent team ask <id> "<text>"` SHALL start a new run of a finished worker with the text,
in its own session and checkout and with the posture it first ran with. The earlier run SHALL
keep its state, and the new one SHALL count against the cap. Only the solution's maestro SHALL
do it, or the operator through the client, which no process UZE launched may pose as.

#### Scenario: A failed check after the end
- **WHEN** a worker is done, its project's gate fails, and the maestro asks it to fix it
- **THEN** the worker runs again with its conversation and its branch, and its first run still reads as done

#### Scenario: A worker still running
- **WHEN** one that is running or waiting is asked
- **THEN** it is refused, and nothing reaches the worker

#### Scenario: It left the tree
- **WHEN** the worker's row was closed and its checkout given back
- **THEN** it is refused, and the reason names `uze agent team add --from` with its branch

#### Scenario: The session is gone
- **WHEN** the harness no longer has the worker's session
- **THEN** nothing starts, and the reason names `uze agent team add --from` with that worker

### Requirement: Where asking again does not hold, a new worker takes over
Where a harness was not proven to resume a finished worker, or its session is gone, what
would be sent to it SHALL be offered as the task of a new worker, and nothing SHALL start
before a yes. It SHALL be added `--from` the finished one. `team ask` there SHALL be
refused, naming that command.

#### Scenario: A click on such a harness
- **WHEN** the operator clicks the status of a worker with uncommitted changes, on a harness that does not hold
- **THEN** a new worker is offered, and after a yes it finds those changes in the same checkout

### Requirement: Interrupted workers are continued on one click
Choosing resume SHALL continue each interrupted worker as `team ask` does, or, where that does
not hold, with a new worker on its checkout, telling it that it was stopped and what it left.
Those over the cap SHALL show as `queued` and be continued as places free. None SHALL be continued
without that click or the operator asking the maestro. Recover SHALL lead to the worker's
record, which offers the same.

#### Scenario: After the space was closed
- **WHEN** the operator opens `acme` again with two workers interrupted, and chooses `resume 2 workers`
- **THEN** both go on in their sessions and checkouts, with the changes they had

#### Scenario: Nobody clicks
- **WHEN** the operator opens it and does nothing
- **THEN** both stay stopped, and no turn of a worker's harness runs

#### Scenario: More than the cap
- **WHEN** `max_workers` is two and three were interrupted
- **THEN** two go on, the third reads `queued`, and it goes on when one finishes

#### Scenario: A harness that does not hold
- **WHEN** an interrupted worker's harness cannot resume it
- **THEN** a new worker takes its checkout, given its task, its last message and what was not committed

#### Scenario: One that died
- **WHEN** the operator chooses recover for a worker that died
- **THEN** its record shows how it ended, and continuing it there starts the same kind of run

#### Scenario: Closed while one is queued
- **WHEN** the space is closed before its turn came
- **THEN** it is interrupted as before, and the next opening offers it again

### Requirement: A worker resolves the conflict of its own work
Where delivering a worker's branch left a rebase paused in its checkout, asking that worker
SHALL tell it so with the files in conflict. Once it continued the rebase and its turn
ended, the work SHALL be offered for delivery again.

#### Scenario: The target moved
- **WHEN** a worker's branch conflicts with its target and it is asked to resolve that
- **THEN** it resolves and continues in its checkout, and the next delivery takes the result

#### Scenario: Left half done
- **WHEN** its turn ends with the rebase still paused
- **THEN** the work is still shown as conflicted

## MODIFIED Requirements

### Requirement: `uze agent team add` starts a worker in a project
`uze agent team add --project <name> --task <text>` SHALL start an agent in a
checkout of its own of that project, on a branch cut from the project's target or from
`--from <ref>`, with the maestro's harness. `--from <worker>`, a finished one, SHALL give it
that worker's checkout, branch, uncommitted changes and row. It SHALL be given the
project's instructions and the solution's rules, and nothing else of the maestro's.
It SHALL be refused outside a maestro, and where no checkout can be made.

#### Scenario: A worker in a project
- **WHEN** a maestro with a skill of its own runs `uze agent team add --project back --task "bump the client"`
- **THEN** an agent starts in a checkout of `back` with that task, offered `back`'s skill and not the maestro's, and the files of the person's clone are untouched

#### Scenario: From another agent's branch
- **WHEN** an agent is added with `--from` naming a developer's branch
- **THEN** it works in a checkout cut from that branch, on a branch of its own

#### Scenario: An agent a maestro started
- **WHEN** a worker runs `uze agent team add --project back`
- **THEN** it is refused, saying only a maestro may

#### Scenario: A project not cloned
- **WHEN** a declared project that is not cloned here is named
- **THEN** nothing starts, and the reason names `uze install`

#### Scenario: From a finished worker
- **WHEN** a worker is added `--from` one that ended with uncommitted changes
- **THEN** it starts in that checkout with those changes, on the same branch, and its row stands where the other's was

#### Scenario: One still running
- **WHEN** `--from` names a worker that is running or waiting
- **THEN** it is refused, and that worker keeps its checkout

### Requirement: Asking is refused when nobody would start it
`uze agent team add`, `answer` and `ask` SHALL be refused at once, saying how to open
the workspace, where the solution's UZE process does not hold its lock, and SHALL
record nothing. A maestro's launch SHALL make writable, of what is UZE's, only the
directory requests are written to, and what a request asks SHALL be checked by that
process.

#### Scenario: A maestro started by hand
- **WHEN** a harness started by hand in the solution's directory asks for a worker with no such process
- **THEN** it is refused at once with how to open the workspace, and nothing is recorded

#### Scenario: A request past the cap
- **WHEN** a request is written to that directory by hand, past the cap
- **THEN** no worker starts, and it ends as refused, naming the cap

### Requirement: A click on a finished worker's status acts on its work
A click on a finished worker's status, for work not committed, a failed check or a conflict,
and the comments of a review, SHALL give it what an agent's pane would be sent
(`status-actions`), as `team ask` does. Ready work SHALL be delivered. A running or waiting
worker SHALL be refused, saying which. UZE SHALL start no such run by itself.

#### Scenario: Work not committed
- **WHEN** a worker is done with uncommitted changes, its project declares `on_change`, and the operator clicks its status
- **THEN** the worker runs again with that instruction, and nothing is typed anywhere

#### Scenario: A delivery that fails its gate
- **WHEN** the operator delivers a worker's work and the gate fails
- **THEN** its status says so and no run starts until the operator or the maestro asks for one

#### Scenario: The cap is reached
- **WHEN** the operator clicks that status with as many workers unfinished as the cap
- **THEN** nothing starts, and the reason names the cap

### Requirement: What needs the person stands above the maestro
The first row of a maestro's pane SHALL be UZE's, never given to its harness, and blank when
nothing waits. It SHALL list, most urgent first: approve a command; answer a worker that waits
while the maestro is not working; check one whose delivery is held; resume the interrupted
ones, as one item; recover one that died, failed or ended with no report; deliver ready work.
Each SHALL name its command, task or number, and all but resume SHALL only lead to where it
is done.

#### Scenario: A command to approve
- **WHEN** a pull brought `gate: make lint`, which nobody approved
- **THEN** the row reads `approve make lint`, and choosing it opens the approval, with nothing approved yet

#### Scenario: Three at once
- **WHEN** a worker died, another's delivery is held and a third is ready
- **THEN** the row reads check, recover and deliver, in that order, each with its task

#### Scenario: It said nothing
- **WHEN** a worker failed and another ended with no report
- **THEN** the row reads recover for each, and choosing one goes to its record

#### Scenario: A worker asks
- **WHEN** a worker waits for an answer and the maestro's turn has ended
- **THEN** the row reads `answer` and the task, and choosing it goes to the maestro's pane

#### Scenario: The maestro is working
- **WHEN** a worker waits for an answer while the maestro is in a turn
- **THEN** the row does not say it

#### Scenario: Nothing moves
- **WHEN** an item appears or leaves
- **THEN** the maestro's harness is told of no change of size

#### Scenario: More than fit
- **WHEN** the items do not fit the row
- **THEN** the most urgent are shown, with how many more there are

#### Scenario: Workers were interrupted
- **WHEN** two workers were interrupted and a third died by itself
- **THEN** the row reads `resume 2 workers` and recover with the third's task, and with one interrupted it reads `resume` and its task
