## 1. Order

- [x] 1.1 Archive `vendor-stores-and-uninstall`, `keep-agents-md-the-operators`, `plugin-freshness-and-linked-marketplaces`, `plugin-rules`, `project-agent-environment` and `declare-built-in-marketplace-plugins` as the Order table of design.md says, none of them waiting for its open tasks: move each open task where the second table there says, and strike out the void ones with the reason. Add the `MODIFIED` and `REMOVED` deltas for the lock text they put in main

## 2. Converging without a lock

- [x] 2.1 `Project::install`: declared and absent from the Store is installed from the declared `ref:`, present is left. Remove reproduction and `rise_to_lock`. Test: an older installed revision stays, a missing plugin arrives, a second run changes nothing
- [x] 2.2 `Project::update` moves the machine's copy to the declared `ref:` and writes no project file but rule copies. Test with a branch, a tag and a commit
- [x] 2.3 Built-in plugins follow the running binary on install and on update, with no version stamp kept in the project
- [x] 2.4 Report a marketplace installed from another source or `ref:` than declared, naming both, without the network
- [x] 2.5 `plan`, `status`, `doctor` and the overview read `agents.yaml` and the Store. Remove the locked state from their read models
- [x] 2.6 Rule copies: compare with the installed package, report one that differs and one that cannot be verified, overwrite neither

## 3. Taking the file out

- [x] 3.1 `project/earlier.rs`: the leftover lock as an `Earlier` entry (`Lasts::Unbounded`), named by `install` and `status` in the main working tree. Tests: the file keeps its bytes, a file of that name UZE did not generate is not named, a slot says nothing
- [x] 3.2 Delete `project_lock.rs`, its errors and its fixtures. No production code outside 3.1 and 3.3 names `agents.lock`
- [x] 3.3 `checkout/git_facts.rs`: an uncommitted change to the leftover lock is derived, and nothing reads its entries

## 4. What a person reads

- [x] 4.1 The reports of `install`, `update`, `add`, `remove` and `status`, per the `design-system` skill
- [x] 4.2 Docs: `project-files.mdx`, `marketplaces.mdx`, `delivery.mdx`, `installation.mdx`, the glossary and the roadmap. Say how to pin with `ref:`
- [x] 4.3 `.agents/rules/delivery-model.md`, `docs/architecture/invariants.md`, the `uze:author` Skill, and ADR-016's status line naming ADR-063
- [x] 4.4 Redraw `system-context.mmd`, `containers.mmd` and `install-sequence.mmd`. Run `make artifacts` and `cargo test -p uze-extensions`

## 5. Proof

- [x] 5.1 Journeys in `02-packages` and `04-workspace` read the Store and the harness where they read the lock. One in `07-upgrade` takes a project with a lock from the previous release, and finds the file named, unchanged and unread
- [x] 5.2 `make check`, and `openspec validate --all --strict`

## 6. Remove what this leaves unused

Inventoried on 2027-01-01 and grepped again when this is done. Line numbers move, so
symbols are named. `lib.rs` re-exports go with what they export.

- [x] 6.1 `uze-core`: `project/project_lock.rs` whole (`ProjectLock`, `LockedMarketplace`, `LockedPlugin`, `StaleEntry`, its read, write and compare functions, `LOCK_FILE_NAME`), `UzeError::{UnsupportedLockVersion, MalformedLock, IntegrityMismatch}`, `ResolvedSource::lock_revision`, and `acquisition/mirror.rs` `Lineage` and `lineage`, whose only caller raises a machine to a lock
- [x] 6.2 `uze-application`, `project_environment.rs`: `reproduce_locked_plugin`, `reproduce_locked`, `locked_request`, `lineage_against_lock`, `rise_to_lock`, `verify_integrity_of`, `record_in_lock`, `differs_from_lock`, `lock_status`, `locked_plugins_missing`, `built_ins_behind`, `stamp_uze_version`, `SettledBuiltIn::integrity`, and the lock argument of `declared_marketplace_for`. In `plugin_rules.rs`, reading a locked revision to judge a copy
- [x] 6.3 Read models: `ProjectLockStatus`, `ProjectPluginHealth::differs_from_lock`, the surplus and unresolved halves of `ProjectEnvironmentPlan` and `EnvironmentDrift`, `SpacePlugins::lock_problem`, and the lock in `doctor.rs`, `overview.rs`, `DECLARING_FILES` and the accounting of `checkout/git_facts.rs` (`lock_moves_no_pin`)
- [x] 6.4 `src/`: `render_project_lock_status` and `locked_plugin_count` in `cli/status.rs`, the pins paragraph of `cli/report.rs`, the `lock` step of `progress.rs`, the lock lines of the space overview and of `ui/model.rs`, and the words in `cli/grammar.rs`, `cli/market.rs` and `main.rs`. In `uze-extensions`, `agents.lock` in `shared/highlight.rs`
- [x] 6.5 Tests deleted with the behaviour they prove: reproducing a commit on a fresh machine, refusing bytes other than the pinned ones, raising a machine to a lock, a lock that is malformed or of an unknown version, surplus entries, and stamping the uze version (`tests/project/consumer.rs`, `tests/lifecycle/manifest_and_lock.rs`, `project_environment/tests.rs`, `mirror.rs`). The fixture `tests/_fixtures/scenarios/malformed-lock/` and its lines in both READMEs. Every other test that reads a lock to learn what was installed is rewritten to read the Store
- [x] 6.6 `uze-testkit/src/scenario.rs` stops writing a lock. Journeys `01-first-run/01`, `02-packages/{03,06,07,08,09,11}` and `04-workspace/10`, `.demo/{packages,space,_shared}` and the recorded casts in `web/public/casts` that show it
- [x] 6.7 Docs, rules and comments that name the lock and are not in 4.2 to 4.4: `versioning.md`, the pages under `concepts/`, `plugins/` and `reference/`, the `uze:rules` Skill, the `cli-commands` and `dependencies` rules, and the doc comments of `trust.rs`, `state.rs`, `acquisition/`, `marketplace.rs` and `uze-core/Cargo.toml`
- [x] 6.8 For an earlier release, and so not deleted: the leftover file, known to the one `Earlier` entry of 3.1 and to nobody else. It names the file by a literal, since `LOCK_FILE_NAME` goes
- [x] 6.9 Kept, with the caller that keeps it: a linked marketplace's pins (`PinRestoration`, `restore_pinned`, `marketplace_forget_pin`, `UzeError::PinNeedsNetwork`) are the machine registry's and serve `market link` and `unlink`; `UzeStore::digest` and `sha2` serve consent, freshness and repair; `MarketplaceSourceConflict` went, since `MarketplaceConflict` says the same of the registry. `state/projects/*/agents.lock` guards the record of agents and is another file
- [x] 6.10 Left for `retire-agents-yaml`: `agents.yaml`, its reader, and every caller that stays because projects still declare

Proof:

- [x] 6.11 `git grep -nE 'agents\.lock|project_lock|ProjectLock|LockedMarketplace|LockedPlugin|UnsupportedLockVersion|MalformedLock|IntegrityMismatch|lock_revision|rise_to_lock|lineage_against_lock|differs_from_lock|lock_problem|malformed-lock' -- ':!CHANGELOG.md' ':!docs/adr' ':!openspec'` finds only `project/earlier.rs` and its tests, the lock of the agents' record (`machine/home.rs`, `journeys/suites/07-upgrade/03`) and the upgrade journey of 5.1
- [x] 6.12 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added: compare `git grep -cE 'allow\((dead_code|unused)'` with the base. Clippy says nothing of an unused `pub` item across crates, so grep each `pub` item of the modules touched for a caller outside its own file and its tests
- [x] 6.13 `cargo deny check`, and each dependency of a touched `Cargo.toml` still named in that crate's sources (`cargo machete`, run once and not added, or by hand). Goldens and `make attributions` regenerated, with the difference read
- [x] 6.14 `openspec validate --all --strict`, `make check` and the journeys touched
