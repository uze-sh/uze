## 1. Order

- [x] 1.1 R1 and R2 are confirmed or changed, and design.md updated. No other of the ten has to be in main

## 2. Measured first

- [x] 2.1 Signing through UZE's delivery: unsigned commits on a branch already on its target, on one that is behind, a key that fails, and one that asks for a passphrase, each with a throwaway key. Put the results in design.md, with the platform of each

## 3. The work

- [x] 3.1 A step of `landing` signs what a delivery carries (R1), after the gate and right before the push or fast-forward. Tests: on its target, a merge with content of its own, a signed prefix, all signed, signing off, a setting Git cannot read, a branch already pushed, and messages of odd bytes
- [x] 3.2 A failed signature leaves the branch and checkout as they were (R2). Tests: a key that fails at once or midway, the branch moved meanwhile, while the gate ran included, a push that fails after signing, work staged, edited and added meanwhile, and a commit that signing would change
- [x] 3.3 The wait for a key is bounded, and the write lock is not held past it
- [x] 3.4 No rebase of UZE's asks for the key. Test: following the target and joining a subagent
- [x] 3.5 Each refusal says what to do next in one line, per the `design-system` skill

## 4. Proof and docs

- [x] 4.1 A journey: with a throwaway key, an agent's unsigned commits are delivered signed; with a key that fails, nothing is pushed and the work is still ready
- [x] 4.2 The page on delivery: signing, keys that prompt, unlocking one first, whose commits are signed, merges, and following a target

## 5. Remove what this leaves unused

- [x] 5.1 Nothing is replaced: `rebase_in_slot` keeps what it did, without signing
- [x] 5.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [x] 5.3 `openspec validate --all --strict`, `make check` and the journeys touched
