## Context

See proposal.md for why. `add-maestro` has the worker's record, which never leaves a finished
state, the process that starts workers, and the comparison, the signing and the push of a
delivery. It leaves a finished worker alone.

Measured by the proof of concept, one round per harness on Linux (ADR-063): a worker asked
again after it had finished wrote a word only its first turn held, on Claude Code, OpenCode
and Antigravity, and in one of four rounds on Codex. Of the other three, two proved nothing and
one failed on signing.

## Goals / Non-Goals

**Goals:** the worker that made a change is the one that corrects it; the person can see what a
worker did; a piece of work over several repositories is published with one act.

**Non-Goals:** typing into a worker's session, or taking it over; an atomic delivery across
repositories; messages between workers; opening requests.

## Settled decisions

None beyond ADR-063 and `add-maestro`.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

- **R1. A finished worker can be asked again.** The one that changed a repository is the one
  that answers for it (`open-solutions`, R1). So that a finished state never moves, `team ask`
  starts a new run of the same agent, with its session, its checkout and its posture, and the
  earlier run keeps its state. It counts against the cap, and the repository is compared
  around it as around the first. Where its checkout was given back to the pool, its branch is
  placed in one again as resumed work is today. A harness that finds a session by its
  directory needs the same one, so this is measured per harness, and where the session cannot
  be found the run is refused and says so.

- **R2. A conflict is the worker's to resolve, in its checkout.** The rebase is paused there,
  as for any agent, and `team ask` names it. The worker resolves it and continues, which
  writes only what its launch already opens.

- **R3. Publishing all.** The person asks once, and the question lists every checkout, what
  it will run with their authority, and what is held back and why. UZE delivers each alone, as
  its project's settings say, and shows the address each remote answered with. The person
  opens the requests. The maestro is told each outcome. Nothing is presented as atomic.

- **R4. A worker on another harness.** `--harness` takes one that is installed and for which
  the maestro's gates are met. What that harness does not hold is said for that worker.

- **R5. The view reads the harness's own store**, on a thread, the latest events first, and
  UZE keeps no copy. A store in a shape not known yet shows the task, the state and the
  summary, and says the events cannot be read.

## Gates before this ships

- A session resumed after its worker finished, per harness and release, as a Lab contract.
- The same in a checkout its branch was placed in again.
- A conflict resolved by a worker in its checkout, inside its sandbox.
- A worker on each harness started by a maestro on each other one.

## Diagrams

`agent-lifecycle.mmd` gains the second run.

## Candidate ADRs

None.

## Order

After `add-maestro`, and last. Its sweep needs the other seven in main.

## Risks / Trade-offs

- [A long session costs more at each new run] → the maestro can start a new worker from the
  branch instead, and its instructions say when.
- [One question for several deliveries hides one of them] → each is listed, and one that is
  held back is never included.
- [A harness changes its session store] → R5, and the Lab check of its reader.

## Migration Plan

Additive.

## Open Questions

None that block the work.
