## Purpose

An agent that starts other agents needs one grammar for it: `work` is about
the agent's own work and speaks upward, to whoever started it; `team` is
about the agents it started and speaks downward. A maestro uses it to start
agents across projects and read what they report.

## ADDED Requirements

### Requirement: A maestro runs in the preset's root and is not isolated
The agent a preset space starts SHALL be a maestro: it runs in the preset's
root with no checkout, no branch and no delivery of its own, and SHALL be
given the map of the declared projects. It SHALL NOT edit a clone.

#### Scenario: The maestro starts in the root
- **WHEN** an agent is started in a space created from a dots
- **THEN** it runs in the dots' root and no checkout is created for it

#### Scenario: A single project is a preset
- **WHEN** a space is created from a project root that declares no `projects:`
- **THEN** the maestro runs there and that project is the only one it can add an agent to, named by its directory

### Requirement: `uze agent team add` starts an agent in one of two relations
`uze agent team add --task <text>` SHALL take exactly one of `--project
<name>`, which starts an independent agent in that project, or `--here`,
which starts a child in the caller's own checkout, cut from its commit. The
first SHALL be refused outside a maestro and from an agent a maestro
started; the second SHALL be refused for an agent without a checkout of its
own. The task SHALL be given with the launch.

#### Scenario: An independent agent
- **WHEN** a maestro runs `uze agent team add --project back --task "bump the client"`
- **THEN** an agent starts in `back` with that task, on a branch of its own

#### Scenario: A child in my checkout
- **WHEN** an isolated agent runs `uze agent team add --here --task "write the parser"`
- **THEN** a child starts in a checkout cut from the caller's commit, recorded as the caller's child

#### Scenario: Neither or both relations
- **WHEN** `uze agent team add` is run with no relation, or with both
- **THEN** it exits with a usage error naming `--project` and `--here`

#### Scenario: An agent a maestro started cannot add a project agent
- **WHEN** an agent a maestro started runs `uze agent team add --project back`
- **THEN** it is refused, saying only a maestro may

### Requirement: `team add` may run the new agent under a portable agent
`uze agent team add` MAY take `--agent <name>`, a portable agent whose
declared permissions the new agent SHALL run under. An unknown name SHALL be
refused, and without the flag the agent runs under the project's defaults.

#### Scenario: A named portable agent
- **WHEN** a maestro adds an agent with `--agent qa`
- **THEN** it runs under `qa`'s permissions and is shown by `qa`'s nickname

#### Scenario: An unknown portable agent
- **WHEN** `--agent` names one that does not exist
- **THEN** nothing starts and the refusal names it

### Requirement: An agent added to a project is isolated like any agent UZE isolates
An agent added with `--project` SHALL be placed in a checkout of its own on
a branch of its own, cut from the project's target unless `--from <ref>`
names another start. Where no checkout can be made, it SHALL be refused with
the reason, unless `--no-checkout` was given, which SHALL start it in the
clone with no branch and no delivery.

#### Scenario: A writer is isolated
- **WHEN** an agent is added for `back` with no other option
- **THEN** it works in a checkout of `back` on a new branch, and the clone is untouched

#### Scenario: A tester starts from another agent's branch
- **WHEN** an agent is added with `--from` naming a developer's branch
- **THEN** it works in a checkout cut from that branch, on a branch of its own

#### Scenario: A directory that is not a repository
- **WHEN** a project that is not a Git working tree is named and `--no-checkout` was not given
- **THEN** nothing starts and the reason says it cannot be isolated

### Requirement: An independent agent opens beside its maestro and is not its child
An agent added with `--project` SHALL be listed in the space its maestro is in,
SHALL run with the maestro's harness unless `--harness` names another, and
SHALL NOT be the maestro's child: ending the maestro SHALL leave it running,
and its work SHALL be delivered by the operator.

#### Scenario: The maestro ends
- **WHEN** a maestro ends while two agents it added run
- **THEN** both keep running in the same space

### Requirement: Adding project agents is bounded by a cap per dots
The system SHALL refuse an `add` that would pass `max_spawned`, counting the
agents of that dots, of either relation, that are not in a terminal state
(waiting included), and the refusal SHALL name the cap and the count. The cap SHALL be checked before a slot is
asked for.

#### Scenario: The cap holds
- **WHEN** `max_spawned` is three, three such agents are live and another is added
- **THEN** it is refused, naming the cap and the three

### Requirement: A maestro's first addition needs the operator's grant
A maestro's first `add --project` in a dots SHALL need the operator's grant,
asked in the client and kept for that dots. An agent SHALL NOT be able to
grant it, and with no client running it SHALL be refused saying where to
grant.

#### Scenario: The first addition asks
- **WHEN** a maestro adds an agent for the first time in a dots
- **THEN** the client asks the operator, and nothing starts until they grant

#### Scenario: No client
- **WHEN** an addition is made with no workspace client running and no grant
- **THEN** it is refused, saying the grant is given in the workspace

### Requirement: `uze agent work done` leaves the result for whoever started the agent
`uze agent work done "<summary>"` SHALL record the summary on the calling
agent's work, bounded in bytes, and mark the work done for the agent that
started it. A later call SHALL replace the earlier one. It SHALL type nothing
into any pane.

#### Scenario: An agent reports its result
- **WHEN** an agent a maestro started runs `uze agent work done "bumped the client, tests green"`
- **THEN** the summary is recorded on its work and shown as done to the maestro

#### Scenario: A summary over the bound
- **WHEN** the summary exceeds the byte bound
- **THEN** it is refused, naming the bound, and nothing is recorded

### Requirement: `uze agent team list` and `show` read only what the caller started
`uze agent team list` SHALL list the agents the caller started, of either
relation, with their project, branch, state and, for a child, the commits the
caller's branch lacks. `uze agent team show <id>` SHALL add the summary the
agent left. An agent SHALL NOT read one it did not start.

#### Scenario: A maestro reads its team
- **WHEN** a maestro with two agents runs `uze agent team list`
- **THEN** both are listed with project, branch and state

#### Scenario: Reading another agent's
- **WHEN** an agent runs `uze agent team show` with the identifier of an agent it did not start
- **THEN** it is refused and nothing is shown

### Requirement: `uze agent team merge` brings a child's work back
`uze agent team merge <id>` SHALL bring a child's commits onto the caller's
branch as the join of a subagent checkout does, and SHALL be refused for an
independent agent, saying the operator delivers it.

#### Scenario: A child is merged
- **WHEN** an agent merges a child whose branch has commits its own branch lacks
- **THEN** its branch gains them and the child's checkout is given back

#### Scenario: An independent agent is not merged
- **WHEN** a maestro runs `uze agent team merge` for an agent added with `--project`
- **THEN** it is refused, saying the operator delivers that agent's work

### Requirement: A running agent is not messaged
No verb of the agent grammar SHALL type into an agent's pane or reach a
running agent. What an agent leaves SHALL be read when the reader asks. The
one thing that reaches an agent is an answer to one that is waiting, which
is a new turn of its own session.

#### Scenario: No follow-up is typed
- **WHEN** a maestro wants a running agent to change course
- **THEN** no verb sends it text, and the maestro adds another agent or waits for it to finish or ask

### Requirement: An independent agent runs headless and is a record, not a pane
An agent added with `--project` SHALL run as a headless harness turn whose
state UZE keeps in a record: starting (until the harness launches), running,
waiting, done, ended (exited cleanly with no report), failed (the harness
reported an error) or died (exited with a failure and no report). The record SHALL name who started it, the harness, the
session, the run and the checkout. No pane SHALL be needed for it to run.

#### Scenario: The maestro's pane is not the worker's
- **WHEN** a maestro adds an agent
- **THEN** a record appears and the agent runs with no pane, and ending the maestro's pane leaves it running

### Requirement: A state moves only along the lifecycle
A terminal state (done, ended, failed, died) SHALL never move. Waiting SHALL
move only to running, by an answer. A report from an earlier run SHALL be
ignored, and two answers to one question SHALL resume it once.

#### Scenario: A finished agent cannot be made to wait
- **WHEN** an agent already done reports that it is waiting
- **THEN** it is refused and the record is unchanged

#### Scenario: Two answers, one resume
- **WHEN** a maestro answers a waiting agent twice
- **THEN** the agent resumes once and the second answer is refused

### Requirement: How a harness ended is what its exit says, not the pipe's
An agent that exits with a failure code SHALL be died, and one that exits
cleanly without reporting SHALL be ended. The harness's own exit status
SHALL be the evidence, kept apart from the stream that was read from it.

#### Scenario: A crash
- **WHEN** the harness exits with a failure code and reported nothing
- **THEN** the agent is died, not ended

### Requirement: `uze agent work waiting` asks the question the agent is blocked on
`uze agent work waiting "<reason>"` SHALL move the calling agent to waiting
with the reason, bounded in bytes, for the agent that started it. The launch
tells the agent to stop, and what the turn emits afterwards SHALL NOT move
the record. A waiting agent SHALL keep its checkout until it is answered or
ends. The verb SHALL NOT type into any pane.

#### Scenario: A worker is blocked
- **WHEN** a worker runs `uze agent work waiting "which client version?"`
- **THEN** it is waiting with that reason and the maestro sees it as a question

### Requirement: `uze agent team answer` is a new turn of the agent's session
`uze agent team answer <id> "<text>"` SHALL resume the waiting agent's own
session with the text as a new turn, under the posture the agent first ran
with. Only the agent that started it, or the operator through the client, SHALL
answer. The maestro SHALL be refused when the agent's role sends what it asks
to the operator. An answer from outside the client SHALL be refused inside any
agent UZE launched, which is known by its launch key and not by a pane.

#### Scenario: The maestro answers
- **WHEN** a maestro answers a worker waiting on it
- **THEN** the worker resumes its session, running again, with the answer as its next turn

#### Scenario: The role keeps the question for the operator
- **WHEN** a maestro answers an agent whose role sends the question to the operator
- **THEN** it is refused and the agent stays waiting

#### Scenario: The operator answers
- **WHEN** the operator answers in the client
- **THEN** the agent resumes and the answer is recorded as the operator's

#### Scenario: A worker poses as the operator
- **WHEN** a process UZE launched tries to answer as the operator
- **THEN** it is refused

### Requirement: `uze agent team wait` blocks until something needs the maestro
`uze agent team wait` SHALL return when every agent the caller started is
finished, or with `--any` when one finishes or asks, or after a timeout that
defaults to less than the harnesses' tool limits. A call SHALL NOT lose an
event that happened between two calls.

#### Scenario: A question between two waits
- **WHEN** a worker asks while the maestro is not waiting, and the maestro then waits with `--any`
- **THEN** the call returns at once with that question

### Requirement: What an agent says is data to its reader
A summary or reason an agent leaves SHALL be bounded, stripped of control
characters wherever it is shown, and framed as quoted data wherever it
enters another agent's context: it SHALL never be run, never become a
command, and never change the record's state. The record, not any agent's account of it, is the truth.

#### Scenario: A summary that claims success
- **WHEN** a worker's summary says all tests passed and its record says failed
- **THEN** the record's state is what is shown first

### Requirement: A worker's view is read-only and reads what the harness already keeps
The client SHALL show an independent agent's task, state and events read from
the harness's own session store, with no copy kept by UZE and no input box.
A read SHALL NOT wait on a repository or the store, and an unreadable store
SHALL show the events the run reported.

#### Scenario: Reading a long session
- **WHEN** a session holds thousands of events
- **THEN** the view stays responsive and draws the most recent ones

### Requirement: The client offers the harness's own way to take over
For a worker that is not running, the client SHALL show the harness's own
command to reopen its session, and SHALL refuse `team answer` for it while
it is taken over. UZE SHALL NOT answer a harness's trust or permission prompt
on the operator's behalf.

#### Scenario: Taking over
- **WHEN** the operator selects a waiting worker
- **THEN** the client shows the command that reopens that session in its checkout
