## 1. Order

- [ ] 1.1 `retire-agents-yaml` is in main, and this design's R1 and R2 are confirmed or changed, and design.md updated

## 2. Opening a solution

- [ ] 2.1 The picker of `+ space` in the sidebar's column (D1), per the `design-system` skill. Its column, selection, window and keys come from the directory picker, `src/ui/root_picker.rs` and `render_root_picker` in `src/ui/orchestrator/render/popups.rs`. Its list is new, since that one filters paths. Rows: a free space, the solutions of this machine with the ones already open, and `clone from URL…`, which opens 2.6 as a pasted URL does. Tests: no solution on the machine, a name that matches one, one already open, a URL, nothing typed, part of a name and the whole of it, and the column as it was after Esc
- [ ] 2.2 The persisted workspace gains the optional solution of a space, by name, on its ladder. A solution that is gone leaves the space as an ordinary one
- [ ] 2.3 Open a solution from the ones this machine has, or from a Git URL (2.6), through the dots service, on a thread, with the steps and the approval drawn from a read model. A failed step is retried alone, the step of a shared solution's projects asks their folder, and a clone that is gone asks where it went
- [ ] 2.4 Add a repository, in a dialog with a folder picker (D1), through `uze dots project add`'s service. The picker is `root_picker.rs` whole, drawn in the dialog, with what each repository says beside it read on a thread. A Git URL opens 2.6 from it. Tests: a folder that is no repository, one in this solution, one in another, one with no remote, a long path, and cancelling the clone, which goes back to the picker. Opened from the list of Settings (`retire-agents-yaml`, R3)
- [ ] 2.5 The spec surface reads `specs:`, and `uze-dots` reads and refuses it as the delta says
- [ ] 2.6 The dialog that clones from a URL, one for a solution and for a repository of one, per the `design-system` skill (D1). Tests: the name filled in and edited, a name taken, a URL pasted in the picker, and cancelling, which goes back to where it was opened from with nothing on disk

## 3. From a free space

- [ ] 3.1 The read model of what a space would bring: each repository its agents work in, and each left out with its reason. Tests: no remote, in another solution, a directory that is no repository, two agents in one project, a worktree of a project, and a space with no agents
- [ ] 3.2 `New dots from space…` in a free space's menu, and its dialog, per the `design-system` skill: centred, a name, the repositories, and what stays and what changes (D2). Settings are carried by the code of `uze dots init`
- [ ] 3.3 The new space above, the old one unchanged; a space with no agents becomes it. Test that no agent, checkout or shell is touched, and that no clone has a changed file

## 4. What is written beside a name

- [ ] 4.1 The word `dots`, in the one place that names a space, so each surface gets it
- [ ] 4.2 In a free space, the name of a project's solution in that project's Settings, and `dots` on the agent's row where it fits
- [ ] 4.3 No word on screen, in help or in a report says *solution*: a test over the text the client and the CLI draw

## 5. Closing

- [ ] 5.1 One function closes a space, whatever asked: the menu, the keyboard and the focused layout's menu. It answers from what the sidebar already read, and asks as D5 says. Tests: nothing to ask, an agent working, one with changes, and the last space

- [ ] 5.2 `Close space` in every space's menu, an action of its own in `uze-keys` with its label, so a tab keeps `Close tab` and its key. Tests: both menus, a free space's and a solution's, and no space's menu with `Close tab`

## 6. Proof, docs and records

- [ ] 6.1 Journeys: open a shared solution with one project unreachable, and retry it; make a solution from a space with agents in two projects and one folder with no remote, and find the old space as it was; close a space with uncommitted work, decline, then accept and resume the agent
- [ ] 6.2 Docs: the pages on spaces and solutions, and the glossary. The rule on closing goes into the `design-system` skill
- [ ] 6.3 Redraw `workspace-components.mmd`. Run `make artifacts` and `cargo test -p uze-extensions`

## 7. Remove what this leaves unused

- [ ] 7.1 The direct `CloseSpace` of `dispatch_menu_action`, and any other that skips 5.1
- [ ] 7.2 Naming a space after it is made, which the picker replaces: `naming_new_space` and `name_the_new_space` in `orchestrator.rs`, their call in `events.rs` and what `session/manage.rs:31` sets. Renaming a space stays
- [ ] 7.3 The launch-hook experiments, made to measure an observer that is not built: `conformance/experiments/{antigravity,claude,codex,opencode}/launch-hook.py`. The comments that cite one say what their own experiment shows instead: `agent-context.py` of `antigravity`, `codex` and `opencode`, and `codex/user-invocation.py`. Nothing under `crates/` or `src/` is there for the observer: the trust hash in `codex/trust.rs` serves the shipped hooks and launch context, and stays
- [ ] 7.4 Nothing here is for an earlier release beyond the rung of 2.2
- [ ] 7.5 `git grep -nE 'launch-hook|LAUNCH_HOOK|UZE_AGENT_TRAIL|naming_new_space|name_the_new_space' -- ':!CHANGELOG.md' ':!docs/adr' ':!openspec'` finds nothing, and `git grep -n 'ClientRequest::CloseSpace' -- src/ui ':!src/ui/orchestrator/tests/context_menu.rs'` finds one
- [ ] 7.6 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [ ] 7.7 `cargo deny check`, goldens and `make attributions` regenerated, `openspec validate --all --strict`, `make check` and the journeys touched
