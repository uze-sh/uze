## 1. Order

- [ ] 1.1 `ask-finished-workers` is in main, R1 to R3 are confirmed or changed, and design.md updated

## 2. Measured first

- [ ] 2.1 With real models on the four harnesses, several requests of several workers each: how often the maestro gives `--request`, and the same name to the workers of one request. Put the rate in design.md and decide there whether 3.2 and 3.3 are built; if not, their requirement leaves this change
- [ ] 2.2 Lab, each pair of harnesses: a maestro on one starts a worker on the other, which has its project's instructions and nothing of the maestro's. Name in design.md the harnesses where it is not offered

## 3. The work

- [ ] 3.1 The history in a worker's record, from each harness's session store, on a thread, with a Lab check per harness that the reader reads what a session wrote
- [ ] 3.2 `--request` in `team add`, in the worker's record, and in the maestro's instructions
- [ ] 3.3 The drawer, per the `design-system` skill, opened from the row above the maestro and by a key
- [ ] 3.4 `--harness` in `team add`

## 4. Proof and docs

- [ ] 4.1 Journey: two requests with a worker on another harness in one of them, read in the drawer, and one worker's history opened
- [ ] 4.2 The maestro's page, `agent-cli.mdx` and the glossary. Run `make artifacts` and `cargo test -p uze-extensions`

## 5. Remove what the ten left unused

- [ ] 5.1 Run the closing patterns of `remove-agents-lock` 6.11, `marketplace-surfaces` 9.10, `retire-agents-yaml` 6.12 and `open-solutions` 7.5 again, and explain or remove each match. Read the crate docs, `AGENTS.md`, `.agents/rules`, the Skills, the diagrams and `invariants.md` for a sentence about a project that declares, a lock, an extension of a plugin, or a copied rule
- [ ] 5.2 List every `pub` item of the workspace's crates with no caller outside its own file and its tests, and remove, narrow or justify each. Count `allow(dead_code|unused…)` against the base of `remove-agents-lock`: none was added
- [ ] 5.3 `cargo machete` and `cargo deny check` over the workspace. A dependency nobody uses goes, and CREDITS with it
- [ ] 5.4 The `Earlier` entries the ten added are one per thing found on a machine, each with a floor or a stated reason for none, in the homes the `earlier-releases` rule names. That rule's table names `src/cli/earlier.rs`, and the file is `src/earlier.rs`: the table is corrected
- [ ] 5.5 No OpenSpec change the ten replace is still open, and no spec in main still requires a project's file or a lock. Each of the ten was archived with its own pull request
- [ ] 5.6 `openspec validate --all --strict`, `make check`, `make ci`, every journey and the Lab on the four harnesses, from a clean checkout
