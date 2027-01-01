# marketplace Specification

## Purpose
Registry of marketplace discovery sources that maps a marketplace name to a generic Git/local source and resolves `marketplace.json` for plugin discovery.

## Requirements

### Requirement: Marketplace registry stores generic Git/local sources
The system SHALL store marketplace entries as `{name, source: Git|Local}` in `~/.uze/state/marketplaces.json`, where Git is a generic URL (not GitHub-specific) and Local is a filesystem path. The registry SHALL NOT copy plugin bytes. A Git source SHALL be recorded as its canonical identity (see the `marketplace-access` capability), not as the spelling the operator typed, and a source already registered in another spelling of the same repository SHALL be matched, not reported as a conflict.

#### Scenario: Add local marketplace
- **WHEN** user runs `uze market add /home/hiukky/ai`
- **THEN** system records `ai → Local{path:/home/hiukky/ai}` and `marketplace.json` is readable

#### Scenario: Add Git marketplace
- **WHEN** user runs `uze market add https://github.com/hiukky/ai`
- **THEN** system records `ai → Git{url:https://github.com/hiukky/ai}` without cloning plugins

#### Scenario: Add Git marketplace by short locator
- **WHEN** user runs `uze market add hiukky/ai` and the machine's default host is `github`
- **THEN** system records `ai → Git{url:https://github.com/hiukky/ai}`, the same entry the full URL records

#### Scenario: Add Git marketplace by scp-style locator
- **WHEN** user runs `uze market add git@github.com:hiukky/ai.git`
- **THEN** system records `ai → Git{url:https://github.com/hiukky/ai}` and does not read the argument as a local path

#### Scenario: Every spelling of a repository records one URL
- **WHEN** user adds the same repository as a short locator (`owner/repo`, `<alias>:owner/repo`), an `scp`-style locator (`git@host:owner/repo`) or an `ssh://git@host/…` URL with no port
- **THEN** each records the same `https://` URL

#### Scenario: Another spelling of a registered source
- **WHEN** user adds `git@github.com:hiukky/ai.git` while `https://github.com/hiukky/ai` is registered
- **THEN** system matches the existing entry and reports no conflict

### Requirement: A local marketplace path is recognised by its spelling
A local path SHALL be recognised only when it is spelled as one: starting with `/`, `./`, `../` or `~`, or a bare `.` or `..`. A single segment with no prefix (`ai`) SHALL be refused, suggesting `./ai` when that directory exists. A two-or-more-segment argument with no prefix is a short locator, and SHALL be refused as ambiguous when it is also an existing directory.

#### Scenario: Add the current directory
- **WHEN** user runs `uze market add .` inside a marketplace checkout
- **THEN** system records the checkout as a Local source, exactly as its absolute path would

#### Scenario: A bare word is not a path
- **WHEN** user runs `uze market add ai` and `./ai` is a marketplace checkout
- **THEN** system records nothing and fails suggesting `uze market add ./ai`

#### Scenario: Short locator that is also a directory
- **WHEN** user runs `uze market add hiukky/ai` and `./hiukky/ai` exists in the working directory
- **THEN** system records nothing and fails naming both readings, `./hiukky/ai` for the directory and `github:hiukky/ai` for the repository

### Requirement: Marketplace add validates marketplace manifest
The system SHALL validate that the marketplace source contains a readable `marketplace.json` with `plugins[]` entries (`name`, `source`, an optional free-text `category`), and that its own `name` is lowercase kebab-case of at most 64 characters (the `plugin` capability's rule), checked before anything is recorded or mirrored. An entry SHALL NOT describe its plugin: any other field on it, `description` and `keywords` included, SHALL be ignored rather than refused.

#### Scenario: Valid marketplace
- **WHEN** `marketplace.json` exists and is well-formed
- **THEN** `marketplace add` succeeds

#### Scenario: Invalid marketplace
- **WHEN** `marketplace.json` is missing or malformed
- **THEN** `marketplace add` fails with a clear error and records nothing

#### Scenario: A marketplace named outside the rule
- **WHEN** `marketplace.json` carries `"name": "My_Market"`
- **THEN** `marketplace add` fails, names `my-market` as the name it meant,
  and records nothing

#### Scenario: An entry that still describes its plugin
- **WHEN** a `plugins[]` entry carries `description` or `keywords`, as a
  manifest written for another reader may
- **THEN** `marketplace add` succeeds and neither value is read

### Requirement: Marketplace list and remove manage registry
The system SHALL list registered marketplaces, and `market remove <name>` SHALL be the marketplace's teardown on this machine: every package the Store holds from that marketplace is removed first, each through the same machine-removal path a per-package removal runs (inspect-before-detach, receipt-owned teardown, drift safety); the registry entry is removed last, only when none remains.

#### Scenario: List marketplaces
- **WHEN** user runs `uze marketplace list`
- **THEN** system shows `name`, `source` (path/URL), and plugin count

#### Scenario: Removing a marketplace takes its packages with it
- **WHEN** two packages installed from a marketplace and `uze market remove <name>` runs
- **THEN** both are detached (receipt-owned teardown each), their Store bytes are deleted, and the registry entry is removed

#### Scenario: A blocked package keeps the marketplace registered
- **WHEN** `uze market remove <name>` runs and one of its packages' teardown is blocked by drift
- **THEN** the marketplace stays registered, the answer names the blocked package and the ones that came off, and the exit status says the teardown did not complete

#### Scenario: The marketplace that installs nothing removes in one step
- **WHEN** `uze market remove <name>` runs with no package from it installed
- **THEN** only the registry entry (and any link it carries) is removed

#### Scenario: Remove marketplace
- **WHEN** user runs `uze market remove <name>` and no plugin from it is installed
- **THEN** registry entry is removed

### Requirement: Embedded official marketplace is pre-registered
The system SHALL treat the embedded official marketplace (`plugins/uze`, `marketplace.json` at repo root) as a pre-registered marketplace `uze` without requiring `marketplace add`.

#### Scenario: Official marketplace available
- **WHEN** system starts with no registry
- **THEN** `uze marketplace list` shows `uze` and `uze plugin list` can resolve `uze@uze`

### Requirement: A marketplace's catalogue is served from a cache
What a marketplace registered from a Git source offers SHALL be read from
a cached checkout in `UZE_HOME`'s cache, one per marketplace
recording its source and when it was read, rather than by cloning the
source. A catalogue SHALL stand for a bounded time, after which the next
read clones the source again; registering the same source again SHALL
refresh it immediately; removing the marketplace SHALL drop it. A
marketplace registered from a local path SHALL be read in place on every
read.

#### Scenario: A listing does not need the repository
- **WHEN** a marketplace was registered from a Git URL and its repository
  is later unreachable or gone
- **THEN** `market list`, `market inspect`, the plugin listing and
  inspecting one of its plugins still answer from the cached catalogue,
  with no clone attempted while the entry stands

#### Scenario: A catalogue is refreshed once per window, not once per screen
- **WHEN** a cached catalogue is older than its maximum age
- **THEN** the next read clones the source once and every read after it
  is served from the new checkout until it ages out in turn

#### Scenario: Registering the same source again refreshes the catalogue
- **WHEN** `market add` is run with a source already registered under the
  same name
- **THEN** the registry is unchanged and the cached catalogue is replaced
  by the clone that registration made

#### Scenario: A refill that fails answers with the last catalogue seen
- **WHEN** a cached catalogue has aged out and the source cannot be cloned
- **THEN** the read answers with the expired catalogue rather than nothing,
  and the refill is attempted again on the next read

#### Scenario: A local marketplace is never cached
- **WHEN** a marketplace was registered from a local path
- **THEN** every read parses its `marketplace.json` where it is, and no
  cache entry is written for it

#### Scenario: Removing a marketplace drops its catalogue
- **WHEN** `market remove` succeeds
- **THEN** the marketplace's cache entry is removed with its registration

#### Scenario: Deleting the cache costs one clone
- **WHEN** the cache directory is deleted
- **THEN** the next read clones the source again and answers exactly as
  before, since the cache is reconstructable and never authoritative

### Requirement: Detach follows the receipt ledger, not detection
The per-package removal SHALL undo every harness artifact the receipts ledger owns for the package, whether or not the harness's vendor binary is detected in the context the command runs in: the ledger is what says UZE delivered something, so an undetected-but-delivered harness is a receipt to tear down through its integration, never a harness to skip.

#### Scenario: An undetected harness's delivered bytes come back
- **WHEN** a package was delivered to a harness whose vendor binary is not on the PATH the command runs with, and the package is removed
- **THEN** that harness's delivered bytes are torn down through its integration, from the receipts

### Requirement: A plugin's listing is read from its own manifest
What the system shows about an offered plugin — its `description` and
`keywords`, in the plugin listing, `market inspect`, the plugins screen and
their JSON reports — SHALL be read from that plugin's `plugin.json`
at the revision the catalogue was read at. Reading it SHALL NOT clone or fetch beyond
what reading the catalogue already did. A plugin whose `plugin.json` is
missing, unreadable or carries no such field SHALL be listed without it,
never dropped from the listing and never failing it.

#### Scenario: Editing the plugin's manifest changes the listing
- **WHEN** a linked marketplace's plugin changes the `description` in its
  `plugin.json`, and nothing else
- **THEN** the next plugin listing shows the new description

#### Scenario: Each source kind is read at its catalogue's revision
- **WHEN** plugins are listed from a local, a Git and the official marketplace
- **THEN** each `plugin.json` is read in place for the local one, from the
  cached catalogue for the Git one and from the embedded snapshot for the
  official one

#### Scenario: A Git marketplace lists from its cached catalogue
- **WHEN** a marketplace registered from a Git URL is listed while its
  repository is unreachable and its cached catalogue stands
- **THEN** every plugin is listed with the `description` and `keywords`
  its `plugin.json` had at the catalogue's revision

#### Scenario: A plugin with a broken manifest is still listed
- **WHEN** one plugin's `plugin.json` is missing or is not JSON
- **THEN** the listing shows that plugin without a description, and every
  other plugin of the marketplace as usual

### Requirement: A marketplace may be linked to a checkout this machine develops

The system SHALL let an operator declare that this machine reads a
marketplace from a checkout they develop, rather than from the source the
registry records. The declaration SHALL be machine state and SHALL NOT be
written into any project file.

Unlinking SHALL restore resolution from the registered source and SHALL
leave the Store's bytes alone until something asks for them again.

#### Scenario: Linking a marketplace to a checkout
- **WHEN** an operator links a registered marketplace to a directory that
  is a Git work tree whose identity matches the marketplace's
- **THEN** the link is recorded in machine state, no project file changes,
  and subsequent resolution of that marketplace's plugins reads the
  checkout

#### Scenario: Linking to a directory that does not exist yet clones into it
- **WHEN** an operator links a registered marketplace to a path that does
  not exist
- **THEN** the marketplace's source is cloned into that path as an ordinary
  checkout the operator owns, reached the way any fetch reaches it (the
  `marketplace-access` transport ladder), and the link is recorded against it

#### Scenario: A linked checkout is the operator's, and UZE performs no Git on it
- **WHEN** a marketplace is linked to a checkout
- **THEN** UZE reads that working tree and never commits, fetches, checks
  out, stashes or resets it — its branch and its uncommitted work are the
  operator's alone

#### Scenario: Linking to a checkout of a different repository is refused
- **WHEN** an operator links a marketplace to a checkout whose repository
  identity is not the marketplace's
- **THEN** the link is refused, naming both identities, and nothing is
  recorded

#### Scenario: Unlinking returns to the registered source
- **WHEN** a linked marketplace is unlinked
- **THEN** the link record is removed and the next resolution reads the
  registered source

### Requirement: A linked marketplace resolves from its checkout's working tree

While a marketplace is linked, resolving any of its plugins SHALL read the
checkout's working tree — not its committed state and not its remote — and
SHALL re-ingest a plugin whose content there differs from what the Store
holds. Re-ingestion SHALL need no network and no commit.

#### Scenario: An edit in a linked checkout reaches the harness with no commit
- **WHEN** a plugin's content is edited in a linked marketplace's checkout
  and any command that resolves that plugin runs
- **THEN** the Store holds the edited content and every harness resolves it,
  with nothing committed and nothing fetched

### Requirement: A Git marketplace is cached as a repository, and acquired from it

A marketplace registered from a Git source SHALL be kept under the cache
tier as a repository rather than as a copied file tree, cloned without blobs
so that every commit and tree is present and file content is fetched only
for what is checked out.

A source that does not support the filter SHALL still work, and a checkout
pinned to any commit SHALL still be reachable — the repository keeps its
whole history.

#### Scenario: A pinned commit is still reachable
- **WHEN** a plugin is reproduced at a commit recorded in `agents.lock` that
  is not the ref's head
- **THEN** that commit is checked out from the cached repository

### Requirement: Acquiring a plugin checks out only its subdirectory from the cached repository

Acquiring a plugin from a cached Git marketplace SHALL update that
repository and check out only the plugin's own subdirectory — the path the
marketplace manifest already names — rather than cloning the source again.
Acquiring a second plugin from the same marketplace SHALL NOT open a second
connection to it.

#### Scenario: A second plugin from one marketplace costs no second clone
- **WHEN** a plugin is acquired from a marketplace whose repository is
  already cached, and then a second plugin from that same marketplace
- **THEN** neither acquisition clones the source again

### Requirement: A plugin's bytes live only in the Store, and the cache keeps only history

What enters the Store SHALL carry no repository metadata, so a stored
package never depends on the cache to be readable. The cache SHALL hold no
materialized copy of a plugin: after an install, the plugin's bytes SHALL
exist as files in exactly one place, the Store. What the cache keeps is the
repository's history.

#### Scenario: A plugin's bytes are materialized once
- **WHEN** a plugin has been installed from a Git marketplace
- **THEN** its files exist in the Store and nowhere else UZE owns

#### Scenario: The Store never carries repository metadata
- **WHEN** any package is installed from a Git marketplace
- **THEN** its stored bytes contain no repository metadata and are readable
  with the cache deleted

#### Scenario: Deleting the cache costs a clone and nothing else
- **WHEN** the cache tier is deleted entirely
- **THEN** every installed package still delivers, and the next acquisition
  clones once

### Requirement: A marketplace this machine cannot reach is skipped, never fatal

A marketplace whose identity resolves nowhere but the machine that declared
it — a local checkout with no remote — SHALL remain fully usable on that
machine, and SHALL be skipped rather than attempted on a machine that cannot
resolve it.

`uze install` and `uze update` SHALL install every plugin they can resolve,
SHALL skip each plugin whose marketplace this machine cannot reach, and
SHALL report each skip by name with the reason. The command SHALL succeed.

#### Scenario: A contributor gets the environment that is reachable
- **WHEN** `uze install` runs on a machine where one declared marketplace is
  a path that does not exist, and another is a reachable remote
- **THEN** the reachable marketplace's plugins are installed, the
  unreachable one's are skipped and named, and the command succeeds

#### Scenario: A skip is never silent
- **WHEN** any plugin is skipped for an unreachable marketplace
- **THEN** it is named in the command's own report, not only in `status`

#### Scenario: A local-only marketplace still installs where it exists
- **WHEN** plugins are installed from a marketplace with no remote, on the
  machine that has it
- **THEN** installation, delivery and removal behave exactly as for any
  other marketplace

#### Scenario: A reachable marketplace that fails is still an error
- **WHEN** a marketplace this machine can reach refuses or fails for any
  reason other than being unreachable by declaration
- **THEN** the command fails and reports it, rather than skipping it

#### Scenario: An offline machine is not unreachable by declaration
- **WHEN** a declared remote marketplace's host does not resolve, because
  the machine is offline
- **THEN** the command fails and says the machine is offline — "unreachable
  by declaration" names only a source that resolves nowhere but the machine
  that declared it

### Requirement: A project declaring a machine-local marketplace is reported as not fully reproducible

Every surface that reports a project's state SHALL say that a project
declaring a marketplace that resolves nowhere but the machine that declared
it cannot be fully reproduced elsewhere, and name which part.

#### Scenario: Status names what a clone would not reach
- **WHEN** a project declares plugins from a marketplace whose identity is a
  path on this machine
- **THEN** `uze status` reports the project as not fully reproducible
  elsewhere and names that marketplace and its plugins

### Requirement: An acquisition refused on credentials is reported as a credential question

When acquiring from a marketplace fails because the source could not be
authenticated or was not found under the operator's credentials, the system
SHALL report the marketplace's name, its identity, each transport it tried
with the reason each gave, and that the failure is one of access — rather
than surfacing the underlying tool's own output as the whole message.

#### Scenario: A private marketplace on a machine with no access
- **WHEN** `uze install` resolves a marketplace whose repository refuses the
  operator's credentials
- **THEN** the error names the marketplace, names its identity and each
  transport tried, and states that it could not be accessed with this
  machine's credentials
