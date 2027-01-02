## Context

See proposal.md for why. `add-maestro` has the worker's record and the pane that shows it, the
line above the maestro and the journal of state changes. It keeps of a worker's turn only its
last message.

## Goals / Non-Goals

**Goals:** the person can see what a worker did, and where a request of several workers stands,
without reading the maestro's conversation.

**Non-Goals:** typing into a worker's session, or taking it over; changing what a harness
prints, which UZE cannot; messages between workers; opening requests; publishing several
repositories with one act. The last was specified here and is not built: each worker is delivered
from its row, and a second way would need its own account of what is held back.

## Settled decisions

None beyond ADR-063 and `add-maestro`.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

- **R1. The history is read from the harness's own store**, on a thread, the latest events first,
  and UZE keeps no copy. A store in a shape not known yet leaves the record as `add-maestro` shows
  it, and says the events cannot be read.

- **R2. The drawer is built on names the maestro gives.** `team add --request <name>` says which
  request a worker is for. Nothing else knows: a person asks in the maestro's conversation, which
  UZE does not read. So it is measured first, on the four harnesses: how often the maestro names
  it, and whether two workers of one request get one name. If it does not hold, the drawer is not
  built, and the reason is written here. A worker with no name stands apart, and nothing is
  guessed.

  The drawer shows, for each request, its workers with their state and the latest changes of
  state from the journal, and the items of the line above the maestro. It confirms nothing by
  itself, as the line does not.

- **R3. A worker on another harness.** `--harness` takes one that is installed and for which the
  gates of `add-maestro` are met. What that harness does not hold is said for that worker.

## Gates before this ships

- R2's rate, before the drawer is drawn.
- A worker on each harness started by a maestro on each other one.

## Diagrams

None.

## Candidate ADRs

None.

## Order

After `ask-finished-workers`, and last. Its sweep needs the other nine in main.

## Risks / Trade-offs

- [A harness changes its session store] → R1, and the Lab check of its reader.
- [The maestro names one request in two ways] → they are two groups, and the measurement says how
  often.

## Migration Plan

Additive.

## Open Questions

None that block the work.
