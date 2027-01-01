> **Superseded in part.** What shipped from this change stays true in the code
> until the changes below land; each replaces only what is named here.
>
> **By `remove-agents-lock`:**
> - the whole `agents-lock` capability, which is dropped from this change when it
>   is archived;
> - in `project-agent-environment`, "Lock persistence ordering", and the lock's
>   part in every other requirement: what is installed is compared with the
>   declaration, and nothing is recorded in the project;
> - tasks 6.7, 6.11, 6.12, 7.4, 9.17 and 9b.11, which test or shape the lock.
>   Task 9b.10 was already taken by `plugin-freshness-and-linked-marketplaces`.
>
> **By `retire-agents-yaml`:**
> - the `agents-manifest` capability: the declaration moves to the solution's
>   `dots.yaml`, and a lone project's settings to the operator's `config.toml`;
> - in `project-agent-environment`, "Project-scoped desired state", "Project root
>   resolution", "The plan is founded on the manifest", "Install converges what
>   the manifest no longer declares" and "Remove disambiguation", which become the
>   solution's;
> - tasks 11.2, 11.4, 11.5 and 11.6, the policy popup over `agents.yaml`.
>
> **Still this change's:** trust on install, the `@` in the shorthand, vendor
> neutrality, `uze install` as one act, drift reported and never applied, and
> tasks 9.6, 9.19, 9.21, 9.25 and 9c.3 to 9c.5.

## Why

UZE has global machine state (`~/.uze/store`, `marketplaces.json`, `attachments.json`) and project-scoped context (`AGENTS.md`, `.agents/`, harness bridges), but projects lack a reproducible declaration of which plugins compose their agent environment.

A contributor cloning a repo has no way to reconstruct the author's agent environment without manually running `uze marketplace add` and `uze plugin install` for every dependency. Global state is not versionable; project state must be.

The North Star experience:
```bash
# author
uze flow@ai
git add agents.lock
git commit

# contributor
git clone <repo>
cd <repo>
uze install
```

Result: **Same project. Same agent environment. Any supported harness.**

## What Changes

- **`agents.yaml`** — new project-scoped file where a person declares the desired agent environment (marketplaces, plugins, isolation policy), edited in place so comments survive
- **`agents.lock`** — generated from `agents.yaml`: resolved sources, pinned revisions, verified `integrity`, and the request each entry satisfies. Carries no intent, and is safe to delete
- **`uze <plugin>@<marketplace>`** — new project shorthand that writes `agents.lock` (requires `@`)
- **No new command** — `uze install` creates `agents.yaml` when a project has none, carrying every key the schema accepts with only the default policy live and the rest commented; opening the client never creates anything
- **Isolation policy in the workspace client** — the agent context popup names the completion behavior, target and gate in force and their provenance, and changes them on click
- **`uze install`** — new command that consumes `agents.lock` to reconstruct environment on fresh machine
- **`uze remove <plugin>`** — disambiguated: removes from project lock if present, else delegates to global `remove_plugin`
- **Project root resolution** — deterministic walk upward for `agents.yaml` > `AGENTS.md` > `.git`; `agents.yaml` replaces `agents.lock` as the consumer workspace anchor
- **Application API** — `project_environment()`, `plan_project_environment()`, `add_project_plugin()`, `remove_project_plugin()`, `install_project_environment()`
- **Error variants** — `UnsupportedLockVersion`, `MalformedLock`, `MarketplaceSourceConflict`, `MarketplaceMismatch`
- **Dependency** — `noyalib` (maintained YAML, replacing deprecated `serde_yaml`)
- **Drift over the whole chain** (added 2026-09-07) — declared
  (`agents.yaml`) → locked (`agents.lock`) → installed (Store) →
  delivered (projected region + bridges) is reported as a normal state.
  `plan` is re-founded on the manifest instead of the lock, and `status`
  says what it finds
- **`uze install` converges removals** — a plugin the manifest no longer
  declares is removed and detached, confirmed first and inspected before
  detaching, so the manifest is declarative in both directions
- **`uze install` reconciles the project context** when it finishes, and
  answers to `uze i` — declaring an environment and projecting it stop
  being two commands
- **The client reports drift and offers the action**, never applies it:
  opening the client still writes nothing into a repository somebody is
  only looking at

## Capabilities

### New Capabilities
- `project-agent-environment`: project-scoped desired state (`agents.lock`), global vs project separation, reproducible install
- `agents-lock`: YAML schema v1, deterministic serialization, reproducible source identity, verified integrity, offline staleness detection, trust boundary preservation
- `agents-manifest`: YAML schema for authored intent — marketplaces, plugin requests, isolation policy — and the guarantee that deleting the lock loses nothing

### Modified Capabilities
(none — existing `add/remove/update` global commands unchanged; new commands are additive)

## Impact

- **CLI** — new shorthand `uze <plugin>@<marketplace>`, `uze install`, `uze remove` disambiguation
- **Core** — `project_lock` splits into a manifest module (authored, comment-preserving) and a lock module (derived); `project_root` and `workspace` anchor on `agents.yaml`; error variants
- **Formats out of scope** — `plugin.json`, `marketplace.json`, `hooks.json` and `mcp.json` stay JSON (rationale in ADR-017 §10)
- **Application** — new `project_environment` use cases (plan/add/remove/install)
- **TUI** — future `Installed/Used` toggle reads `project_environment()` API (same use case as CLI)
- **Store/Engine/Integration** — unchanged (vendor neutrality preserved)
- **Dependencies** — `noyalib` (YAML serialization, replacing deprecated `serde_yaml`)
- **Docs** — ADR-016 (Project Agent Environment, including the `agents.lock` schema)
