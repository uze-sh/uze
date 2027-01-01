## Context

See proposal.md for why. `rebase_in_slot` (`crates/uze-workspace/src/landing/deliver.rs`) returns
before it calls Git when the branch is already on its target's tip, and Git itself does nothing
there. `paused_rebase` answers a paused rebase with the files in conflict, and an empty list still
reads as a conflict. `uze-git` already names the person's signing program for a write that can sign.

Measured in a scratch repository with Git 2.53: two unsigned commits stayed unsigned after a plain
rebase, and both were signed with `--force-rebase`.

## Goals / Non-Goals

**Goals:** with signing on, no unsigned commit leaves through a delivery; a key that fails is
reported as that.

**Non-Goals:** verifying a signature, or whose it is; signing where the person does not; signing in
an agent's place while it works.

## Settled decisions

Decided by the operator, for the workers of a maestro: they commit unsigned, and **UZE signs when it
delivers**, with the person's key, by a forced rebase. Git signs each commit as it writes it. It is
the same for any isolated agent, so it is built once, for all.

*Costs.* A key that asks for a touch asks once per commit. One that asks for its passphrase on a
terminal cannot be answered from a delivery, which has none: the delivery fails and says to unlock
the key first. The delivery holds the repository's write lock meanwhile, so the wait has a bound. Every
unsigned commit of the branch is written again with the person's signature, those it inherited from
someone else included, and a rebase flattens the merges of the branch.

*Rejected:* opening the key to an agent's sandbox, where one nobody watches signs anything as the
person.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

- **R1. The rebase is forced only where a commit has no signature.** For workers alone it could be
  forced always, since none of their commits has one. Most agents of today commit with the key, and
  forcing theirs would change commits already published, and ask for the key again, for nothing. So
  UZE reads whether each commit it delivers carries a signature, which is a header of the commit and
  runs no program. It does not verify it. Forcing is
  delivery's alone: a branch that follows its target by itself, through the same function, is never
  forced.

- **R2. A failed signature is undone.** What Git left tells the two apart: a rebase paused with no
  file in conflict, with signing on, is not a conflict. UZE aborts it, so the branch is as it was, and
  the work stays ready to deliver. It undoes only the rebase its own call has just started. One it
  finds paused, with no file in conflict, is the agent's and is left alone. A rebase that stops with no file in conflict for another reason is
  reported with Git's own words, and never as a conflict.

## Order

It depends on no other of the ten, and lands before `add-maestro`.

## Diagrams

None.

## Candidate ADRs

None: ADR-063 decides it.

## Risks / Trade-offs

- [Commits already published are written again] → only where one of the branch has no signature, and
  pushed under the lease a rebased branch already has.
- [Another person's commit in the branch carries this person's signature] → said in the docs, and only
  where it had none.
- [A key prompts once per commit] → stated in the docs, with unlocking it first.

## Migration Plan

Nothing is persisted. The next delivery of each agent signs what it finds unsigned.

## Open Questions

None that block the work.
