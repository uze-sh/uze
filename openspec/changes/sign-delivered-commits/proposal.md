## Why

Where a person signs their commits, work UZE delivers can reach the target unsigned. A delivery
signs only what its rebase writes again, and it writes nothing when the branch is already on its
target. An agent that committed without the key, because its sandbox cannot reach it, has its
commits delivered as they are. And a key that fails while rebasing stops the rebase with no file in
conflict, which the workspace reports as a conflict of no files.

## What Changes

- **With signing on, what UZE delivers is signed**: after the gate, and right before the push or
  the merge, each commit with no signature is written again with the person's, and so is each one
  above it. Nothing else of them changes, and the checkout is not touched.
- **No rebase of UZE's signs**, so none can stop for a key.
- **A signature that fails is told from a conflict.** Nothing is delivered, the branch is as it
  was, and the reason names signing.
- **Waiting for a key has a bound.**

It serves every isolated agent there is today, and needs nothing of a solution. `add-maestro` needs
it, since its workers commit unsigned. So it can land at any time before that one.

One of the ten deliveries of ADR-063, listed seventh.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worktree-policy`: what a delivery does where commits are signed.

## Impact

- `uze-workspace`: `landing/signing.rs`, called by a delivery; the rebases of `landing` and of a
  subagent's join.
- `uze-git`: an entry that carries bytes, and the person's `gpg.program`.
- `src/ui`: what Recents calls a rebase paused on no file.
- Docs, tests. No file, setting or verb is added.
