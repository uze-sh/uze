## 1. Order

- [ ] 1.1 R1 and R2 are confirmed or changed, and design.md updated. No other of the ten has to be in main

## 2. Measured first

- [ ] 2.1 Signing through UZE's delivery: unsigned commits on a branch already on its target, on one that is behind, a key that fails, and one that asks for a passphrase, each with a throwaway key. Put the results in design.md, with the platform of each

## 3. The work

- [ ] 3.1 In `landing`, with signing on, a branch with a commit that has no signature is rebased with force by a delivery, even where nothing else would move it (R1). `rebase_in_slot` is told by its caller, and the one at `landing/deliver.rs:163`, which follows the target, never asks for it. Tests: following the target with an unsigned commit, which moves nothing by itself; signing off, all signed, one unsigned, on its target and behind it, and work delivered below its base
- [ ] 3.2 A failed signature is told from a conflict by what Git left, and undone (R2), at a delivery and when a branch follows its target, and only where this call started the rebase. A rebase that stops with no file in conflict is never reported as one. Tests: each, with the branch as it was, and a rebase the agent left paused, which stays
- [ ] 3.3 The wait for a key is bounded, and the write lock is not held past it
- [ ] 3.4 The reason on the strip and in a notice names signing and what to do, per the `design-system` skill

## 4. Proof and docs

- [ ] 4.1 A journey: with a throwaway key, an agent's unsigned commits are delivered signed; with a key that fails, nothing is pushed and the work is still ready
- [ ] 4.2 The page on delivery: signing, keys that prompt, unlocking one first, whose commits are signed, and merges

## 5. Remove what this leaves unused

- [ ] 5.1 The early return of `rebase_in_slot` stays for what has nothing to sign. Nothing else is replaced
- [ ] 5.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [ ] 5.3 `openspec validate --all --strict`, `make check` and the journeys touched
