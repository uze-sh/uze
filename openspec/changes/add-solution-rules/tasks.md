## 1. Order

- [ ] 1.1 `add-dots` is in main, `project-rules` is archived, since a requirement of it is modified here, its tasks 6.5 and 8.4 moved as design.md says, and R1 is confirmed or changed. The `MODIFIED` delta for `plugin-rules`' promise (D5) is written

## 2. The record and the engine

- [x] 2.1 `rules` in each solution's entry of `state/clones.json`, on its ladder, written by what installs, updates or removes a plugin and by every refresh of the entry
- [x] 2.2 Bring the engine of `test/dots-poc` with its goldens, reading the `.agents/rules/*.md` and the `rules` of the one solution that holds the clone, in the order of D2. In a checkout of no solution, `personal` (D5). Tests: the order of the three, a same file name in each, a `rules.json` in the solution, an undeclared clone, a clone in two solutions, a worktree, the solution's own directory, a folder that is gone, no record, one that does not parse, and one of a shape it does not know
- [x] 2.3 One rule once: the project's registered copy of a plugin leaves the Store's out (R1)
- [x] 2.4 `uze-core`'s reader of rules answers the same set, and the shared table of checkouts holds both to it
- [x] 2.5 Antigravity, files: the always-on and on-demand rules of the solution and its plugins as real files in the launch's own directory under `runtime/`, beside the workspace's instructions, regenerated at each launch so a rule that is gone leaves it. No links
- [x] 2.6 Antigravity, glob rules (D4): the two hooks, composed with the notes' hook by one writer of `hooks.json`, in every launch of a checkout that has a glob rule, in a solution or not. What is kept is per conversation. Tests: notes and no notes, several answers before one model call, two conversations at once, an engine that fails or answers nothing, and no rule given twice
- [x] 2.7 Keep who asked for each installed package, and carry the rule folders of the person's own in the clones record as `personal`, on its ladder
- [x] 2.8 The person's own, in a project of no solution. On Antigravity they come with the launch, as a solution's do: files, and the two hooks for glob rules. Tests: the person's plugin, installed from that project and from another; the same inside a solution, where it does not reach; one the person and the solution both have; one only a solution brought, one nobody is on record for, and a project that holds a copy.
- [x] 2.9 Windows: reported as not delivered, until the engine has a build that runs there
- [x] 2.10 Report, per harness, which rules reach the projects, in `status`, `doctor` and the workspace
- [x] 2.11 `status` names each installed plugin whose rules do not reach the lone project it runs in, and `uze add` as what changes it. In a solution and its projects it names each plugin of the person's whose rules are left out

## 3. Proof, before this is called done

- [ ] 3.1 Lab: turn the solution experiment of `test/dots-poc` into a contract check over a solution `uze dots add` brought and the record UZE wrote: the solution's own always-on and glob rules and a plugin's, read from the Store, reach a worker and the maestro; the solution's `AGENTS.md`, skills and agents reach no worker; an undeclared clone is the control, and gets the rule of a plugin the person installed, which no project of the solution gets. On Antigravity, signed in: the files and the two hooks together, and each rule once. The unsupported parts declared through `bindings.unsupported`
- [ ] 3.2 Lab, Antigravity: take `rules-glob-reaches-model` and `rules-plugin-fires-where-declared` out of `bindings.unsupported`, since a launch of UZE's now delivers them. Keep the vendor's own behaviour as a check with no UZE in the loop, which fails when #1349 is fixed and says to turn off the project's part. Declare signed out
- [ ] 3.3 Lab, Antigravity, what D4 lists as not measured: the terminal interface with both hooks, a resumed conversation, several tool calls between two model calls, and a compaction where the Lab can make one. Results in design.md, and a limit for each that fails
- [ ] 3.4 Once, with real models on the four harnesses: a worker follows a rule of its solution and one of its plugins. Record versions, platform and results in design.md
- [x] 3.5 Journey: bring a solution with a rule of its own and a plugin that ships one, and find no file added to any project nor to the solution
- [x] 3.6 Docs: the pages on rules and solutions and `uze:rules`, which say where a rule goes (the project, the solution, a plugin) and that the maestro's alone goes in `AGENTS.md`; and `docs/architecture/invariants.md` with the test behind it. Redraw the diagram. Run `make artifacts` and `cargo test -p uze-extensions`

## 4. Remove what this leaves unused

The code that copies rules keeps one caller, a project that declares plugins in
`agents.yaml`. It dies with that caller, in `retire-agents-yaml` 6.7.

- [x] 4.1 Nothing of the solution experiment stays beside 3.1: no `conformance/experiments/solution_probe.py` nor `<harness>/solution.py`, which write the record by hand. A scene that answers something no check covers stays only if the question is open, and says so
- [x] 4.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, each `pub` item of the modules touched has a caller outside its own file and its tests, and the engine's goldens are regenerated with the difference read
- [ ] 4.3 `openspec validate --all --strict`, `make check`, the journeys touched and the Lab's contract legs
