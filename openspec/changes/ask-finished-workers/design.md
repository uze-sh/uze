## Context

See proposal.md for why. `add-maestro` has the worker's record, the process that starts workers, the
answer that resumes a waiting one, and the comparison of the repository around each turn. A worker
that ended has no pane, so nothing can be typed to it.

Measured by the proof of concept, one round per harness on Linux (ADR-063): a worker asked again
after it had finished wrote a word only its first turn held, on Claude Code, OpenCode and
Antigravity, and in one of four rounds on Codex. Of the other three, two proved nothing and one
failed on signing.

## Goals / Non-Goals

**Goals:** work a worker left short is finished by the one that knows it; no click that leads
nowhere on any harness.

**Non-Goals:** a message to a worker that is running; a run UZE starts by itself; typing into a
worker's session.

## Settled decisions

Decided by the operator:

1. **A click on a finished worker's status sends the action's instruction**, as for any agent.
2. **Where a harness does not hold up in repeated rounds, the click offers a new worker instead**,
   in the same checkout.
3. **Interrupted workers are continued by one click, `resume N workers`, and never by UZE.** They
   spend quota and change code. The click continues them within the cap, and those over it are
   queued.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

- **R1. Asking again is a new run.** The process resumes the worker's own session, in its checkout
  and with its posture, with the text as the turn. The earlier run keeps its state, so a finished
  state never moves, and the new one counts against the cap. The comments of a review, a failed check,
  a conflict and the maestro's `team ask` go through the same door. One that is running or waiting is
  not asked: the first is busy, and the second has a question that is the maestro's. One that left the
  tree has no checkout to be asked in: its work is resumed from recent in a free space, or taken up by
  another worker with `--from` its branch. With no maestro running the person can still ask, since the
  process lives with the space.

- **R2. UZE starts no run by itself.** For an agent in a pane, UZE sends an instruction when its own
  delivery leaves a conflict or a failed check. For a worker that would start an unattended run nobody
  asked for. The mark shows, and a click or the maestro starts it.

- **R3. A new worker takes over the checkout.** `--from` a finished worker starts one in its checkout
  and on its branch, with what was not committed, and without its conversation. A branch alone would
  leave those changes behind. It takes the place of the earlier one in the tree.

- **R4. A conflict is resolved where it is.** The rebase is paused in the worker's checkout, as for
  any agent. The worker resolves it and continues there, which writes only what its launch opens.

- **R5. There is one way to continue a worker.** A status click, `team ask`, `resume` and the
  continuing offered by the record `recover` leads to are all R1, with R3 where R1 does not hold.
  What differs is the offer. An interrupted worker was stopped from outside and nothing is wrong with
  it, so several are offered at once and go on from the line. One that died, failed or said nothing may
  do it again, so the line leads to its record first. The text it is given says it was stopped, or how
  it ended, and what its checkout holds. A new worker is also given the task and the last message.

  `resume` is the one item of the line that acts and does not only lead. Its click is the yes of R3
  too, and the hover says how many turns it starts. One over the cap stays interrupted, and shows
  as `queued`, since `waiting` is for an answer. The solution's process starts it when one frees: the person asked for it.
  That request is not kept when the space closes. The maestro is told to leave interrupted workers
  alone unless the person asks.

## Gates before this ships

- Repeated rounds with real models, per harness: the rate decides where asking again is offered.
- A worker stopped in the middle of a turn and continued, per harness. Nobody measured it: the proof
  of concept asked only workers whose turn had ended.
- A worker that resolves a paused rebase in its checkout inside its posture. Nobody measured it.

## Diagrams

`agent-lifecycle.mmd` gains the second run.

## Candidate ADRs

None.

## Order

After `add-maestro`. **No release is cut from `open-solutions` until this one lands.** In `main`, in
between, a click on a finished worker's status opens a shell in its checkout, and an interrupted one
is under `recover <task>`.

## Risks / Trade-offs

- [A session is gone, or its harness changed how it is found] → it is refused and says so, and a new
  worker takes over.
- [One click starts many runs] → the number is in the item, and the cap holds.
- [A click starts an unattended run] → the hover says what it will send and that it starts one, and
  the grant and the cap hold as for any.

## Migration Plan

Additive. A worker finished under the release before can be asked while it is in the tree.

## Open Questions

None that block the work.
