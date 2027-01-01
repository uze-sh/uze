## Context

See proposal.md for why, and ADR-063 for where the maestro is born and what was
measured about it. Around it today:

- Isolation is a property of the agent (ADR-053), work is kept in Git refs and a
  checkout is capacity (ADR-062).
- `uze agent work split` cuts a checkout from another agent's branch and records
  the new agent as its child. This change leaves it alone.
- An agent in the operator's checkout is read and never delivered
  (`agent-isolation`), which is what a maestro needs in the solution's directory.
- The launch's context is composed per launch and written into no checkout.
- The terminal runtime is a server that outlives the client (`uze-terminal`). It knows
  nothing of agents, and has no pane that it keeps and its clients do not show.

Measured by the proof of concept, all of it on Linux (ADR-063 has the tables and
versions):

- A maestro in the solution's directory received its own instructions, skill, agent
  and always-on rule on all four harnesses, and its glob rule on all but
  Antigravity. It received nothing of the projects, and read a file of a distant
  one.
- Adding the projects to its session (`--add-dir`) loaded their instructions into it
  on Antigravity. So projects are not added.
- A worker in a worktree received nothing of the maestro's on any harness.
- With real models and a stand-in for the command, one request and one valid round
  per harness: every maestro started two workers through **a loop running outside its
  harness, which watched a directory the command wrote requests to**. Each was in the
  right checkout, used the skill only its project has, and committed. Codex committed
  once the clone's whole `.git` was writable to it.
- The same workers started as children of the maestro's shell worked on Claude Code
  and OpenCode. On Codex and Antigravity the checkout was never made, and why was
  not established.
- With the request given only to the maestro, and the same stand-in: a worker asked
  and ended its turn, was answered, and its session was resumed, committed, and when
  asked again wrote a word only its first turn held. One round each on Claude Code,
  OpenCode and Antigravity, complete. On Codex one of four was. In the first two the
  worker could not run the command that registers its question, and in the second the
  maestro also put an invented value in the task, so nothing was proved. In the third
  the question, the answer and the resuming worked, and the commit failed on signing.
- How each session is resumed: `claude --session-id`, then `--resume`;
  `codex exec resume <thread>`, with the sandbox given again by `-c`;
  `opencode run -s <session>`; `agy --conversation <id>`.
- The harness's own subagent carried the maestro's instructions and nothing of the
  project's on all four. On Claude Code, OpenCode and Antigravity it was born in the
  maestro's directory. On Codex its directory was the project's, and whether from
  birth is not known.

The workers of the proof edited and ran Git. None built or tested anything.

## Goals / Non-Goals

**Goals:**

- An agent that starts others from a problem, within a cap and a grant the
  operator controls, without UZE knowing any team's vocabulary.
- A worker that behaves in its project exactly as an agent the person started
  there, and can do less.

**Non-Goals:**

- Roles: a vocabulary in the core (reviewer, tester), or one a portable agent declares.
- Messages between running agents.
- An atomic delivery across repositories.
- A maestro outside a solution. A solution of one project is valid.
- Changing `uze agent work split|join|list`.
- What `extend-maestro` adds.

## Settled decisions

1. **The maestro is born in the solution's directory.** That is where its
   instructions reach it, and the directory is a Git repository, which one harness
   requires. It is far from every clone, so no harness can climb from a worker to
   the maestro's files.

2. **The maestro coordinates and never edits code.** It writes in its directory only,
   such as the product's specs, and leaves that there uncommitted, for the person. A
   change to a project, however small, is a worker's: otherwise nobody's
   checkout holds it.

3. **A worker always runs in a worktree of its own**, decided by the operator. It comes from
   the project's pool (ADR-062), as every other isolated agent's does, so the record, the
   shelf, the delivery and the screens need nothing new to know it. It gets the project's
   `AGENTS.md`, skills, agents and rules, and the solution's rules, its own and its plugins'
   (`solution-rules`). It inherits nothing else of the solution's. What is only for the
   maestro is therefore never a rule there: it goes in `AGENTS.md`, a skill or an agent.

   A worktree shares the clone's `.git`, so three things close what that leaves open:

   - **A harness with a sandbox is opened the least that commits**: `objects`,
     `refs/heads/agent`, its logs and `worktrees/<slot>`. Measured with Codex 0.174.0 on
     Linux and no model: it commits; hooks, config, the person's files and `main` are
     refused. Renaming the branch is refused too, so a worker's branch is born as
     `agent/<slot>`, and UZE renames it from outside after a turn, by the name the worker
     asked for. A repository whose refs are a reftable has no such folders: there no
     worker starts on a harness that needs them, and the reason says so.
   - **UZE compares the repository before a worker starts and after each turn**, on every
     harness: a digest of the clone's `config`, `hooks/` and `info/`, and where each branch
     points that is checked out in no checkout of UZE's. What UZE itself writes there
     meanwhile is taken into account. A difference stops that worker's delivery and is
     shown as *changed while it ran*, with what changed. It is not an accusation: the person
     may have done it, and goes on with one answer.
   - **UZE runs Git in a worker's checkout through the same guard as in any other agent's**.

   *What stays open*, and the workspace says it: a worker can damage the clone's objects, and
   move or delete the `agent/*` branches of other agents. On OpenCode and Antigravity nothing
   but permission rules holds a write anywhere else by path, and the comparison sees only
   what it compares.

   *Alternative:* a clone of its own that borrows the objects (`git clone --shared`). It was
   measured and holds more, and ADR-063 keeps it as what to take up if this is not enough.

4. **A UZE process per solution starts the workers.** `uze agent team serve
   <solution>`, hidden from help and refused inside an agent UZE launched, holds a lock
   in `state/solutions/<name>/`. It reads request records, checks each, takes the
   checkout, starts the harness and keeps the worker's record.

   - It runs in a pane of the terminal server that clients do not list. Opening a
     maestro opens it, and so does a client that finds a maestro without one. It ends
     when no maestro and no unfinished worker are left.
   - `uze-terminal` gains one fact about a pane, that it is not listed. What runs there
     is the client's business, as for any pane.
   - So it is outside the harness's sandbox, as the loop of the proof of concept was, and
     it survives the client closing.
   - **It takes its workers with it.** Each runs in its process tree, which it ends before
     it ends, and the terminal server ends the pane's whole tree if it cannot. So no worker
     runs without it, and a worker recorded as running with no such process died. Nothing
     has to be adopted, and no process identifier is trusted after a restart.
   - The maestro's launch makes `state/solutions/<name>/requests/` writable and nothing
     else of UZE's. A request is data: the cap, the grant and the project are checked by
     the process, and not by the command that wrote it.
   - `team add` and `answer` refuse at once when the lock is free.
   - A worker that died keeps its checkout and stops counting against the cap.

   *Alternatives:* the terminal server itself (it would have to know agents, and it is
   the process a pane's survival depends on); the client (it closes); the worker as a
   child of the maestro's shell (two harnesses made no checkout); the harness's own
   subagent (it follows the maestro's instructions, not the project's); workers that outlive
   the process (each would have to be found again, and told from a process that took its
   number).

5. **Native subagents are for reading.** The launch tells the maestro so. They are
   not forbidden, because reading several projects at once is what they are good
   for. On the four, the refusal of writes of R1 stopped theirs too.

6. **Wrong paths are closed, and the refusal teaches.** Nothing makes a model
   delegate. What UZE can do is refuse a write in a project, where the harness lets
   it, with a message naming `uze agent team add`.

7. **No message between workers.** A worker that needs another's result is started
   after it, or from its branch with `--from`. The maestro orders.

## Decisions carried from the earlier proposal

Reviewed there, and kept with the words changed to a solution's.

8. **The grant is asked in the client.** The approval verb needs a terminal and
   refuses inside an agent UZE launched, so a maestro cannot grant itself. The
   grant is kept per solution, in the tier of the approval of commands. The cap
   counts records that are not finished, and is checked before a slot is asked
   for. The question says what is being granted: workers change code with no one watching,
   and the project's `gate`, when UZE delivers, runs what they wrote **with the person's own
   authority**, outside any sandbox. That is so for every agent's work today; a worker's is
   the first nobody saw being written.

9. **`worktree` does not govern a worker.** `manual` means "where the operator
   chose", and nobody chose for an unattended start.

10. **No channel between agents.** `work` speaks upward and `team` downward.
    Harnesses read only when they call a verb, so an open socket cannot wake one
    mid-turn and widens what an agent reaches. *Rejected:* a socket; an `ask` from a
    worker that blocks (it meets the harnesses' tool timeouts); an MCP inbox (the same
    pull, nicer to read; possible later).

11. **A worker is a record with a lifecycle, not a pane.** It runs as a headless
    turn. How it ended is the harness's own exit status, kept apart from the
    stream, because a pipe hides it. Each change of state is appended to the
    bounded journal under the launch's key; the snapshot is the truth and the
    journal only wakes the reader.

12. **Answering is a resume, never a keystroke.** `team answer` resumes the
    worker's own session as a new turn and re-applies the posture it first ran
    with. It is one atomic move, so of two answers one resumes.

## Decided by the operator on 2027-01-01

13. **A worker commits unsigned, and UZE signs when it delivers.** Where signing is on, UZE
    starts a worker with it off for that process, and the screen says so. The key stays the
    person's. When UZE delivers a worker's branch with signing on, it always forces the
    rebase, and Git signs each commit as it writes it again. Nothing looks for signatures.

    Forcing it is needed because `rebase_in_slot` returns before calling Git when the branch
    is already on its target's tip, and Git itself does nothing there. Measured in a scratch
    repository with Git 2.53: two unsigned commits stayed unsigned after a plain rebase, and
    both were signed with `--force-rebase`. A gate proves it through UZE.

    *Costs.* A key that asks for a touch asks once per commit. One that asks for its
    passphrase on a terminal cannot be answered from a delivery, which has none: the delivery
    fails and says to unlock the key first. A key that fails leaves Git's rebase stopped with
    no file in conflict, and that is told apart from a conflict, undone and reported as
    signing. The delivery holds the repository's write lock meanwhile, so the wait has a bound.

    *Rejected:* stopping the worker at its first commit, which makes a team with signing on
    useless; opening the key to the sandbox, where an unattended agent signs anything as the
    person.

14. **At most eight workers at once.** One key, `[team] max_workers` in `config.toml`, because
    how many agents a machine can run belongs to the machine. A worker that waits counts.
    `dots.yaml` says nothing of it. Eight builds at once can exhaust a small machine, so the
    key's documentation says to lower it there, and the maestro's instructions tell it to
    start only as many workers as the task needs. UZE throttles nothing by itself.

15. **UZE pushes, and the person opens the request.** Delivering a worker's branch pushes it,
    as the project's settings say, and shows the address the remote answered with, which
    most forges print for opening one. Neither the worker nor the maestro opens it: R3 allows
    a worker no such command, and a request speaks in the person's name. A project's
    `on_publish` line, which asks the agent of a checkout to open one, is not sent to a
    worker, and the screen says so.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

- **R1. "Never edits code" is an instruction first and a permission where a
  harness has one.** The launch tells the maestro so, and denies writes outside
  its directory where that can be carried. Where it cannot, the workspace says the
  limit is not enforced there. Measured once each, against a launch with no refusal in
  which all wrote, the file tool, the shell and a native subagent were all refused in a
  project:

  | | How |
  | --- | --- |
  | Claude Code | a permission `deny`, and the sandbox's `denyWrite`, with reading allowed explicitly |
  | Codex | `workspace-write` with the projects not writable, which the kernel enforces |
  | OpenCode | `edit` denied on the projects, and a shell allowed only `echo` |
  | Antigravity 1.6.7 | a `deny` rule on `write_file(<path>)`, which also met the subagent |

  Two limits follow. OpenCode's shell is held by what it may run and not by where it
  writes. A maestro has to read projects, so its real list is longer than `echo`, and **that
  list was not measured**: the Lab check uses it as it ships, and it is kept to commands that
  only read. On Antigravity a headless turn ends at its first refusal. A worker there stops
  at the first thing it may not do, and is shown as needing the person.

- **R2. The maestro never writes what decides its own limits**: in the solution's directory,
  its `.git`, `.agents/` and `dots.yaml`, and the files a harness loads as its configuration
  from there, which each integration already names for `add-dots`. They are inside the
  directory it may write, so the refusal is another rule than R1's, and **nobody measured
  it**. It is a gate. With `.git` refused the maestro commits nothing, and the person
  commits what it wrote.

- **R3. What a worker may do without asking.** Edit inside its checkout; run Git there;
  run `uze agent work`; and run the project's `setup` and `gate` lines the operator
  already approved, as they are written. Anything else is refused by the harness and the
  worker reports it with `work waiting`. The approval is the one commands already have,
  so a worker runs nothing the operator did not read. Each harness states it in its own
  terms. Where one can only match a command by its beginning, or not at all, the
  workspace says so. **Running a build or a test under it was not measured.** It is a gate,
  because a worker that cannot test is half a worker.

- **R4. Where the team is seen.** Each worker sits under its maestro in the sidebar:
  project, state, and the task in one line. It is drawn by UZE from its records and not by
  the harness, so it is the same on the four. A summary inside the maestro's pane is not in
  this delivery: the sidebar says the same.

- **R5. The maestro passes a request on and marks what is open.** In a Codex round the
  maestro filled in something it did not know, and put the invented value in the task.
  Its launch tells it to give the person's words, to mark as open what they did not say,
  and to let the worker ask. It is an instruction, so its effect is measured with the
  delegation rate.

- **R6. A worker that cannot report does not start.** A worker with no `uze agent
  work` within reach could not register its question, and ended as if done. The process
  of decision 4 proves the verbs answer in the worker's own environment before its turn
  begins, and a turn that ends with no report is shown as needing the person.

## After a worker finished

A finished worker is not asked again in this delivery. When its branch conflicts, the rebase
stays paused in its checkout, as today, and when its gate fails the work stays there. Either
way the list of changes shows it, and the person opens an agent in that checkout. Where no
rebase is paused, the maestro can also ask for a new worker `--from` that branch.
`extend-maestro` lets the same worker go on.

## Gates before this ships

Two were met as feasibility: a question answered by resuming, and the refusal of writes
in a project. One round shows a harness can, not that every release does, so the Lab
contract that proves both on each release is still a task.

These nobody measured. Each has a task, and the maestro is not offered on a harness
until its answer is known and what it lacks is said there.

- Running the project's build and tests inside R3's posture.
- The narrow roots of decision 3 with a model, on macOS and Windows, and in Claude Code's
  sandbox.
- Signing at delivery through UZE, with the rebase a no-op (13).
- Refusing the maestro's writes to what R2 names, and R1 with the shell a maestro really has.
- How often an ambiguous request is delegated rather than done by the maestro or by
  a native subagent. One clear request per harness says nothing about it.
- Whether a worker's own native subagent inherits the worker's project, which is
  what research inside a worker depends on.
- Anything at all on macOS and Windows with a real model.

## Diagrams

`agent-lifecycle.mmd` gains the request, the start by UZE's process and the worker's
states; `workspace-components.mmd` gains the team service and that process.
`subagent-checkouts.mmd` stays as it is.

## Candidate ADRs

- A worker is a record UZE keeps, started by a UZE process of its solution, which it never
  outlives, and never by the agent that asked (4, 11 and 12): it binds every later surface that shows agents.

## Order

After `open-solutions`, whose space the maestro opens in and whose list shows the
workers' work.

## Risks / Trade-offs

- [The maestro does the work itself, or with a native subagent] → 5 and 6, and the
  rate is a gate.
- [A request is written by something else in the maestro's session] → the process checks it
  against the cap, the grant and the declared projects, and a task is only ever given to a
  worker under R3.
- [A maestro started by hand, with no workspace] → `team add` refuses and says how to
  open one.
- [A harness, or a later release of one, cannot stop a maestro's edit in a project]
  → R1, the Lab check, and the edit shows in the list
  of changes under that project's clone, with no agent named.
- [Disk: several projects times several workers] → the pool reuses its checkouts (ADR-062),
  and `max_workers` bounds them.
- [Eight builds exhaust a small machine] → the key, its documentation and the maestro's
  instructions (14).
- [The person commits or changes the config while a worker runs, and its delivery stops] →
  one answer goes on, and the message says what changed and blames nobody.
- [A delivery runs code nobody saw being written] → the grant says so (8), and the change can
  be read before it is delivered.
- [A harness reports a denial in its own way] → the worker's own `work waiting`
  is the uniform signal, and a turn with no report needs the person.
- [A waiting worker keeps its checkout] → it counts against the cap.
- [A worker in another project may not resume as an ordinary launch does] →
  proven against the real harness in the Lab before the verb ships.

## Migration Plan

Additive.

## Open Questions

- Whether `team wait`'s default timeout stays below every harness's tool limit.
- Whether two maestros may work in one solution. Until decided, one.
- Why workers started from the maestro's shell made no checkout on two harnesses. It
  decides nothing here, since they are not started there.
