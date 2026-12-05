## 1. The manifest

- [ ] 1.1 Register `repos:` as a root section of `agents.yaml` in `uze-core`, carried unread by the package manager, with a core reader for the source half only (`git`, `ref`, `path`)
- [ ] 1.2 In `uze-workspace`, read the policy half of an entry, refusing unknown keys with the entry and key named, and make an entry override the common policy key by key as one parser over the existing policy type
- [ ] 1.3 Validate `path` (relative, inside the dots, outside `.git` and `.agents`, no overlap) with the entry and rule named
- [ ] 1.4 Add `max_spawned` to the policy, and read `agents.local.yaml` limited to `max_spawned` (lower only) and `harness`, outside the lock and every approval

## 2. Project root and membership

- [ ] 2.1 Make the project-root resolver cross one `.git` into a parent manifest that lists the directory in `repos:`, and update the test that pins "a repository never inherits a manifest from above it" to the new rule
- [ ] 2.2 Make the terminal anchor agree with the resolver inside a member clone and inside a checkout of it
- [ ] 2.3 Route policy edits for a member to the dots' entry and prove no manifest is created in the clone, including for `uze add` run inside it
- [ ] 2.4 Let a tracked `agents.yaml` in a clone win inside that clone

## 3. The dots service and verbs

- [ ] 3.1 Add the dots service to `uze-application`: init, add, pull, push, clone-missing, check, behind one lock on the dots
- [ ] 3.2 Keep marked lines in `.git/info/exclude` in step with `repos:`: add, remove a dropped entry's, report a hand-edited line
- [ ] 3.3 Clone missing repositories one at a time through the sanctioned Git path chosen for team-declared URLs, report each failure alone, exit non-zero when any failed, and move an existing clone only by fast-forward on an explicit action
- [ ] 3.4 Key the approval of an entry's commands on the dots' root over the merged commands, never the overlay, and ask again when a pull changes one
- [ ] 3.5 Keep a machine record of the dots this machine knows, named in `UzeHome`, in the tier its deletion costs
- [ ] 3.6 Add `uze dots init|add|pull|push|check` in `src/cli`, classify each in `command_performance.rs`, and have `uze install` call the dots service when `repos:` is declared; `init` writes no `AGENTS.md`

## 4. Maestro and spawn

- [ ] 4.1 Start a maestro in the preset's root with no checkout, branch or delivery, and compose its context section from the repository map with the cut rule, without repeating `AGENTS.md`
- [ ] 4.2 Add `uze agent spawn --repo --task [--from] [--no-checkout] [--harness]` under the agent audience, refused outside a maestro and from a spawned agent
- [ ] 4.3 Place a spawned agent in a checkout cut from the target or `--from`, refuse with the reason where it cannot isolate, and make `workspace.worktree` not govern it
- [ ] 4.4 Open a spawned agent in its maestro's space as a sibling, not a child, and deliver its task with its launch, never typed into the pane
- [ ] 4.5 Enforce `max_spawned` over live panes before a slot is asked for, and the first-spawn grant asked in the client and kept per dots, refused with where to grant when no client runs
- [ ] 4.6 Prove spawn against the real harnesses in the Lab, including a spawn into a repository other than the maestro's

## 5. The client

- [ ] 5.1 Add the preset choice to creating a space: the known dots, a URL, a project's root, and none, so a space with none still asks only its name
- [ ] 5.2 Make a preset space's new-agent step ask for the harness only, unavailable while loading
- [ ] 5.3 Draw the loading steps from a read model, run the work on a thread through a channel, and make a failed step retryable alone, with the commands to approve readable first
- [ ] 5.4 Record the preset's root on the space in the persisted workspace, with its shape on the persistence ladder

## 6. Proof and records

- [ ] 6.1 Update `containers.mmd`, `core-components.mmd`, `workspace-components.mmd`, `agent-lifecycle.mmd` and `subagent-checkouts.mmd`; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.2 Add the architecture tests: the client reaches the dots only through `uze-application`; an unknown key in a repository entry is refused by the workspace's reader and not by the package manager's
- [ ] 6.3 Add a journey: create a space from a dots, one clone fails and is retried, the setup is approved, the maestro spawns an agent in a checkout
- [ ] 6.4 Run `openspec validate --all --strict`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `uze agent rules check`
