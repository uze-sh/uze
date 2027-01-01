## 1. Order

- [ ] 1.1 Archive the in-flight `extension-*` changes, `extension-platform` and `extension-anywhere` among them, with their open tasks going where the Order table of design.md says. Then add `MODIFIED` deltas here for what they put in main that still says `plugin@marketplace`, or that a declared plugin offers its extensions. Done for `extension-view-layout`, `extension-surface-regions` and `extension-view-keyboard`; the rest hold decisions a person has yet to accept

## 2. The catalogue

- [x] 2.1 `MarketplaceManifest` reads `extensions[]` beside an optional `plugins[]`, and a name in both is refused by `market add` and `market check`. A journey in `07-upgrade` runs the previous release over a manifest with both lists, and finds its plugins listed and installed
- [x] 2.2 `sources/extensions/<marketplace>/<id>/` in `UzeHome`, in the tier D5 says, and in the ownership map
- [x] 2.3 Discover extensions from the installed entries of `extensions[]`. Delete `PackageKind::of`'s guess, `reaches_a_harness` and the hold in `delivers_to`
- [x] 2.4 `uze-application/build.rs` embeds `extensions/` beside `plugins/` and reruns when it changes. `bootstrap.rs` materializes an entry of either list, and `has_update` answers for both. Test that every entry of this repository's `marketplace.json` has its bytes in the binary

## 3. The workspace installs

- [x] 3.1 `Extensions` gains install, update and remove in `uze-application`, over the shared acquisition and freshness, writing no receipt and touching no harness. They run on a thread and answer by channel
- [x] 3.2 Installing leaves an extension off. Test that no script or program of it ran, and no consent was recorded
- [x] 3.3 Read `workspace.recommends`, refuse a name whose marketplace the file neither declares nor is built in, and offer what is missing in the dialog that offers enabling. Remember what was put away, by project, in the record tier

## 4. Identity

- [x] 4.1 `Identity` becomes `<id>@<marketplace>` in consent, secrets, preferences, key bindings and attribution. An entry and a manifest that disagree are refused
- [x] 4.2 The rung that drops records of the old identity, and the step that moves earlier stores and secrets to the new identity, with tests from a real earlier record
- [x] 4.3 `needs`, a mandatory `plugin=` on `mcp`, and the gap shown in the drawer and answered by the grant call

## 5. The root verbs

- [x] 5.1 `uze add`, `remove` and `update` refuse a name their catalogue lists as an extension, saying what it is and where it is handled. Nothing is written
- [x] 5.2 `uze install` skips and names an entry under `plugins:` that is an extension, or a package that only carried them, and installs the rest
- [x] 5.3 `uze market remove` takes back both kinds before the registry entry

## 6. Screens

- [x] 6.1 The Marketplace screen of D9, from `view::catalog`, per the `design-system` skill, and the Extensions tab gone. `TestBackend` tests for the menu, the filter, an empty result and a narrow terminal
- [x] 6.2 The extension's drawer: install, allow, enable, disable, preferences, update and remove, each only where it applies
- [x] 6.3 Update the `design-system` skill where D9 replaces its rule

## 7. Authoring

- [x] 7.1 `uze agent extension create|check|lsp`, classified in `command_performance.rs`. `plugin create --extension` is refused, naming the new verb
- [x] 7.2 `plugin check` warns on `extensions/`, and `market check` covers both lists
- [x] 7.3 Move `plugins/workspace/extensions/*` and `plugins/showcase/extensions/*` to `extensions/` with `git mv`, their tests, fixtures, snapshots and demos with them, and give each its entry. The content of `plugins/workspace/README.md` goes to a README per extension or to the docs page that covers it, and nothing in it is dropped unread. `every_plugin_of_the_repositorys_marketplace_checks_clean` covers both lists
- [x] 7.4 The canonical fixtures that carry extensions inside a plugin (`tests/_fixtures/canonical/{bridge,ci,deck,gpu,gsd,media}`) take the new shape, with their README and what opens them: `uze-script/tests/{bridge,media}_fixtures.rs`, `tests/packages/authoring.rs`, `tests/lifecycle/declared_extension.rs`, `extensions/fetch.rs`, `uze-extensions/src/shared/highlight.rs` and the journeys `04-workspace/{18,23,29}`

## 8. Docs, Skills and proof

- [x] 8.1 `uze:author` and `uze:try` (which recommends the examples in the project it makes), `AGENTS.md`, the `extensions` rule, and the docs pages on extensions and marketplaces
- [x] 8.2 Diagrams named in design.md. Run `make artifacts` and `cargo test -p uze-extensions`
- [x] 8.3 Layering test: the package manager names no extension type
- [x] 8.4 Journeys: a recommended extension is offered, installed, allowed and enabled in the workspace, and no harness changed; `uze add` of one is refused; a machine that allowed the old identity is asked again
- [ ] 8.5 At archive, rewrite the Purpose of `openspec/specs/extension-views/spec.md`, which still says a plugin declares an extension
- [x] 8.6 `make check`, and `openspec validate --all --strict`

## 9. Remove what this leaves unused

Inventoried on 2027-01-01 and grepped again when this is done. 2.3 already deletes the
guess of what a package is for.

- [x] 9.1 `uze-application`: `PackageKind` with `of` and every field that carries it (`read_models.rs`, `application.rs`, `lifecycle/remove.rs`), `reaches_a_harness`, the collection of a removed plugin's extensions in `lifecycle/remove.rs`, and `extensions().offers` reading the project's manifest. In `src/`, `kind_noun` in `cli/report.rs`
- [x] 9.2 Discovery by plugin in `extensions/installed.rs` (`declared_by`, `carried_by`) and the `plugin` half of `Identity`, with every path keyed by it: `uze-workspace/src/extensions/{secrets,store}.rs`, `extensions/{consent,report,summary,warrant,fetch,compiled,checked}.rs` and the ownership table in `application/catalogue.rs`
- [x] 9.3 Authoring: the `extension` option of `agent plugin create` (`cli/grammar.rs`, `package/authoring.rs`). Its template `authoring/extension.kdl.template` stays, for `uze agent extension create`
- [x] 9.4 `src/ui`: `Route::Extensions` and what only it reaches in `management.rs` and `model.rs`, and the action that jumps from a plugin to its extension (`uze-keys`). `Scope::Extensions` goes too unless the drawer of D9 binds keys in it. A person's `config.toml` naming a scope or action that went says so and never refuses the whole keymap
- [x] 9.5 Tests deleted with the behaviour they prove, that a package of extensions alone is stored and held back from harnesses: `tests/lifecycle/extension_only.rs`, `a_package_of_extensions_alone_reaches_no_harness` in `attach/tests.rs`, and its assertions in `src/ui/tests/plugins.rs`. Two cases of `extension_only.rs` outlive it and move to the suite of `delivers_to`: a plugin with an envelope of its own is delivered, and so is one with skills that still carries `extensions/`
- [x] 9.6 What is left of `plugins/workspace` and `plugins/showcase` once 7.3 moved what they hold: a `plugin.json` each and an empty tree. And the paths that name them: `marketplace.json`, `tests/architecture/component_catalog.rs`, `uze-extensions/tests/budget.rs`, `uze-script/tests/contributions.rs`, `.demo/components` and `.demo/examples`, `docs/extensions/components` and the web pages
- [x] 9.7 For an earlier release, and so through the `earlier-releases` rule: the consent and store records keyed by plugin are rungs (4.2); `UzeHome::extension_plugin_stores_dir`, `extension_plugin_secrets_dir` and the paths under them become `retired(..)` in `owned_paths()`; and what an earlier build delivered into a harness for a package of extensions is taken back by its receipt on update and removal, which the two cases of `extension_only.rs` about it go on proving from there
- [x] 9.8 Kept, with the caller that keeps it: `delivers_to`, which also keeps a package that brings a harness's own envelope out of the others; `capability::extension::discover`, which reads an installed extension
- [x] 9.9 Left for `retire-agents-yaml`: `workspace.recommends` read from `agents.yaml`

Proof:

- [x] 9.10 `git grep -nE 'PackageKind|reaches_a_harness|kind_noun|Route::Extensions|plugins/(workspace|showcase)|plugin create .*--extension' -- ':!CHANGELOG.md' ':!docs/adr' ':!openspec'` finds only the refusal of 7.1 and its test
- [x] 9.11 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added. Clippy says nothing of an unused `pub` item across crates, so grep each `pub` item of the modules touched for a caller outside its own file and its tests
- [x] 9.12 `cargo deny check`, each dependency of a touched `Cargo.toml` still named in that crate's sources, and snapshots, goldens, `make extension-docs` and `make attributions` regenerated
- [x] 9.13 `openspec validate --all --strict`, `make check` and the journeys touched
