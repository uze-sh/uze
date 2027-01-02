# plugin Specification

## Purpose
Install, update, remove, and list plugins via `name@marketplace` through the existing acquisition → Store → native projection pipeline, keeping `uze add <path>` as a direct-source shortcut.

## Requirements

### Requirement: Plugin install resolves marketplace entry and converges into acquisition
The system SHALL resolve `uze add <name>@<marketplace>` (and its shorthand `uze <name>@<marketplace>`) by looking up the marketplace registry, reading its `marketplace.json` to find the plugin entry's `source`, and then running the existing `PackageSource` acquisition (Git/Local) → `Store` → `native projection` pipeline. The Store SHALL remain unaware of marketplace.

#### Scenario: Install from local marketplace
- **WHEN** user runs `uze add flow@ai` and `ai` was added via local path
- **THEN** system resolves `flow → ./plugins/flow`, materializes it, installs to Store, and attaches via native projection where applicable

#### Scenario: Install from Git marketplace
- **WHEN** user runs `uze add flow@ai` and `ai` is a Git marketplace
- **THEN** system clones/marketplace-resolves the plugin subdirectory and installs it identically to a local marketplace's

### Requirement: Plugin install is idempotent and shows marketplace provenance
The system SHALL record installed plugins with their `{name, marketplace}` provenance and make installing idempotent.

A bare plugin name already active from a different marketplace SHALL be resolvable at the root install form: `--alias <name>` installs alongside it, `--replace` takes the other one's name once it is safe to (ADR-036).

#### Scenario: Re-install same plugin
- **WHEN** `flow@ai` is already installed and user runs `uze flow@ai` again
- **THEN** system reports already installed without re-cloning or duplicating

#### Scenario: A name already taken by another marketplace
- **WHEN** `uze flow@other` runs and `flow` is already active from `ai`
- **THEN** it is refused unless `--alias` or `--replace` says which resolution is wanted

### Requirement: Plugin list shows marketplace and update availability
The system SHALL list installed plugins with their marketplace and their
freshness state, and `plugin list` SHALL show the marketplace column.
Freshness SHALL be one of **up to date**, **behind**, **linked** or **not
checked** (see the `plugin-freshness` capability); no version number SHALL
be shown, because nothing in the chain carries one.

#### Scenario: List plugins
- **WHEN** user runs `uze plugin list`
- **THEN** output includes `name`, `marketplace` (e.g., `ai`,
  `uze`), and `freshness`

#### Scenario: An uncompared plugin is not reported as current
- **WHEN** an installed plugin's freshness has never been established
- **THEN** `uze plugin list` reports it as **not checked**, distinct from
  a plugin reported as **up to date**

### Requirement: Plugin update and remove use marketplace-resolved source
The system SHALL update a marketplace-installed plugin by re-resolving its
marketplace entry and running the existing update pipeline, and remove SHALL
detach via native projection then delete Store bytes, respecting ADR-009.

An update SHALL be refused, with the installed revision left in place, when
the revision it would install introduces an executable capability the
installed one did not have and the operator has not authorized it.

#### Scenario: Update plugin
- **WHEN** user runs `uze plugin update flow@ai` and the marketplace's plugin has a newer commit
- **THEN** system re-acquires and replaces the Store package

#### Scenario: Remove plugin
- **WHEN** user runs `uze plugin remove flow`
- **THEN** system detaches via `Integration` (native or capability) per ADR-009 and removes Store bytes; `marketplace remove ai` remains blocked while plugins from `ai` are installed

#### Scenario: Update introducing execution is refused without authorization
- **WHEN** the newer revision of `flow@ai` declares a hook handler or MCP
  server command the installed revision did not, and the operator has not
  authorized it
- **THEN** the installed revision stays in place and the reason is reported

### Requirement: A name has one spelling, the one every harness accepts
The system SHALL hold every plugin name, marketplace name and install alias
to lowercase kebab-case: one or more runs of `a-z` and `0-9` joined by
single `-`, at most 64 characters. A name outside the rule SHALL be refused
before anything is written, and the refusal SHALL name the rule and, when
one can be derived, the corrected name.

#### Scenario: An uppercase plugin name is refused with the name it meant
- **WHEN** a marketplace's plugin carries `"name": "Flow"` in its
  `plugin.json` and the operator installs it
- **THEN** the install fails before any byte reaches the Store, and the
  error says `try \`flow\``

#### Scenario: A name the vendor CLIs would read as a flag is refused
- **WHEN** a plugin is named `-force`
- **THEN** it is refused by the same rule, never passed to a vendor CLI

#### Scenario: Two spellings never become two packages
- **WHEN** a package `flow@ai` is installed and the operator installs
  `Flow@AI`
- **THEN** it resolves to the same package `flow@ai`, and no second Store
  entry or registration is created

### Requirement: The case a person types is forgiven
The system SHALL lowercase a plugin, marketplace or alias name a person
types to refer to one that exists or to choose an alias before resolving
it. Resolution against the record SHALL stay exact.

#### Scenario: Install and remove in another case
- **WHEN** the operator runs `uze add -m Flow@AI` and then
  `uze remove -m FLOW`
- **THEN** `flow@ai` is installed and then removed

#### Scenario: Every typed reference is forgiven
- **WHEN** a person types a name in another case as the `<plugin>@<market>`
  install spec, the `update`, `remove` or `inspect` plugin argument, the
  name argument of `uze market remove`, `link`, `unlink` or `inspect`,
  `--alias`, the `--market` of `uze agent plugin create`, or at the
  collision prompt
- **THEN** the name is lowercased before it is resolved

### Requirement: A name that becomes or comes from a file is not forgiven
A name that becomes an authored file's name, the `<name>` of `uze agent
market create` and `uze agent plugin create`, SHALL NOT be lowercased but
refused under the name rule, and neither SHALL a name read from a file,
because the harness reading the same file does not forgive it.

#### Scenario: A scaffold name in another case is refused
- **WHEN** the operator runs `uze agent plugin create Flow --market ai`
- **THEN** the command fails under the name rule and nothing is written

#### Scenario: A name read from a file in another case is refused
- **WHEN** a plugin's `plugin.json` carries `"name": "Flow"`
- **THEN** the name is refused under the name rule rather than lowercased

### Requirement: Plugin install reports requirements
`uze install` SHALL validate the package's declared requirements and derive the effective set (declared plus packager-introduced) before attaching any capability, SHALL complete the install regardless of what is missing, and SHALL report each requirement as met or unmet — an unmet one with the command that installs it.

#### Scenario: Install with all requirements met
- **WHEN** every effective requirement of the package is already on the machine
- **THEN** install proceeds and the report marks each requirement as met

#### Scenario: Install with a missing requirement
- **WHEN** an effective requirement is missing
- **THEN** the package's capabilities are attached and the report marks it unmet with the install command for the person to run

### Requirement: Plugin list shows requirement status
`uze status -m` and `uze inspect` SHALL show, per installed package, whether its effective requirements are met, and for an unmet one the executable and the command that would install it.

#### Scenario: Unmet requirement in the list
- **WHEN** an installed package has an unmet requirement
- **THEN** the list row for that package names the missing executable and the install command

### Requirement: An open workspace keeps plugins current

While the workspace client is open, on the same tick as the release check,
UZE SHALL fetch each registered Git marketplace whose last answer is over
an hour old, one process at a time, and SHALL then apply the pending
updates that need no new trust. Each outcome SHALL be raised as a toast.

#### Scenario: A plugin released while the workspace is open

- **WHEN** a marketplace publishes a plugin's new revision that asks for no
  new execution, and the workspace has been open for over an hour
- **THEN** a later tick installs it and a toast names the plugin

#### Scenario: An update that needs consent

- **WHEN** the new revision asks to execute something new
- **THEN** it is not installed, and a toast that stays names the plugin and
  says it waits for confirmation

#### Scenario: Two clients

- **WHEN** two clients tick while a marketplace's answer is stale
- **THEN** one fetches it and the other fetches nothing

### Requirement: A marketplace mirror fetches branches and tags only

Fetching a marketplace's mirror SHALL bring its branches and tags and no
other refs.

#### Scenario: A GitHub marketplace with open pull requests

- **WHEN** the mirror of a GitHub marketplace is fetched
- **THEN** no `refs/pull/*` ref is fetched into it
