## 1. Order

- [ ] 1.1 `retire-agents-yaml` is in main, and R1 and R2 are confirmed or changed, and design.md updated

## 2. Opening a solution

- [ ] 2.1 The persisted workspace gains the optional solution of a space, by name, on its ladder. A solution that is gone leaves the space as an ordinary one
- [ ] 2.2 Open a solution from the ones this machine has, or from a Git URL and a folder for its clones, through the dots service, on a thread, with the steps and the approval drawn from a read model. A failed step is retried alone
- [ ] 2.3 The new agent's popup offers the solution's projects first
- [ ] 2.4 The spec surface reads `specs:`, and `uze-dots` reads and refuses it as the delta says

## 3. Changes by repository

- [ ] 3.1 A read model in `uze-application`: the entries of a space, grouped by repository, each with its checkout, branch, agent or the reason none is named, counts and state. In a solution they are the declared projects with a clone in `clones.json`, UZE's checkouts of each and the clone, a clone that is missing, and the solution's own repository; outside one, UZE's checkouts of the repositories the space works in
- [ ] 3.2 Each checkout is measured on a thread and arrives on its own. Domain tests for the clone with one agent in it, a checkout two agents share, one whose agent ended, a clone that is gone, the solution's own repository, and a repository not declared
- [ ] 3.3 The list in the client, per the `design-system` skill. An entry opens the code surface on its checkout and leaves the selected agent selected

## 4. Acting on a listed change

- [ ] 4.1 Route a commit, conflict or failed-check instruction to the agent the entry names. Test that no other agent receives it, and that an entry with no agent sends nothing
- [ ] 4.2 Offer to start an agent where none is named, or where the one named cannot be resumed: the new agent's popup, with that directory filled in
- [ ] 4.3 Resume an ended agent and deliver the instruction once it is ready; report one that cannot be resumed. Prove it per harness in the Lab
- [ ] 4.4 Deliver one entry by its project's settings, and show a failure on that entry alone. The clone offers none

## 5. Proof, docs and records

- [ ] 5.1 Journey: open a shared solution with one project unreachable, retry it, start an agent in each of two projects, change a file in one clone by hand, and find the three in the list by repository, the last with no agent
- [ ] 5.2 Docs: the pages on spaces and solutions, with what the list does not show, and the glossary
- [ ] 5.3 Redraw `workspace-components.mmd` and `agent-lifecycle.mmd`. Run `make artifacts` and `cargo test -p uze-extensions`

## 6. Remove what this leaves unused

- [ ] 6.1 One route for an instruction to an agent. Once 4.1 sends it to the agent of a checkout, the path that sent it to the agent in front goes, with the tests that prove that choice
- [ ] 6.2 One measurement of a checkout's changes. Where 3.1 answers what the Worktrees section, the sidebar or a drawer read computed on its own, that read goes
- [ ] 6.3 The launch-hook experiments, made to measure an observer that is not built: `conformance/experiments/{antigravity,claude,codex,opencode}/launch-hook.py`. The comments that cite one say what their own experiment shows instead: `agent-context.py` of `antigravity`, `codex` and `opencode`, and `codex/user-invocation.py`. Nothing under `crates/` or `src/` is there for the observer: the trust hash in `codex/trust.rs` serves the shipped hooks and launch context, and stays
- [ ] 6.4 Nothing here is for an earlier release beyond the rung of 2.1
- [ ] 6.5 `git grep -nE 'launch-hook|LAUNCH_HOOK|UZE_AGENT_TRAIL' -- ':!CHANGELOG.md' ':!docs/adr' ':!openspec'` finds nothing
- [ ] 6.6 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [ ] 6.7 `cargo deny check`, goldens and `make attributions` regenerated, `openspec validate --all --strict`, `make check` and the journeys touched
