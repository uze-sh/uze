## Why

A plugin is read by an agent and an extension is run by the workspace, yet
both ship as one package: `extensions/` inside a plugin (`extension-platform`
D11). The product already works against that shape. `PackageKind::of` guesses
that a package is an extension because it reaches no harness, `delivers_to`
holds such a package back, and `plugins/workspace` and `plugins/showcase` are
each a `plugin.json` no agent reads. `uze add` then installs, through a
pipeline made for harnesses, something only the workspace can show, allow and
run. UZE is in beta, so moving the identity costs little now and much more
later.

## What Changes

**No extension goes away.** `gsd`, `focus`, `contributions`, `showcase` and
`surfaces` are moved from inside a plugin to packages of their own, with their
files, tests, snapshots, demos and documentation. What is removed is the plugin
around them, which no agent reads.

- `marketplace.json` lists each kind on its own: `plugins[]` beside
  `extensions[]`, either optional.
- **BREAKING** Extensions leave `uze add`. They are installed, updated and
  removed in the workspace only. `uze add <extension>@<marketplace>` says it is
  an extension and where to install it. The root verbs know plugins alone.
- A project **recommends** extensions with `workspace.recommends`, as an
  editor's workspace does. The workspace offers what is recommended. Nothing is
  installed, allowed or enabled by recommending it, and no file pins it.
- **BREAKING** A plugin no longer carries extensions. A plugin's `extensions/`
  is not read, and its check says where the extension belongs.
- **BREAKING** An extension's identity becomes `<id>@<marketplace>`. Consent,
  secrets, preferences and key bindings recorded under the old identity are
  not carried: each extension is asked about again.
- **BREAKING** `workspace@uze` and `showcase@uze` leave the plugins list. Their
  extensions (`gsd`, `focus`, `contributions`, `showcase`, `surfaces`) become
  entries of `extensions[]`.
- An extension may name the plugins it needs. The reference is flat and
  one-way: no versions, nothing transitive, nothing installed for it, and a
  gap the operator can read. An MCP grant always names its plugin.
- The manage modal's Marketplace screen gets a menu of kinds and marketplaces
  over a grid of cards. The Extensions screen goes: allowing, enabling and
  preferences move to the extension's drawer, where it is installed.
- **BREAKING** Authoring gets its own noun: `uze agent extension
  create|check|lsp` replaces `uze agent plugin create --extension`, and the
  extension parts of `plugin check` and `plugin lsp`. The `uze:author` Skill
  stays the one guide across kinds.

`workspace.recommends` lives in `agents.yaml`'s `workspace:` section here, and
moves to the solution's `dots.yaml` with the rest of that section in
`retire-agents-yaml`.

The second of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

- `marketplace-surfaces`: what a marketplace offers by kind, where each kind is
  installed, what a project may recommend, and what an extension may say it
  needs.

### Modified Capabilities

- `marketplace`: the manifest a marketplace is validated against holds
  `extensions[]`, and `plugins[]` stops being mandatory.
- `extension-views`: an extension is no longer inside a plugin, its
  attribution names its new identity, and scaffolding moves to the new noun.
- `plugin-authoring`: a marketplace check covers `extensions[]` entries.

## Impact

- `uze-core`: the marketplace manifest, acquisition, and `UzeHome` (extension
  bytes under `sources/`). `agents.yaml` gains no root key.
- `uze-workspace`: `recommends` in the `workspace:` section, the record of an
  offer put away, and the re-keyed `state/extensions.json`.
- `uze-application`: `build.rs` and `bootstrap.rs`, which embed only `plugins/` today;
  `Extensions::installed` and its install, update and remove,
  the MCP lookup, `PackageKind`, `reaches_a_harness` and `delivers_to`.
- `src/cli/` (the refusals), the Plugins and Extensions screens, the
  `uze:author` and `uze:try` Skills, `web/` and its docs, `journeys/`, and the
  `plugins/workspace` and `plugins/showcase` trees.
- In-flight `extension-*` changes whose delta specs still say
  `plugin@marketplace`: see design.md, Order.
