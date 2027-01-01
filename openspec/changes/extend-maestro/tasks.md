## 1. Order

- [ ] 1.1 `add-maestro` is in main, R1 to R5 are confirmed or changed, and design.md updated

## 2. Gates

- [ ] 2.1 Lab contract check, per harness and release: a finished worker is asked again, and has its first turn and its checkout; and the same after its branch was placed in a checkout again
- [ ] 2.2 Lab contract check, per harness: a worker resolves a paused rebase in its checkout inside its posture
- [ ] 2.3 Lab, each pair of harnesses: a maestro on one starts a worker on the other, which has its project's instructions and nothing of the maestro's
- [ ] 2.4 Put the results in design.md, with the platform of each, and name the harnesses where one of these is not offered

## 3. Asking again

- [ ] 3.1 `team ask` as a new run of the record, through the process that starts workers, with the comparison of the repository around it. Tests: done, ended, failed and died, a checkout given back, a session that is gone, the cap, and another maestro's worker
- [ ] 3.2 A conflict told to the worker with its files, and the work offered again when it is resolved
- [ ] 3.3 The list of changes sends a worker's commit, conflict and failed check through the same path as any agent's (`open-solutions`, R1)
- [ ] 3.4 `--harness` in `team add`
- [ ] 3.5 The maestro's instructions: when to ask again and when to start another `--from` the branch. Classify the verb in `command_performance.rs`

## 4. The client

- [ ] 4.1 The read-only view, per the `design-system` skill, from the harness's session store, on a thread
- [ ] 4.2 Publish all (R3): one question, a delivery each, and the outcomes told to the maestro

## 5. Proof and docs

- [ ] 5.1 Journey: a worker whose gate failed is asked again and passes, and two repositories are published with one act, each address shown
- [ ] 5.2 The maestro's page, `agent-cli.mdx` and the glossary. Redraw `agent-lifecycle.mmd`. Run `make artifacts` and `cargo test -p uze-extensions`

## 6. Remove what the eight left unused

- [ ] 6.1 Run the closing patterns of `remove-agents-lock` 6.11, `marketplace-surfaces` 9.10, `retire-agents-yaml` 6.12 and `open-solutions` 6.5 again, and explain or remove each match. Read the crate docs, `AGENTS.md`, `.agents/rules`, the Skills, the diagrams and `invariants.md` for a sentence about a project that declares, a lock, an extension of a plugin, or a copied rule
- [ ] 6.2 List every `pub` item of the workspace's crates with no caller outside its own file and its tests, and remove, narrow or justify each. Count `allow(dead_code|unused…)` against the base of `remove-agents-lock`: none was added
- [ ] 6.3 `cargo machete` and `cargo deny check` over the workspace. A dependency nobody uses goes, and CREDITS with it
- [ ] 6.4 The `Earlier` entries the eight added are one per thing found on a machine, each with a floor or a stated reason for none, in the homes the `earlier-releases` rule names. That rule's table names `src/cli/earlier.rs`, and the file is `src/earlier.rs`: the table is corrected
- [ ] 6.5 No OpenSpec change the eight replace is still open, and no spec in main still requires a project's file or a lock. Each of the eight was archived with its own pull request
- [ ] 6.6 `openspec validate --all --strict`, `make check`, `make ci`, every journey and the Lab on the four harnesses, from a clean checkout
