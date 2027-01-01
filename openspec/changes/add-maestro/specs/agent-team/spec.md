## Purpose

Lets one agent start others across a solution's projects and read what they report,
within limits the operator sets, with UZE and not that agent starting each one.

## ADDED Requirements

### Requirement: A maestro works in the solution's directory and is not isolated
The maestro SHALL be the agent a solution's space starts in the solution's own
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
Opening a maestro SHALL also run one UZE process for its solution, in a pane of the
terminal server that no client lists. That process SHALL read requests, take each
checkout, start each worker outside the process tree of whoever asked, and keep its
record. It SHALL keep running when the client closes, and SHALL end its workers before it
ends. A request that cannot start SHALL end as failed, with its reason.

#### Scenario: The maestro's harness ends
- **WHEN** the maestro's harness exits right after asking for a worker
- **THEN** the worker starts and runs

#### Scenario: The client closes
- **WHEN** the client is closed while two workers run
- **THEN** both go on, and a question one asks is there when the client returns

#### Scenario: The process ends
- **WHEN** that process is stopped or killed while two workers run
- **THEN** neither goes on running, and both are died with their checkouts kept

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
so narrowly no worker SHALL start on that harness, with that reason. The workspace SHALL say
what stays within a worker's reach.

#### Scenario: A commit
- **WHEN** such a worker commits, and tries to write the repository's hooks, config and `main` and the person's files
- **THEN** the commit is on its branch, and each other write is refused

#### Scenario: A name for its work
- **WHEN** a worker runs `uze agent work name fix/login` and ends its turn
- **THEN** its branch is `fix/login`, renamed by UZE

#### Scenario: Refs kept another way
- **WHEN** the repository keeps its refs in a reftable and the harness is opened by folder
- **THEN** no worker starts on it there, and the reason names the reftable

### Requirement: A repository that changed while a worker ran holds its delivery
UZE SHALL compare, before a worker starts and after each turn, the repository's `config`,
hooks and `info`, and the branches checked out in no checkout of UZE's, leaving out what UZE
wrote itself. A difference SHALL stop that worker's delivery and SHALL be shown as changed
while it ran, naming what changed and nobody as its author. The operator SHALL be able to go
on, and no agent SHALL.

#### Scenario: A hook appeared
- **WHEN** a hook is in the repository after a worker's turn that was not there before
- **THEN** its work is not delivered, and the workspace names the hook as changed while the worker ran

#### Scenario: The person's own commit
- **WHEN** the person committed to `main` while a worker ran, and says to go on
- **THEN** the worker's work is delivered, and that change is not asked about again

#### Scenario: Nothing changed
- **WHEN** only UZE and the worker's own branch moved
- **THEN** nothing is asked

### Requirement: UZE runs Git in a worker's checkout only where it placed it
Before it runs Git in a worker's checkout, UZE SHALL check that every file by which Git
finds the repository from there is the one UZE registered. Otherwise it SHALL run nothing
there, and SHALL show the work as unreachable with that reason.

#### Scenario: A checkout that names another repository
- **WHEN** a worker's checkout no longer leads to the project's repository
- **THEN** UZE runs no Git there, and the workspace says why

### Requirement: A worker commits unsigned and UZE signs what it delivers
Where signed commits are asked for, UZE SHALL start a worker with signing off for that
process, and SHALL say so on screen. Delivering its work SHALL write each of its commits
again with the person's signature, also where nothing else would rewrite them. A signature
that cannot be made SHALL deliver nothing, leave the branch as it was, and be reported as
that and not as a conflict.

#### Scenario: The branch is already on its target
- **WHEN** signing is on and a worker's two commits sit on the target's tip
- **THEN** both are signed before the push

#### Scenario: The key does not answer
- **WHEN** the person's key cannot sign at delivery
- **THEN** nothing is pushed, no rebase stays paused, and the reason names signing

#### Scenario: A passphrase on a terminal
- **WHEN** the key would ask for its passphrase on a terminal
- **THEN** the delivery ends with that reason and says to unlock the key first

#### Scenario: Signing is off
- **WHEN** neither the person nor the repository asks for signatures
- **THEN** the commits are delivered as today

### Requirement: The person opens the request of a worker's branch
Where a project's settings publish, UZE SHALL push a worker's branch and show the address
the remote answered with for opening a request. Neither UZE, the worker nor the maestro
SHALL open it. The project's `on_publish` instruction SHALL NOT be sent to a worker, and the
workspace SHALL say so.

#### Scenario: A forge that answers with an address
- **WHEN** a worker's branch is pushed and the remote prints an address to open a request
- **THEN** the workspace shows it, and no request was opened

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
ended (exited cleanly with no report), failed (the harness reported an error) or died
(exited with a failure, or its process is gone). The last four SHALL never move, and
waiting SHALL move only to running, by an answer. The harness's own exit status SHALL
be the evidence.

#### Scenario: The maestro ends
- **WHEN** a maestro ends while two workers run
- **THEN** both keep running under the solution's process, and their work is the operator's to deliver

#### Scenario: The process is gone
- **WHEN** a worker's process was killed, or a record says running and no process of the solution holds its lock
- **THEN** the worker is died with its checkout kept, and it no longer counts against the cap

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
the text, in its checkout and with the posture it first ran with. Only the maestro that
started it SHALL do so, or the operator through the client, which no process UZE launched
may pose as.

#### Scenario: The maestro answers
- **WHEN** a maestro answers a worker waiting on it
- **THEN** the worker resumes its session, running again, with the answer as its next turn

#### Scenario: Two answers, one resume
- **WHEN** a maestro answers a waiting worker twice
- **THEN** the worker resumes once and the second answer is refused

#### Scenario: A worker still running
- **WHEN** the maestro answers one that is running
- **THEN** it is refused, and nothing reaches the worker

### Requirement: `team list`, `show` and `wait` read only what the caller started
`uze agent team list` SHALL list the workers the caller started with their project,
branch and state, and `show <id>` SHALL add what the worker reported. `wait` SHALL
return when all are finished, with `--any` when one finishes or asks, or after a timeout
below the harnesses' tool limits, and SHALL lose no event between two calls. An agent
SHALL NOT read one it did not start.

#### Scenario: A question between two waits
- **WHEN** a worker asks while the maestro is not waiting, and the maestro then waits with `--any`
- **THEN** the call returns at once with that question

#### Scenario: Reading another agent's
- **WHEN** an agent runs `uze agent team show` with the identifier of an agent it did not start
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

### Requirement: The team is seen under its maestro
The client SHALL list each worker under its maestro in the sidebar with its project,
state and task in one line, and SHALL set apart those that wait or need the person.
Nothing of this SHALL wait on a repository.

#### Scenario: Two workers
- **WHEN** a maestro has one worker running in `back` and one waiting in `front`
- **THEN** both are under it in the sidebar, each with project, state and task, and the waiting one stands out
