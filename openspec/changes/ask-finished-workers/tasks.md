## 1. Order

- [ ] 1.1 `add-maestro` is in main, R1 to R4 are confirmed or changed, and design.md updated

## 2. Gates

- [ ] 2.1 Lab contract check, per harness and release: a finished worker is asked again, and has its first turn and its checkout
- [ ] 2.2 Repeated rounds with real models on each harness, the rate written in design.md before the code: where asking again does not hold up, it is not offered there and a new worker is (R3)
- [ ] 2.3 Lab contract check, per harness: a worker resolves a paused rebase in its checkout inside its posture

## 3. The work

- [ ] 3.1 `team ask` as a new run of the record, through the process that starts workers, with the comparison of the repository around it (R1). Tests: done, ended, failed and died, running and waiting refused, one that left the tree, a session that is gone, and the cap
- [ ] 3.2 `team add --from` a finished worker takes its checkout, its branch and its row (R3). Tests: uncommitted changes, one still running, and the earlier record kept
- [ ] 3.3 A conflict told to the worker with its files, and the work offered again when it is resolved (R4)
- [ ] 3.4 One door for what is sent to an agent: into the pane of one that has it, and `team ask` for a worker. The status click and the comments of a review use it, and on a harness of 2.2 that did not hold they offer 3.2
- [ ] 3.5 The maestro's instructions: when to ask again and when to start another. Classify the verb in `command_performance.rs`

## 4. Proof and docs

- [ ] 4.1 Journey: a worker that did not commit is asked to from its status and is delivered; another whose work conflicts is asked and is delivered
- [ ] 4.2 The maestro's page, `agent-cli.mdx`, and `agent-lifecycle.mmd` redrawn. Run `make artifacts` and `cargo test -p uze-extensions`

## 5. Remove what this leaves unused

- [ ] 5.1 The shell a click on a finished worker's status opened (`add-maestro`, R4), with its hint and its test. A shell beside a worker, opened as beside any agent, stays
- [ ] 5.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [ ] 5.3 `openspec validate --all --strict`, `make check`, the journeys touched and the Lab's contract legs
