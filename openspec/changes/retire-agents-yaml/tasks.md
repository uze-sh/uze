## 1. Order

- [ ] 1.1 `add-solution-rules` is in main. Add the `REMOVED` and `MODIFIED` deltas for what `project-agent-environment`, `plugin-rules` and `vendor-stores-and-uninstall` put in main about a project's file and its copies
- [ ] 1.2 R2 to R6 are confirmed or changed, and design.md updated

## 2. `dots.yaml` and `config.toml`

- [ ] 2.1 `workspace:` and the exceptions under a project in `dots.yaml`, carried unread by the package manager, with comments kept on a write. `worktree`, `slots` and `idle_days` are refused there, each with what to do instead (D5, D6)
- [ ] 2.2 `[workspace]` and the settings of `[projects."<root>"]` in `config.toml`, with the same vocabulary. An unknown key is reported and refuses nothing else in the file
- [ ] 2.3 One resolver for the precedence of R2, answering each value with its origin. `uze-workspace` takes the answer and reads no file. In a solution `worktree` is always on whatever `config.toml` says (D5), and `slots` and `idle_days` come from `config.toml` (D6), with a test for each
- [ ] 2.4 `uze dots init` in a project carries its configuration (R4): show it, ask, write it, remove the files as 2.6 does, say that its agents will start in a checkout of their own, carry no `worktree`, and offer `slots` and `idle_days` to `config.toml`
- [ ] 2.5 The names of an `agents.yaml`, its lock and the copied rules as `Earlier` entries in `project/earlier.rs` (`Lasts::Unbounded`), with the small reader, which asks and removes nothing. `status` names the files and `uze install`
- [ ] 2.6 The move (D4, R6), a service in `uze-application`'s `application/earlier/`: what it would write, remove and leave out, then the write of `config.toml`, then the removal. Tests: the table's own key wins; a failed write and a file that does not parse remove nothing; a file changed since the question is asked about again; a removal that fails can be run again; a copy that differs, or whose plugin is missing, stays; nothing staged; in a solution only `slots` and `idle_days` move and `dots.yaml` keeps its bytes
- [ ] 2.7 `uze install` asks in a terminal, in the main working tree. Without one, for an agent UZE launched and in a slot it names the file and changes nothing, with a test for each

## 3. The root verbs

- [ ] 3.1 `uze add` and `remove` edit `dots.yaml` in a solution, from its directory or a project, and declare nothing outside one. `install` and `status` likewise. The report names the scopes it touched
- [ ] 3.2 Project-root resolution without `agents.yaml`

## 4. Settings on screen

- [ ] 4.1 The Settings form edits one scope, handed to it: a project alone, the person's defaults, a solution's defaults or one of its projects (R3). Inherited values dim, `d` gives a key back, and the drawer says where it is saved, with the link. The policy popup writes the same way
- [ ] 4.2 The list at the left for a solution, with each project's count of exceptions, per the `design-system` skill
- [ ] 4.3 `Only on this machine`, over `config.toml` (D6)
- [ ] 4.4 An uncommitted `dots.yaml` said there, with its path (R3). Test that no change made there commits anything
- [ ] 4.5 Approval over a project's effective commands, asked again when a pull, an exception or a default changes them
- [ ] 4.6 The workspace's question on first opening a project with an `agents.yaml`, per the `design-system` skill, read and carried out off the drawing thread. Not now is kept with the project's records, as an additive field. Tests: asked once, not again after not now, never for a solution's own space
- [ ] 4.7 `uze agent artifacts check [dir…]`, and this repository's `make artifacts` and CI using it

## 5. Proof, docs and records

- [ ] 5.1 Journeys: turn one configured project into a solution, its settings carried; one repository alone with `config.toml`; in `07-upgrade`, a project configured by the previous release, whose files are unchanged on not now, and on move are in `config.toml` and deleted, not staged. The others end with `git status` clean in every project
- [ ] 5.2 `project-files.mdx`, `quickstart.mdx`, the CLI reference, the glossary and the pages that name `agents.yaml`
- [ ] 5.3 `uze:init`, `uze:rules`, `uze:author`, `uze:architect`, `uze:worktree` and `uze:try`; the `delivery-model`, `cli-commands` and `workspace-domain` rules; `AGENTS.md`; the status lines of ADR-016 and ADR-054; `docs/architecture/invariants.md` (what UZE writes into a project) with the test behind it
- [ ] 5.4 Redraw the diagrams design.md names. Run `make artifacts` and `cargo test -p uze-extensions`

## 6. Remove what this leaves unused

The largest of the ten: 158 files outside history named `agents.yaml` on 2027-01-01.
Grepped again when this is done.

- [ ] 6.1 `uze-core/src/project/manifest.rs`: `ProjectManifest`, `Section`, `SCAFFOLD`, `ensure_exists`, `open_or_scaffold`, `load`, `parse`, `manifest_path_for`, `declare_plugin`, `undeclare_plugin` and `MANIFEST_FILE_NAME`. What is not about a project moves first, by its use: `DeclaredMarketplace` and the editor `manifest/edit.rs` to `uze-dots`, which also takes `noyalib::cst`; `BUILT_IN_MARKETPLACE` and `BUNDLED_PLUGINS` to `package/`, beside the built-in marketplace
- [ ] 6.2 `UzeError::{MalformedManifest, NoProjectEnvironment, PluginNotUsedByProject, ForeignDeclaredPath}`, replaced by the solution's where one is needed. `NoProject` stays: memory and authoring raise it
- [ ] 6.3 `project_environment.rs`, the project half of `add`, `remove`, `update`, `install` and `plan`, with `declared_marketplace_for`, `declared_path`, `stays_inside_the_project` and `unreproducible_marketplaces`, which a marketplace declared only by URL leaves with nothing to say. What converges a declaration with the Store moves to the dots service instead of being written twice
- [ ] 6.4 `anchor.rs`: `AnchorKind::{Consumer, Hybrid}` and the manifest marker in `project_root.rs`. `Marketplace` and `NoWorkspace` stay, for a marketplace's root
- [ ] 6.5 `uze-workspace/src/declaration.rs`: every function that reads or writes a checkout (`declared`, `policy`, `for_instructions`, `actions`, `instructions`, `artifacts`, `set_completion`) and `candidate.rs` over the manifest's editor. The validation stays, over settings it is handed. In `uze-application`: `checkout_of`, `authored` and the variant of `DeclarationApplied` that starts an `agents.yaml`
- [ ] 6.6 Unused already, and found here: `Workspace::set_completion`, `completion_change_consequence` and `PolicyWriteConsequence`, which only tests call. They go with those tests (`services/tasks/tests.rs`, `tests/lifecycle/manifest_and_lock.rs`, `tests/acceptance/package_and_workspace.rs`), which set the completion through the settings resolver instead
- [ ] 6.7 Copying rules, whose last caller was a project that declares: `project_environment/plugin_rules.rs` whole, `converge_copies`, `inspect_copies`, `Namespace` and `namespaces_present` in `uze-core/src/project/rules/plugin.rs`, registering and unregistering a plugin in `project/rules/manifest.rs`, and the drift of a copy in `status`. Reading a registered folder of `.agents/rules.json` stays: committed copies are served through it
- [ ] 6.8 Words that send a person to `agents.yaml`: `cli/grammar.rs`, `cli/status.rs`, the space overview, `uze-keys/src/action.rs`, `uze-extensions` (`architect.rs`, `spec.rs`), `approval.rs`, `landing/deliver.rs` and `services/tasks/delivery.rs`, and the doc comments beside them
- [ ] 6.9 Tests deleted with the behaviour they prove: scaffolding the file, `add` in a project declaring there, an unauthored project left untouched by `install`, a project root found by its manifest, and writing, comparing and removing copies (`tests/project/plugin_rules.rs`). What `tests/lifecycle/manifest_and_lock.rs`, `tests/project/consumer.rs` and `tests/cli/` prove about editing, comments and precedence is rewritten over `dots.yaml`, and the first file is renamed. `uze-testkit` (`project.rs`, `scenario.rs`) makes a solution
- [ ] 6.10 The Lab's `contract/{context,isolation}.py`; the `manifest:` key of `journeys/journey.py`, its README and the suites that use it; `.demo/`; the site's pages and casts; the `dependencies` rule, whose exception for `noyalib` names the new file and only `dots.yaml`; and the `security-audit` Skill's references
- [ ] 6.11 For an earlier release, and so not deleted: an `agents.yaml`, and rule copies with their entries, that a project still has. The entries of 2.5 hold the small reader `init` and the move use, apart from the parser of 6.1

Proof:

- [ ] 6.12 `git grep -nE 'agents\.yaml|ProjectManifest|MANIFEST_FILE_NAME|MalformedManifest|NoProjectEnvironment|PluginNotUsedByProject|ForeignDeclaredPath|AnchorKind::(Consumer|Hybrid)|unreproducible_marketplaces|completion_change_consequence|converge_copies|inspect_copies' -- ':!CHANGELOG.md' ':!docs/adr' ':!openspec' ':!agents.yaml'` finds only `project/earlier.rs` and its tests, what moves or names the file (`uze dots init`, `application/earlier/`, the questions of 2.7 and 4.6, `status`), their journeys, and the page that says how to move
- [ ] 6.13 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added. Clippy says nothing of an unused `pub` item across crates, so grep each `pub` item of the modules touched for a caller outside its own file and its tests
- [ ] 6.14 `cargo deny check`, each dependency of a touched `Cargo.toml` still named in that crate's sources (`noyalib` stays in `uze-core` for agents, Skills and authoring), and the rules engine's goldens and `make attributions` regenerated
- [ ] 6.15 `openspec validate --all --strict`, `make check`, the journeys and the Lab's contract legs
