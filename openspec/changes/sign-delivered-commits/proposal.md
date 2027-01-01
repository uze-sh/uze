## Why

Where a person signs their commits, work UZE delivers can reach the target unsigned. A delivery
signs only what its rebase writes again, and it writes nothing when the branch is already on its
target. An agent that committed without the key, because its sandbox cannot reach it, has its
commits delivered as they are. And a key that fails while rebasing stops the rebase with no file in
conflict, which the workspace reports as a conflict of no files.

## What Changes

- **With signing on, what UZE delivers is signed**: a branch with a commit that has no signature
  is written again before it is pushed or merged, also where nothing else would move it.
- **A signature that fails is told from a conflict.** Nothing is delivered, no rebase stays
  paused, and the reason names signing.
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

- `uze-workspace`: `landing/deliver.rs`, and how a paused rebase is read.
- `uze-application`, `src/ui`: the reason shown.
- Docs, tests. No file, setting or verb is added.
