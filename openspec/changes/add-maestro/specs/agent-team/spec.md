## Purpose

Lets one agent start others across a solution's projects and read what they report,
within limits the operator sets, with UZE and not that agent starting each one.

## ADDED Requirements

### Requirement: A maestro works in the solution's directory and is not isolated
The maestro SHALL be the agent a solution's space comes with, in the solution's own
directory, with no checkout, branch or delivery of its own. It SHALL be given the
map of the solution's projects, and nothing a project authors. `AGENTS.md` and
`.agents/` there SHALL reach it as a project's reach that project's agents.

#### Scenario: Where it starts
- **WHEN** a maestro is started in the space of the solution `acme`
- **THEN** it runs in `$UZE_HOME/dots/acme`, and no checkout is created for it

#### Scenario: Its instructions
- **WHEN** the solution has an `AGENTS.md` and a skill, and its project `back` has its own of each
- **THEN** the maestro's first request carries the solution's and neither of `back`'s

#### Scenario: Reading a project
- **WHEN** the maestro reads a file of `back`, cloned far from the solution
- **THEN** it is given its contents, and `back`'s instructions are not loaded into its session

### Requirement: A maestro is known by the launch UZE gave it
UZE SHALL record which launch is a solution's maestro, and `uze agent team` SHALL serve that
launch alone. Clearing, compacting or resuming its conversation SHALL NOT change who it is.
Starting it again SHALL make the new launch the maestro, and the earlier one SHALL be refused
from then on.

#### Scenario: A cleared conversation
- **WHEN** the operator clears the maestro's conversation while a worker waits, and it runs `uze agent team list`
- **THEN** the worker is listed, and it can answer it

#### Scenario: Started again
- **WHEN** the maestro's harness is left with one worker running and one waiting, and it is started again
- **THEN** the new one sees both, can wait for the first and answer the second

#### Scenario: A harness opened by hand
- **WHEN** a harness the workspace did not launch runs `uze agent team add` in the solution's directory
- **THEN** it is refused, and the maestro is who it was

### Requirement: A maestro coordinates and never edits code
The maestro's launch SHALL tell it to read the projects and to change none, neither
itself nor through its harness's own subagents, which SHALL stay allowed for reading.
Where its harness can refuse a write in a project, the launch SHALL carry that refusal,
naming `uze agent team add`. Where it cannot, the workspace SHALL say the limit is not
enforced.

#### Scenario: A harness that can refuse
- **WHEN** a maestro on such a harness, or a subagent of its own, tries to edit `back/src/a.rs`
- **THEN** the edit is refused with the command that asks for a worker in `back`, and the file is unchanged

#### Scenario: A harness that cannot
- **WHEN** a maestro is started on a harness with no such refusal
- **THEN** the workspace says its limit is an instruction there, and not enforced

### Requirement: A maestro does not change what decides its limits
In the solution's directory a maestro's launch SHALL refuse writes to `.git`, `.agents/`,
`dots.yaml` and every file a supported harness loads as its configuration from there
(`dots`), and SHALL leave the rest writable. Where a harness cannot carry it, the workspace
SHALL say so.

#### Scenario: Its rules and the team's settings
- **WHEN** a maestro tries to change `dots.yaml` or a file under the solution's `.agents/`, where the refusal can be carried
- **THEN** it is refused, and the file is unchanged

#### Scenario: A hook of its own
- **WHEN** a maestro tries to write a hook in the solution's `.git` or in a harness's settings file there
- **THEN** it is refused, and no such file exists

#### Scenario: A spec of the product
- **WHEN** a maestro writes a spec elsewhere in that directory
- **THEN** it is written, and left for the person to commit

### Requirement: A UZE process of the solution starts its workers
While a solution's space is open one UZE process SHALL run for it, in a pane of the
terminal server that no client lists. That process SHALL read requests, take each
checkout, start each worker outside the process tree of whoever asked, and keep its
record. It SHALL keep running when the client closes, and SHALL end its workers before it
ends, which is when the space is closed. A request that cannot start SHALL end as failed, with its reason.

#### Scenario: The maestro's harness ends
- **WHEN** the maestro's harness exits right after asking for a worker
- **THEN** the worker starts and runs

#### Scenario: The client closes
- **WHEN** the client is closed while two workers run
- **THEN** both go on, and a question one asks is there when the client returns

#### Scenario: The process ends
- **WHEN** that process is stopped or killed while two workers run
- **THEN** neither goes on running, and both are interrupted with their checkouts kept

#### Scenario: The checkout cannot be made
- **WHEN** the project's target does not exist
- **THEN** the worker is failed with that reason, and the maestro reads it with `uze agent team show`

### Requirement: Asking is refused when nobody would start it
`uze agent team add` and `answer` SHALL be refused at once, saying how to open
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

### Requirement: `uze agent team add` starts a worker in a project
`uze agent team add --project <name> --task <text>` SHALL start an agent in a
checkout of its own of that project, on a branch cut from the project's target or from
`--from <ref>`, with the maestro's harness. It SHALL be given the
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

### Requirement: A worker does what was already allowed and reports the rest
A worker SHALL be able, with no prompt, to edit inside its checkout, run Git there, run
`uze agent work`, and run the project's `setup` and `gate` commands the operator has
approved. Anything else SHALL be refused, and its launch SHALL tell it to report that
with `uze agent work waiting`. Where a harness cannot hold one of these limits, the
workspace SHALL say so there.

#### Scenario: The project's own tests
- **WHEN** the operator approved `gate: make test` and a worker runs it
- **THEN** it runs with no prompt

#### Scenario: A command nobody approved
- **WHEN** a worker tries to run `curl` or to write outside its checkout
- **THEN** it is refused, and the worker is waiting with what it needed

#### Scenario: A command not approved yet
- **WHEN** a pull changed the `gate` line and nobody approved it
- **THEN** the worker cannot run it, and says so

#### Scenario: A harness that stops at a refusal
- **WHEN** a harness ends a headless turn at its first refusal, before the worker reported
- **THEN** the worker is shown as needing the person, with what was refused

### Requirement: A worker's launch opens only what a commit needs
Where a harness runs a worker in a sandbox, its launch SHALL open for writing its checkout
and, of the repository, only what a commit on a branch under `agent/` needs. UZE SHALL give
the branch the name the worker asked for, from outside. Where a repository cannot be opened
so narrowly no worker SHALL start on that harness, with that reason. What a
worker's launch does not restrict SHALL be stated on the maestro's page in the docs.

#### Scenario: A commit
- **WHEN** such a worker commits, and tries to write the repository's hooks, config and `main` and the person's files
- **THEN** the commit is on its branch, and each other write is refused

#### Scenario: A name for its work
- **WHEN** a worker runs `uze agent work name fix/login` and ends its turn
- **THEN** its branch is `fix/login`, renamed by UZE

#### Scenario: Refs kept another way
- **WHEN** the repository keeps its refs in a reftable and the harness is opened by folder
- **THEN** no worker starts on it there, and the reason names the reftable

### Requirement: A repository that changed while a worker ran is shown
UZE SHALL compare, before a worker starts and after each turn, the repository's `config`,
hooks and `info`, and the branches checked out in no checkout of UZE's, leaving out what UZE
wrote. A change in the first three SHALL hold that worker's delivery until the operator goes
on, which no agent SHALL do. A branch that moved SHALL be shown on the worker, with what
moved, and SHALL hold nothing. Nobody SHALL be named as the author.

#### Scenario: The configuration changed
- **WHEN** the repository's `config` is not after a worker's turn what it was before it
- **THEN** its work is not delivered, and the workspace names what changed while the worker ran

#### Scenario: The person goes on
- **WHEN** the person changed the repository's configuration while a worker ran, and says to go on
- **THEN** the worker's work is delivered, and that change is not asked about again

#### Scenario: The person's own commit
- **WHEN** the person committed to a branch of theirs while a worker ran
- **THEN** the worker shows that branch and where it moved from and to, and its work is delivered with no question

#### Scenario: Nothing changed
- **WHEN** only UZE and the worker's own branch moved
- **THEN** nothing is shown


### Requirement: A worker commits unsigned
Where signed commits are asked for, UZE SHALL start a worker with signing off for that
process, and SHALL say so on screen. Its commits SHALL be signed when its work is delivered,
as any agent's (`worktree-policy`).

#### Scenario: Delivered
- **WHEN** signing is on and a worker with two commits is delivered
- **THEN** it committed with no key in reach, and both commits are signed before the push

#### Scenario: Signing is off
- **WHEN** neither the person nor the repository asks for signatures
- **THEN** nothing is said of it, and the commits are delivered as they are

### Requirement: The person opens the request of a worker's branch
Where a project's settings publish, UZE SHALL push a worker's branch and show the address
the remote answered with for opening a request, which SHALL stay on the worker's record.
Neither UZE, the worker nor the maestro SHALL open it. The project's `on_publish` instruction SHALL NOT be sent to a worker, and the
workspace SHALL say so.

#### Scenario: A forge that answers with an address
- **WHEN** a worker's branch is pushed and the remote prints an address to open a request
- **THEN** the workspace shows it, no request was opened, and the worker's record shows it later too

#### Scenario: A remote that says nothing
- **WHEN** the remote prints no address
- **THEN** the workspace says the branch was pushed, and shows its name

### Requirement: Workers are bounded by a cap and a grant
A request SHALL be refused, before a checkout is taken, when it would pass the cap, counting
the solution's workers not finished, those waiting included, and naming both. The cap SHALL
be eight, or `max_workers` in `config.toml`. The first worker of a solution SHALL need the
operator's grant, asked in the client and kept for that solution, which SHALL say that a
delivery runs what workers wrote with the operator's authority. No agent SHALL give it.

#### Scenario: The cap holds
- **WHEN** `max_workers` is three, two workers run, one waits, and another is added
- **THEN** it is refused, naming the cap and the three

#### Scenario: Nothing declared
- **WHEN** `config.toml` has no such key and eight workers are not finished
- **THEN** a ninth is refused, naming the key that changes it

#### Scenario: Declared in the solution
- **WHEN** `dots.yaml` declares `max_workers`
- **THEN** it is refused as a key it does not have, naming `config.toml`

#### Scenario: The first addition asks
- **WHEN** a maestro adds a worker for the first time in a solution
- **THEN** the client asks the operator, and nothing starts until they grant

#### Scenario: No client
- **WHEN** that happens with no workspace client running
- **THEN** it is refused, saying the grant is given in the workspace

### Requirement: A worker is a record with a guarded lifecycle
A worker SHALL run as a headless turn whose record says who started it, the harness,
the session, the run, the checkout and its state: starting, running, waiting, done,
ended (exited cleanly with no report), failed (the harness reported an error), died (its own
process exited with a failure or is gone) or interrupted (stopped with the solution's). The
last five SHALL never move, and
waiting SHALL move only to running, by an answer. The harness's own exit status SHALL
be the evidence.

#### Scenario: The maestro ends
- **WHEN** a maestro's harness exits while two workers run
- **THEN** both keep running under the solution's process, and the maestro finds them when it is started again

#### Scenario: The process is gone
- **WHEN** a worker's process was killed while the solution's runs
- **THEN** the worker is died with its checkout kept, and it no longer counts against the cap

#### Scenario: Stopped with the rest
- **WHEN** a record says running and no process of the solution holds its lock
- **THEN** the worker is interrupted, not died, with its checkout kept, and a waiting one is still waiting

#### Scenario: A finished worker cannot be made to wait
- **WHEN** a worker already done reports that it is waiting
- **THEN** it is refused and the record is unchanged

#### Scenario: A crash
- **WHEN** the harness exits with a failure code and reported nothing
- **THEN** the worker is died, not ended

### Requirement: A worker that cannot report does not start
Before a worker's turn begins, the system SHALL prove that `uze agent work` answers
in that worker's own environment. Where it does not, the worker SHALL be failed
with that reason and no turn SHALL run. A turn that ends with nothing reported
SHALL NOT be shown as done, and SHALL be shown as needing the person.

#### Scenario: The verbs are out of reach
- **WHEN** a worker's harness would start in an environment where `uze agent work` cannot run
- **THEN** it is failed naming that, and no turn of the harness ran

#### Scenario: A question that was only written
- **WHEN** a worker ends its turn with a question in its text and no `work waiting`
- **THEN** it is ended and shown as needing the person, and its work is not offered as finished

### Requirement: `uze agent work done` and `waiting` report to whoever started the agent
`uze agent work done "<summary>"` SHALL record the summary on the calling agent's work
and mark it done. `uze agent work waiting "<reason>"` SHALL mark it waiting with the
reason, and its launch SHALL tell it to end its turn there. Both SHALL be bounded in
bytes and refused past the bound. A waiting worker
SHALL keep its checkout.

#### Scenario: An agent reports its result
- **WHEN** a worker runs `uze agent work done "bumped the client, tests green"`
- **THEN** the summary is recorded on its work and shown as done to the maestro

#### Scenario: A worker is blocked
- **WHEN** a worker runs `uze agent work waiting "which client version?"`
- **THEN** it is waiting with that reason and the maestro sees it as a question

### Requirement: `team answer` is a new turn of the worker's session
`uze agent team answer <id> "<text>"` SHALL resume a waiting worker's own session with
the text, in its checkout and with the posture it first ran with. Only the solution's
maestro SHALL do so.

#### Scenario: The maestro answers
- **WHEN** a maestro answers a worker waiting on it
- **THEN** the worker resumes its session, running again, with the answer as its next turn

#### Scenario: Two answers, one resume
- **WHEN** a maestro answers a waiting worker twice
- **THEN** the worker resumes once and the second answer is refused

#### Scenario: A worker still running
- **WHEN** the maestro answers one that is running
- **THEN** it is refused, and nothing reaches the worker

### Requirement: `team list`, `show` and `wait` read only the solution's workers
`uze agent team list` SHALL list the solution's workers with their project,
branch and state, and `show <id>` SHALL add what the worker reported. `wait` SHALL
return when all are finished, with `--any` when one finishes or asks, or after a timeout
below the harnesses' tool limits, and SHALL lose no event between two calls. Only the
solution's maestro SHALL read them.

#### Scenario: A question between two waits
- **WHEN** a worker asks while the maestro is not waiting, and the maestro then waits with `--any`
- **THEN** the call returns at once with that question

#### Scenario: Reading another agent's
- **WHEN** an agent runs `uze agent team show` with the identifier of an agent of another solution or of none
- **THEN** it is refused and nothing is shown

### Requirement: A running agent is not messaged, and what one says is data
No verb SHALL reach a running agent, or carry a message from
one worker to another. What an agent leaves SHALL be read when its reader asks, stripped
of control characters, and framed as quoted data wherever it enters another agent's
context. It SHALL never be run, and never change a record's state.

#### Scenario: A worker needs another's result
- **WHEN** `front` depends on what the worker in `back` is changing
- **THEN** the maestro waits for that worker and then asks for the one in `front`, and neither is sent a message by the other

#### Scenario: A summary that claims success
- **WHEN** a worker's summary says all tests passed and its record says failed
- **THEN** the record's state is what is shown first


### Requirement: A click on a finished worker's status acts on its work
A click on a finished worker's status SHALL deliver ready work, and for work not committed, a
failed check or a conflict SHALL open a shell in its checkout, where the person finishes it,
saying so before the click. No instruction of the project's SHALL be sent to a worker, and a
review's comments for one SHALL be kept and said to have nobody to take them.

#### Scenario: Work not committed
- **WHEN** a worker is done with uncommitted changes, its project declares `on_change`, and the operator clicks its status
- **THEN** a shell opens in the worker's checkout, with those changes there, and no agent runs

#### Scenario: A delivery that fails its gate
- **WHEN** the operator delivers a worker's work and the gate fails
- **THEN** its status says so, and a click opens that shell



### Requirement: The team is seen under its maestro
The client SHALL draw each worker under its maestro in the sidebar: its task, and under it
its project and harness, with the mark of its state at the left and of its changes at the
right, and no creature. The maestro's second line SHALL sum up its workers by state. The
states shown SHALL be running, waiting, done, stopped (interrupted) and needs you (died,
failed or ended), the last set apart with waiting. Nothing of this SHALL wait on a repository.

#### Scenario: Two workers
- **WHEN** a maestro has one worker running in `back` and one waiting in `front`
- **THEN** both are under it, each with task, project, harness and marks, the waiting one stands out, and the maestro's line reads one waiting and one running

#### Scenario: How it ended
- **WHEN** one worker failed and another was interrupted
- **THEN** the first reads as needs you and the second as stopped, and the record of each says which it was

#### Scenario: No worker
- **WHEN** the maestro has none
- **THEN** its second line says nothing of a team

### Requirement: A worker stays in the tree until its work is over
A finished worker SHALL stay under its maestro, with its checkout, until its work reached
the target or the operator closes its row. Closing it SHALL lose no work, as when any
isolated agent ends.

#### Scenario: Pushed and not merged
- **WHEN** a worker's branch was pushed and its request is open
- **THEN** its row stays, with the address on its record

#### Scenario: Merged
- **WHEN** its work is found in the target
- **THEN** its row leaves, and its checkout is free

### Requirement: A worker in front has its own strip and a record in the pane
Selecting a worker SHALL give the strip its status, lines changed, review, spec, code and
delivery, as any agent's, with no overview. The pane SHALL show a read-only record: its task,
state, branch, harness, the last message it left and the address to open its request. What is
typed there SHALL reach nobody.

#### Scenario: Reviewing it
- **WHEN** the operator selects a worker of `back` and opens the review
- **THEN** it reads that worker's branch against its target, as for any agent

#### Scenario: Ready work
- **WHEN** a worker's work is ready and the operator clicks its status
- **THEN** that checkout alone is delivered, by `back`'s settings

#### Scenario: A question
- **WHEN** a waiting worker is selected
- **THEN** its record shows what it asked, and nothing there answers it

#### Scenario: No report
- **WHEN** a worker ended without reporting
- **THEN** the last message is the end of its turn's text, bounded and shown as inert text

### Requirement: What needs the person stands above the maestro
The first row of a maestro's pane SHALL be UZE's, never given to its harness, and blank when
nothing waits. It SHALL list, most urgent first: approve a command; answer a worker that waits
while the maestro is not working; check one whose delivery is held; recover one that died,
failed, was interrupted or ended with no report; deliver ready work. Each SHALL name the command or the task,
and SHALL only lead to where it is done.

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
