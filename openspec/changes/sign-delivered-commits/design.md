## Context

See proposal.md for why. `rebase_in_slot` (`crates/uze-workspace/src/landing/deliver.rs`) returns
before it calls Git when the branch is already on its target's tip, and Git itself does nothing
there. `paused_rebase` answers a paused rebase with the files in conflict, and an empty list still
reads as a conflict. `uze-git` already names the person's signing program for a write that can sign.

### Measured

Linux (WSL 2), Git 2.53, OpenSSH and GnuPG 2.4.8 with pinentry-curses, throwaway keys, two
unsigned commits. Not measured on macOS or Windows.

| Situation | What happened |
| --- | --- |
| On its target, plain rebase | nothing written, both stay unsigned |
| On its target, `--force-rebase` | both signed, by an SSH and by an OpenPGP key |
| Behind its target, plain rebase | both signed |
| The key is missing | exit 1; paused, no file in conflict, the commit's change staged |
| SSH key with a passphrase, no terminal | the same, at once |
| SSH key with a passphrase, on a terminal | `ssh-keygen` asks on that terminal and waits |
| Locked OpenPGP key, no terminal, no `GPG_TTY` | the same as a missing key, after a second |
| Locked OpenPGP key, no terminal, `GPG_TTY` set | pinentry draws on the terminal it names and waits |
| A program that never answers, its tree killed | no lock file left; paused as with a missing key |

`git commit-tree` takes its message from stdin with no cleanup, refuses a NUL in it, names the
encoding `i18n.commitEncoding` gives, and has no way to write another header.

## Goals / Non-Goals

**Goals:** with signing on, no unsigned commit leaves through a delivery; a key that fails is
reported as that.

**Non-Goals:** verifying a signature, or whose it is; signing where the person does not; signing in
an agent's place while it works.

## Settled decisions

Decided by the operator, for the workers of a maestro: they commit unsigned, and **UZE signs when it
delivers**, with the person's key. It is the same for any isolated agent, so it is built once, for
all.

*Costs.* A key that asks for a touch asks once per commit. One that asks for its passphrase on a
terminal cannot be answered from a delivery, which has none: the delivery fails and says to unlock
the key first. The delivery holds the repository's write lock meanwhile, so the wait has a bound.
An unsigned commit inherited from someone else is signed by the person too.

*Rejected:* opening the key to an agent's sandbox, where one nobody watches signs anything as the
person.

## How it is signed

- **R1. Signing is a step of its own, over objects.** After the gate, and right before the push or
  the fast-forward, `landing/signing.rs` walks the commits the target lacks, parents first. One with
  no signature, or with a parent written again, is written with `git commit-tree -S`: same tree,
  message, author, date and encoding, its parents mapped, and the committer left to Git. One
  `git update-ref` then moves the branch from the tip that was read. No checkout or index is
  touched. Whether a commit has a signature is read from its header; it is not verified.

  *Rejected:* a forced rebase, which was built first. It drops what only a merge holds, signs again
  what somebody else signed, and runs in the agent's checkout, where undoing one that failed
  destroyed what the agent had staged.

- **R2. A failure leaves nothing to undo.** The branch moves last, so a key that fails leaves it, its
  checkout and the work as they were.

- **No rebase of UZE's signs.** Delivering, following the target and joining a subagent rebase with
  `--no-gpg-sign`. A branch that follows its target keeps its commits unsigned until it is delivered,
  and the key is asked for only when the person delivers.

- **What is delivered is what the gate checked.** The tip is read once, after the rebase. Where the
  branch is elsewhere when the gate has passed, or when the signed commits are to replace it, the
  agent moved it: what it did is kept, nothing is delivered, and delivering again checks it all. This
  holds with signing off too. An agent's own commit that meets the move is refused by Git in the same
  way, and is made by running it again.

- **A push that fails keeps the signed commits.** The remote can hold the unsigned ones the agent
  pushed, which the signed ones do not descend from. Its tip is recorded before the branch is
  rewritten, as one a later delivery may replace. Moving the branch back was rejected: a push can be
  reported as failed after the remote took it.

- **The commit delivered is the signed one, by its id.** The push, the fast-forward, the tip recorded
  as published and the one a request is looked up by use it, and not the branch's name, which an
  agent can move after the signature.

- **Each signed commit is read back**, and compared with the one it stands for in everything but the
  signature. If Git changed anything, the delivery names the commit. A header that cannot be
  written, such as `mergetag`, is refused before the key is asked for, and so is an author that is
  not UTF-8. The reason goes to the log: the person's next step is the same.

- **Commits are read as they are stored**, with replacements and grafts off, since a push sends them
  so.

- **The wait is 60 seconds for each commit**, a plain bound on `commit-tree`. A rebase has none.

- **`GPG_TTY` is taken out of the environment of that command**: a locked key would otherwise draw
  its question over the workspace (measured above). One that asks in a window of its own still does.

- **A setting Git cannot read delivers nothing**, rather than being taken as "not signed". What
  counts is Git's effective value, so a repository's own `commit.gpgsign=false` outranks the
  person's, as Git has it.

- **The person's `gpg.program` is used.** The transport answered its second name,
  `gpg.openpgp.program`, with the default, which outranked it.

- **The strip keeps `→ main`** after a refusal, because the work is ready. The reason is in the
  notice, as for any refused delivery. An agent in Recents whose rebase is paused on no file reads
  `rebase paused`, where it read `conflict`.

## Order

It depends on no other of the ten, and lands before `add-maestro`.

## Diagrams

None.

## Candidate ADRs

None: ADR-063 decides it.

## Risks / Trade-offs

- [Commits already published are written again] → only from the first that has no signature, and
  pushed under the lease a rebased branch already has.
- [Another person's commit in the branch carries this person's signature] → said in the docs, and only
  where it had none.
- [A commit cannot be signed unchanged] → the delivery names it, and the person signs it.
- [A key prompts once per commit] → stated in the docs, with unlocking it first.

## Migration Plan

Nothing is persisted. The next delivery of each agent signs what it finds unsigned.

## Open Questions

None that block the work.
