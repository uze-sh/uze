## 1. Order

- [x] 1.1 `remove-agents-lock` and `marketplace-surfaces` are in main, and the name `dots` is free. Add the `MODIFIED` deltas `machine-uninstall` needs (design.md, Order)
- [ ] 1.2 The decisions marked for review (R1 to R6) are confirmed or changed, and this design updated

## 2. The file and the record (`uze-dots`)

- [x] 2.1 The crate, its layering rule in `tests/architecture/layering.rs`, and its line in `AGENTS.md`
- [x] 2.2 `dots/` in `UzeHome`, in the authored tier, entered by no sweep, and `state/clones.json` in the record tier. The `persistence-tiers` rule says so
- [x] 2.3 Read `dots.yaml`: `marketplaces` and `projects`, everything else refused by name (a path, a repeated key, plugins under a project, a section nothing reads yet), names that are one directory, a source in its reduced identity with no credentials in it, comments kept on a write
- [x] 2.4 `state/clones.json` with its shape, ladder and lock: per solution its directory, the digest of the `dots.yaml` last read, and where each project is cloned. `uze-dots` takes its path from the caller
- [x] 2.5 Find the solution of a directory through the record: the solution's own directory, a clone, any worktree of it
- [x] 2.6 One clone, one solution (D4): refused by name, with nothing written
- [x] 2.7 One operation at a time on a solution: every edit to `dots.yaml` takes its lock (`Solution::begin`)
- [x] 2.8 Every command that runs for a solution brings its entry in step (`ClonesRecord::bring_in_step`)
- [x] 2.9 The offer to clone again where D4 refuses. Tests: accepted, declined, and with no terminal
- [x] 2.10 That lock's path in `UzeHome`, in `state/`, held by every command that changes a solution or clones for it
- [x] 2.11 A clone is accepted only with the declared remote, and a project declared for another repository is not given the one it had
- [x] 2.12 Making a solution: the repository with its `dots.yaml` (`Operation::create`), and an empty one prepared (`Operation::bring`)
- [x] 2.13 The solutions of the machine, where each project is, and what is not committed or not pushed, for `list`, `status` and the purge
- [x] 2.14 Whether a clone may be recorded, asked before anything is written, for the offer of 2.9

## 3. `uze dots`

- [x] 3.1 `init <name>`: the repository with `dots.yaml`, no `AGENTS.md`, no commit, no remote. In a project, declare it by its remote and reference the clone
- [x] 3.2 `add <git> [folder]`: clone the solution, then its projects into the folder, using a clone with the same remote that is there or recorded for no solution. An empty repository is prepared as `init` would. Nothing is left behind by a refusal
- [x] 3.3 Acquire what a shared `dots.yaml` names with the care remote repositories already get, and never run anything from it
- [x] 3.4 List a harness's own configuration found in the solution (R6). `IntegrationPort` answers which files its harness loads from a directory. A Lab check per harness that the list covers what a session there loads
- [x] 3.5 The yes over that list for any launch UZE makes in the solution's directory (R6), kept by digest beside the approval of commands. Tests: none found, agreed, changed by a pull, a launch with no terminal, and an agent that tries to answer
- [x] 3.6 `list`, and `project add <git|directory>` with `--dots`. Tests: a directory with no remote, a name already declared, outside a solution with none named
- [x] 3.7 Classify every verb in `command_performance.rs`. Help and reports per the `design-system` skill

## 4. In a solution's directory

- [x] 4.1 `uze add`, `remove`, `install` and `status` there act on `dots.yaml` and on no project. `install` clones what is missing, each failure reported alone
- [x] 4.2 A recorded clone that is not there: ask where it went, accept it only with the declared remote, or clone it again on request
- [x] 4.3 The launcher brings the record in step before a harness starts (D6). Tests: a project a plain `git pull` added and one it took out, an unchanged file costing one comparison, and a `dots.yaml` that does not read, which starts the session all the same

## 5. Uninstalling

- [x] 5.1 `uze uninstall` keeps `dots/` and says where it is, in its plan and in its report
- [x] 5.2 `--purge` checks every solution before `detach_everything`, and again under the lock it takes to act. Both ways `uninstall.rs` removes the home stand behind that check: `remove_all_but`, when vendor stores are kept, and `remove_path` of the whole home. Tests for both, each with work uncommitted, untracked, committed and not pushed, stashed, on a branch with no remote, and with no remote at all
- [x] 5.3 `--force` goes on, and the plan names what is lost. `--yes` does not imply it
- [x] 5.4 `install.sh --uninstall --purge` and `install.ps1 -Uninstall -Purge` pass the refusal on with its exit code and name the command that forces it. Cases in `tests/scripts/`

## 6. Proof, docs and records

- [x] 6.1 Journeys: make a solution from one cloned project without moving it; bring it on a second machine; move a clone and say where it went; two solutions sharing a project. Each ends with `git status` clean in every project. A purge refused and then forced is an acceptance test
- [x] 6.2 Docs: a page for solutions and `dots.yaml`, the CLI reference, the glossary, the uninstall page. The `cli-commands` rule, `AGENTS.md`, and `docs/architecture/invariants.md` (what a purge may remove, with its test)
- [x] 6.3 Redraw the diagrams design.md names. Run `make artifacts` and `cargo test -p uze-extensions`

## 7. Remove what this leaves unused

This change adds. The inventory of 2027-01-01 found nothing whose last caller it takes
away: `agents.yaml` and its reader serve projects until `retire-agents-yaml`.

- [x] 7.1 `dots.yaml`'s editor is the manifest's, `project/manifest/edit.rs`, called and not copied. `retire-agents-yaml` moves it
- [x] 7.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added. Clippy says nothing of an unused `pub` item across crates, so grep each `pub` item of `uze-dots` for a caller outside its own file and its tests
- [x] 7.3 `cargo deny check`, each dependency of a touched `Cargo.toml` named in that crate's sources, `make attributions`, `openspec validate --all --strict`, `make check` and the journeys touched
