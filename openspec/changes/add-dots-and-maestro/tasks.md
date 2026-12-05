## 1. The manifest

- [ ] 1.1 Register `repos:` as a root section of `agents.yaml` in `uze-core`, carried unread, and add its owner's type: entry with `git`, `ref`, `path`, the policy keys and `roles`, refusing unknown keys with the entry and key named
- [ ] 1.2 Read `agents.local.yaml` with the same shape and merge it over `agents.yaml`; test the precedence chain (local, repository's own, entry, common, default)
- [ ] 1.3 Make an entry's policy override the common policy key by key, as one parser over the existing policy type

## 2. The dots

- [ ] 2.1 Add the dots service to `uze-application`: init, add, pull, push, clone-missing, check
- [ ] 2.2 Keep `.git/info/exclude` in step with `repos:`; report a hand-edited exclude and a tracked `agents.local.yaml` in `check`
- [ ] 2.3 Clone missing repositories one at a time through the sanctioned Git path, report each failure alone, and move an existing clone only by fast-forward on an explicit action
- [ ] 2.4 Gate a dots' commands behind the existing approval, asking again when a pull changes one
- [ ] 2.5 Add `uze dots init|add|pull|push|check` in `src/cli`, classify each in `command_performance.rs`, and make `uze install` clone missing repositories

## 3. Roles and the maestro

- [ ] 3.1 Read `.agents/roles/*.md`: prose plus frontmatter (`harness`, `access`, `context`), refusing unknown keys
- [ ] 3.2 Place an agent by access: `write` checkout and branch with delivery, `review` checkout at a ref with no branch, `read` in the clone
- [ ] 3.3 Refuse a spawned `write` agent that cannot be isolated, with the reason, leaving hand-started agents on their existing choice
- [ ] 3.4 Scope context by role (`project` default, `workspace` adds the repository map) and limit roles by a repository entry's `roles`
- [ ] 3.5 Compose the maestro's context section from the dots' `AGENTS.md`, the repositories and the roles, through the existing channel, writing nothing into a checkout
- [ ] 3.6 Add `uze agent spawn` (repository, role, task) under the agent audience, with the first-spawn grant and the cap on live spawned agents

## 4. The client

- [ ] 4.1 Add the "load a dots" choice to creating a space: the dots the machine knows and a URL field
- [ ] 4.2 Draw the loading steps from a read model, run the work on a thread through a channel, and make a failed step retryable alone
- [ ] 4.3 Show the commands to approve as a step, readable before approval
- [ ] 4.4 Record the dots a space was loaded from, and no directory, in the persisted workspace, with its shape on the persistence ladder

## 5. Proof and records

- [ ] 5.1 Update `containers.mmd`, `core-components.mmd`, `workspace-components.mmd` and `agent-lifecycle.mmd`; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 5.2 Add the architecture tests: the client reaches the dots only through `uze-application`; the root manifest rejects an unknown key in a repository entry
- [ ] 5.3 Add a journey: create a space from a dots, one clone fails and is retried, the setup is approved
- [ ] 5.4 Run `openspec validate --all --strict`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `uze agent rules check`
