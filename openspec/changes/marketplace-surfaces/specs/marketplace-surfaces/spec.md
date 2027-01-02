## Purpose

Lets one marketplace offer what different consumers read, each kind on its own
surface: plugins for agents and extensions for the workspace, sharing how
bytes are acquired but not where they are installed or how they reach their
consumer.

## ADDED Requirements

### Requirement: A marketplace offers each kind in its own list
A marketplace SHALL list extensions in `extensions[]` beside `plugins[]`, each entry holding `name`, `source` and an optional `category`. Either list MAY be absent. What a thing is SHALL be read from the list naming it, and never inferred from the files it contains.

#### Scenario: A marketplace of extensions alone
- **WHEN** `marketplace.json` carries `extensions[]` and no `plugins`
- **THEN** `uze market add` records it and the listing offers its extensions

#### Scenario: A package holding only an extension's files
- **WHEN** a `plugins[]` entry's directory holds only `extensions/board/extension.kdl`
- **THEN** it is listed as a plugin, and installing it reads nothing under `extensions/`

### Requirement: A name is unique within its marketplace
A marketplace SHALL NOT offer one name under two kinds. `uze market add` and `uze agent market check` SHALL refuse such a marketplace, naming the name and both lists, and record nothing.

#### Scenario: One name in two lists
- **WHEN** `marketplace.json` lists `board` in both `plugins[]` and `extensions[]`
- **THEN** `uze market add` fails naming `board` and both lists, and records nothing

### Requirement: The root verbs handle plugins alone
`uze add`, `uze <name>@<marketplace>`, `uze remove` and `uze update` SHALL act
on plugins only. A name its marketplace lists as an extension SHALL be refused,
saying it is an extension and that the workspace installs, updates and removes
it, and nothing SHALL be written.

#### Scenario: Adding an extension
- **WHEN** `uze add gsd@uze` runs and `gsd` is in that marketplace's `extensions[]`
- **THEN** it exits with a usage error saying `gsd` is an extension, to be installed from the workspace's Marketplace, and nothing is installed or declared

### Requirement: An extension is installed in the workspace and reaches no harness
An extension SHALL be installed, updated and removed from the workspace, on this
machine, by the operator's own act. Doing so SHALL write nothing a harness
reads, create no receipt, run no delivery and change no project file.

#### Scenario: Installing from the Marketplace
- **WHEN** the operator installs `gsd` from its drawer
- **THEN** its bytes are on this machine, and the project in front has no changed file

#### Scenario: A harness sees nothing
- **WHEN** an extension is installed on a machine with every harness attached
- **THEN** no harness's configuration, store or plugin list changes

#### Scenario: A marketplace read from a directory
- **WHEN** the operator updates an extension whose marketplace was added from a directory of this machine, and its author committed since
- **THEN** it is brought to the last commit, asked for from its drawer since nothing says it is behind

### Requirement: Installing an extension runs nothing
Neither installing an extension nor recommending it SHALL run its code or record
consent. It SHALL be listed in the Marketplace as off until the operator allows
what it may reach and enables it in a project.

#### Scenario: A fresh install is off
- **WHEN** installing `gsd` completes
- **THEN** the Marketplace lists `gsd` as off, and none of its surfaces is drawn

#### Scenario: Opening a project that recommends one
- **WHEN** a cloned project recommending `gsd` opens on a machine that never allowed it
- **THEN** the workspace offers it, and none of its code runs until the operator answers

### Requirement: An extension is identified by its id and marketplace
An extension's identity SHALL be `<id>@<marketplace>`, where `<id>` is its catalogue name and equals its manifest's `id`. Consent, secrets, preferences and key bindings SHALL be keyed by it. A mismatch between entry and manifest SHALL be refused.

#### Scenario: Entry and manifest disagree
- **WHEN** the entry says `board` and its `extension.kdl` says `id "panel"`
- **THEN** `uze agent market check` and the install refuse it, naming both

### Requirement: Consent from an earlier identity is not carried
Records keyed by an extension's earlier `plugin@marketplace/id` identity SHALL NOT authorize anything under the new identity. The operator SHALL be asked again.

#### Scenario: Upgrading a machine that allowed an extension
- **WHEN** the operator installs `gsd@uze` on a machine that allowed it as `workspace@uze/gsd`
- **THEN** `gsd` is listed as off, and nothing it asked for counts as granted

### Requirement: What an extension kept follows it to its new identity
Stores and secrets kept under `plugin@marketplace/id` SHALL move once to `<id>@<marketplace>`, and SHALL NOT replace anything kept there. What cannot move SHALL be left on the machine and named to the operator once.

#### Scenario: An upgraded machine
- **WHEN** the operator allows `gsd@uze` again on a machine where `workspace@uze/gsd` had kept a store
- **THEN** it reads what it had kept

#### Scenario: Something is kept there already
- **WHEN** two plugins of one marketplace each kept a store for an extension `board`
- **THEN** one moves, and the other is set aside and named

### Requirement: What was allowed belongs to one repository
Consent, stores and secrets of an extension SHALL count only for the repository its marketplace named when they were given. Where the name means another repository, or nothing says which, they SHALL be forgotten before its files are installed. Removing a marketplace SHALL forget all of it, installed or not.

#### Scenario: A marketplace name that now means another repository
- **WHEN** an extension allowed from one repository is installed or updated from another one under the same marketplace name
- **THEN** it is listed as off and has kept nothing

### Requirement: A plugin no longer listed does not stop the others
`uze install` and `uze update` SHALL name a declared plugin its marketplace does not list, go on with the rest, leave what is installed, and exit non-zero.

#### Scenario: One plugin left its marketplace
- **WHEN** a project declares `kit` and `tool`, and the marketplace lists only `tool`
- **THEN** `tool` is installed or updated, `kit` is named, and the command fails

### Requirement: A plugin carries no extensions
A plugin's `extensions/` directory SHALL NOT be read as extensions. `uze agent plugin check` SHALL warn on one, naming where it belongs.

#### Scenario: A plugin still holding one
- **WHEN** `uze agent plugin check` runs on a plugin holding `extensions/board/extension.kdl`
- **THEN** it warns, naming `board` and the marketplace's `extensions[]` as where it goes

### Requirement: A project recommends extensions
`workspace.recommends` MAY list extensions as `<id>@<marketplace>`. The
workspace SHALL offer the operator those this machine lacks or has not enabled
there, and SHALL install none on its own. A name that is no extension, or whose
marketplace the same file neither declares nor is built in, SHALL be reported
and left out.

#### Scenario: A recommended extension is offered
- **WHEN** a project recommending `board@acme` opens on a machine without it
- **THEN** the workspace offers it, and nothing is installed until the operator chooses it

#### Scenario: Put away
- **WHEN** the operator answers the offer leaving it off and opens the project again
- **THEN** it is not offered again, and the Marketplace still marks it as recommended

#### Scenario: A recommendation with no source
- **WHEN** `recommends` names `board@other` and no marketplace `other` is declared
- **THEN** the workspace reports it, and offers the others

### Requirement: An extension declared as a plugin is skipped and named
`uze install` SHALL install no extension. An entry under `plugins:` that its
marketplace lists as an extension SHALL be skipped, naming it and
`workspace.recommends`, and the other plugins SHALL be installed.

#### Scenario: Declared under the wrong key
- **WHEN** `plugins: [git, gsd]` is declared and `gsd` is in `extensions[]`
- **THEN** `uze install` installs `git` and says `gsd` is an extension to recommend instead

### Requirement: An extension may name the plugins it needs
An extension's manifest MAY name plugins it needs as `<plugin>@<marketplace>`. An MCP grant SHALL name its plugin, which counts as needing it. A reference SHALL hold no version and SHALL NOT be followed transitively. A plugin SHALL have no way to name an extension.

#### Scenario: An MCP declaration with no plugin
- **WHEN** a manifest declares `mcp "rtc"` with no `plugin`
- **THEN** the check refuses it, saying to name the plugin

### Requirement: An unmet need is shown and never installed
An extension whose named plugin is missing SHALL still install. Its drawer SHALL
show the gap with the command that closes it, and UZE SHALL NOT install the
plugin. A call relying on it SHALL fail with that gap, never silently.

#### Scenario: The plugin is not installed
- **WHEN** the operator installs `board@ai`, which needs `std@cardinal`, and `std@cardinal` is not installed
- **THEN** `board` installs, its drawer names the gap with `uze add std@cardinal`, and `std@cardinal` stays uninstalled

#### Scenario: Removing the plugin later
- **WHEN** `std@cardinal` is removed while `board` is installed
- **THEN** `board` stays installed, and its drawer shows the gap

### Requirement: Taking back a marketplace takes every kind
`uze market remove` SHALL remove everything installed from that marketplace, of every kind, before removing the registry entry.

#### Scenario: A marketplace with both kinds installed
- **WHEN** `uze market remove ai` runs with a plugin and an extension installed from it
- **THEN** both are gone, the plugin through its receipts, and then the registry entry

### Requirement: The Marketplace screen is a menu of kinds and marketplaces
The manage modal's Marketplace screen SHALL list each kind and, when there are several, each marketplace in a menu, and show the chosen kind's entries as cards. Nothing on it SHALL fold. With no marketplace chosen, each marketplace SHALL head its own section; choosing one SHALL narrow the cards to it and show its source and actions. A filter SHALL narrow them to what is installed or has an update. What ships in the build SHALL be marked Bundled.

#### Scenario: Bundled and optional stand together
- **WHEN** the operator opens extensions with `all` chosen
- **THEN** the built-in extensions stand under the `uze` heading marked Bundled, beside what that marketplace offers

#### Scenario: Reading a marketplace
- **WHEN** the operator chooses `ai` in the menu
- **THEN** only its entries are listed, and the drawer offers fetching and removing it

#### Scenario: Asking what has an update
- **WHEN** the operator chooses `updates` and nothing has one
- **THEN** no card is listed, and the screen says everything is up to date

### Requirement: A card says what its kind is
A plugin's card SHALL count what it brings, and an extension's SHALL name where
it stands in the workspace and whether the project in front recommends it,
whether or not it is installed.

#### Scenario: An extension seen before installing
- **WHEN** an extension the machine does not have is listed
- **THEN** its card names the places its surfaces take, read from the catalogue's revision

### Requirement: An extension is managed where it is installed
There SHALL be no Extensions screen. An extension's drawer in the Marketplace SHALL offer installing, allowing, enabling, disabling, its preferences and removing, each only where it applies. A bundled extension SHALL offer no removal, and SHALL say why.

#### Scenario: From available to running in one place
- **WHEN** the operator installs an extension from its drawer
- **THEN** the same drawer offers allowing and enabling it, with no change of screen

### Requirement: An extension is authored through its own verbs
`uze agent extension create <id> --market <name>`, `uze agent extension check <path>` and `uze agent extension lsp` SHALL scaffold, validate and serve an extension. The official authoring Skill SHALL cover every kind.

#### Scenario: A scaffold is listed and passes
- **WHEN** `uze agent extension create board --market tools` runs in a linked marketplace
- **THEN** `extensions/board/` exists, `extensions[]` lists it, and `uze agent extension check` on it passes
