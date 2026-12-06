## 1. The manifest

- [ ] 1.1 Register `projects:` as a root section of `agents.yaml` in `uze-core`, carried unread by the package manager, with a core reader for the source half only (`git`, `ref`, `path`)
- [ ] 1.2 In `uze-workspace`, read the policy half of an entry, refusing unknown keys with the entry and key named, and make an entry override the common policy key by key as one parser over the existing policy type
- [ ] 1.3 Validate `path` (relative, inside the dots, outside `.git` and `.agents`, no overlap) with the entry and rule named
- [ ] 1.4 Add `max_spawned` to the policy, and read `agents.local.yaml` limited to `max_spawned` (lower only) and `harness`, outside the lock and every approval

## 2. Project root and membership

- [ ] 2.1 Make the project-root resolver cross one `.git` into a parent manifest that lists the directory in `projects:`, and update the test that pins "a repository never inherits a manifest from above it" to the new rule
- [ ] 2.2 Make the terminal anchor agree with the resolver inside a member clone and inside a checkout of it
- [ ] 2.3 Route policy edits for a member to the dots' entry and prove no manifest is created in the clone, including for `uze add` run inside it
- [ ] 2.4 Let a tracked `agents.yaml` in a clone win inside that clone

## 3. The dots service and verbs

- [ ] 3.1 Add the dots service to `uze-application`: init, add, pull, push, clone-missing, check, behind one lock on the dots
- [ ] 3.2 Keep marked lines in `.git/info/exclude` in step with `projects:`: add, remove a dropped entry's, report a hand-edited line
- [ ] 3.3 Clone missing repositories one at a time through the sanctioned Git path chosen for team-declared URLs, report each failure alone, exit non-zero when any failed, and move an existing clone only by fast-forward on an explicit action
- [ ] 3.4 Key the approval of an entry's commands on the dots' root over the merged commands, never the overlay, and ask again when a pull changes one
- [ ] 3.5 Keep a machine record of the dots this machine knows, named in `UzeHome`, in the tier its deletion costs
- [ ] 3.6 Add `uze dots init|add|pull|push|check` in `src/cli`, classify each in `command_performance.rs`, and have `uze install` call the dots service when `projects:` is declared; `init` writes no `AGENTS.md`

## 4. Maestro and the agent grammar

- [ ] 4.1 Start a maestro in the preset's root with no checkout, branch or delivery, and compose its context section from the repository map with the cut rule, without repeating `AGENTS.md`
- [ ] 4.2 Add `uze agent team add --task` with exactly one of `--project <name>` (`--from`, `--no-checkout`, `--harness`) or `--here`, refused outside a maestro, from an agent a maestro started, and for an agent with no checkout of its own
- [ ] 4.3 Place an agent added to a project in a checkout cut from the target or `--from`, refuse with the reason where it cannot isolate, and make `workspace.worktree` not govern it
- [ ] 4.4 Open an agent added to a project in its maestro's space as a sibling, not a child, and deliver its task with its launch, never typed into the pane
- [ ] 4.5 Enforce `max_spawned` over non-terminal records (waiting and children included) before a slot is asked for, and the first-addition grant asked in the client and kept per dots, refused with where to grant when no client runs
- [ ] 4.6 Add `uze agent work done` (bounded summary, replaced by a later call) and `uze agent team list|show|merge`, reading only agents the caller started and refusing `merge` for an independent agent
- [ ] 4.7 Prove `team add` against the real harnesses in the Lab, including an addition to a project other than the maestro's

## 4a. The worker's lifecycle and roles

- [ ] 4a.1 Keep an independent agent's record (state, started-by, harness, session, run, checkout) with a guarded transition table, under the dots' lock
- [ ] 4a.2 Run the worker as a headless turn per harness inside `IntegrationPort`, and record how it ended from the harness's own exit status
- [ ] 4a.3 Add `uze agent work waiting` and `uze agent team answer|wait`: an answer is one atomic resume of the session that re-applies the posture, and `wait` keeps a per-caller cursor
- [ ] 4a.4 Append state changes to the bounded launch-key journal and make the snapshot the truth; show a worker's summary as inert text
- [ ] 4a.5 Read a portable agent's `name`, `nickname` and `permissions` (refusing unknown fields and bad nicknames) and translate the policy per harness with a native or degraded report
- [ ] 4a.6 Route what the role did not foresee to `maestro` or `operator`, and refuse a maestro's answer to the operator's question
- [ ] 4a.7 Ask for approval again when a pull changes a role's permissions
- [ ] 4a.8 Read `label:` from `agents.yaml` and name a space from it
- [ ] 4a.10 Extend `portable-agents` with `nickname` and `permissions` (read, never projected) and add `--agent <name>` to `team add`
- [ ] 4a.11 Key a role's approval on a digest of its normalized permissions, list degraded rules for acceptance, and bar the maestro from writing `.agents/`
- [ ] 4a.12 Accept an operator's answer only through the client, and refuse it from any process UZE launched
- [ ] 4a.9 Prove the translation and the answer path against the real harnesses in the Lab, including Antigravity's write outside the checkout

## 4b. Moving the old verbs

- [ ] 4b.1 Move `work split|join|list` to `team add --here|merge|list` in the CLI, with the old spellings refused and the message naming the new one, and update `command_performance.rs`
- [ ] 4b.2 Update every surface that names them: the launch instructions in `uze-workspace`, the plugin's `worktree` Skill and `.agents/skills/security-audit`, `.agents/rules/cli-commands.md`, `web/content/docs/reference/agent-cli.mdx` and the glossary, the journey that checks the launch region, and the Lab's launch-instruction probe

## 5. The client

- [ ] 5.1 Add the preset choice to creating a space: the known dots, a URL, a project's root, and none, so a space with none still asks only its name
- [ ] 5.2 Make a preset space's new-agent step ask for the harness only, unavailable while loading
- [ ] 5.3 Draw the loading steps from a read model, run the work on a thread through a channel, and make a failed step retryable alone, with the commands to approve readable first
- [ ] 5.5 Draw a worker's read-only task view from the harness's own session store on a thread, draw only the latest events, and show the harness's command to reopen the session without answering its trust prompt
- [ ] 5.4 Record the preset's root on the space in the persisted workspace, with its shape on the persistence ladder

## 6. Proof and records

- [ ] 6.1 Update `containers.mmd`, `core-components.mmd`, `workspace-components.mmd`, `agent-lifecycle.mmd` and `subagent-checkouts.mmd`; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.2 Add the architecture tests: the client reaches the dots only through `uze-application`; an unknown key in a repository entry is refused by the workspace's reader and not by the package manager's
- [ ] 6.3 Add a journey: create a space from a dots, one clone fails and is retried, the setup is approved, the maestro spawns an agent in a checkout
- [ ] 6.4 Run `openspec validate --all --strict`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `uze agent rules check`
