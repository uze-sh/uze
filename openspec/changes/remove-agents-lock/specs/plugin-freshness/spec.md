## MODIFIED Requirements

### Requirement: Freshness is the commit, and nothing declares a version

A plugin's freshness SHALL be the relationship between the marketplace
revision its bytes were resolved at and the revision its ref points at now:
the `ref:` it was installed for, or the marketplace's own where none was
declared. No version field SHALL be introduced into `plugin.json`,
`marketplace.json` or `agents.yaml`, and no surface SHALL report a version
number the chain does not carry.

#### Scenario: A plugin resolved at the ref's current head is up to date
- **WHEN** a plugin's installed revision equals the revision its ref
  resolves to
- **THEN** it reports **up to date**, and no update is offered for it

#### Scenario: A plugin behind its ref reports how far behind
- **WHEN** its ref has moved past the installed revision
- **THEN** it reports **behind**, with the number of commits between the
  two

#### Scenario: A plugin never compared reports so, and does not guess
- **WHEN** freshness has never been established for a plugin, or the last
  attempt to establish it failed
- **THEN** it reports **not checked**, never "up to date"

### Requirement: Establishing freshness is a write-free read on every read path

Reporting freshness SHALL NOT clone, fetch, install, or modify anything.
Every read surface — `uze status`, `uze plugin list`, `uze plugin inspect`,
the plugins screen, the overview — SHALL answer from what UZE has already
observed, and SHALL report **not checked** rather than reaching the network
to avoid saying so.

#### Scenario: A read path offline still answers
- **WHEN** the network is unavailable and a freshness-reporting command is
  run
- **THEN** the command succeeds, reports each plugin's last established
  freshness, and reports **not checked** for any plugin that has none

#### Scenario: A read path never writes
- **WHEN** any freshness-reporting command is run
- **THEN** no package bytes, no receipt and no manifest is modified by it

### Requirement: The client establishes freshness in the background and applies only what asks nothing

When the workspace client opens, the system SHALL establish freshness off
the render thread — no surface waits on it — and SHALL report each answer
as it arrives.

It SHALL apply, without asking, only a revision that introduces no
executable capability the installed revision did not already have. A
revision that introduces one SHALL be reported as available and SHALL NOT
be applied. What it applies is machine scope only: no project file SHALL be
written by it.

#### Scenario: Opening the client never blocks on the network
- **WHEN** the client opens and a marketplace's source is slow or
  unreachable
- **THEN** every screen draws immediately with the freshness last
  established, and the answer replaces it when it arrives

#### Scenario: A Markdown-only revision applies on its own
- **WHEN** the worker finds a newer revision of an installed plugin whose
  capabilities are Skills alone
- **THEN** it is installed, and the operator is told what was updated

#### Scenario: A revision adding a hook or an MCP server is offered, not applied
- **WHEN** the worker finds a newer revision that adds a hook handler or an
  MCP server command the installed revision did not have
- **THEN** the installed revision is untouched, and the plugin is reported
  as having an update that needs an explicit decision

#### Scenario: The worker never rewrites a project
- **WHEN** the worker applies any update
- **THEN** no file of any project is modified by it

## REMOVED Requirements

### Requirement: `uze update` moves a project's pins; `uze install` never does
**Reason**: There are no pins in a project to move or reproduce.
**Migration**: A project that needs one revision declares it as its marketplace's `ref:`. What `uze install` and `uze update` do is stated by `plugin-convergence`.

### Requirement: A linked marketplace is never the source of a pin
**Reason**: Nothing is pinned in a project any more.
**Migration**: None: `uze update` still takes a linked marketplace's plugins from the checkout, and says so.

### Requirement: A linked marketplace's plugins are not checked against the lock's integrity
**Reason**: There is no integrity recorded in a project to check.
**Migration**: None.
