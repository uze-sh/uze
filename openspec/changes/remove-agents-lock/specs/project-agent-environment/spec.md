## ADDED Requirements

### Requirement: Install leaves nothing owed
`uze install` SHALL leave the project's rule copies and what an earlier
release wrote in `AGENTS.md` settled when it finishes, so no second command
is owed. It SHALL also be reachable as `uze i`.

#### Scenario: Install settles what an earlier release left
- **WHEN** `uze install` runs in a project whose `AGENTS.md` still carries a
  region an earlier release wrote
- **THEN** the region is taken out in the same run, and the report says so

#### Scenario: The alias is the same command
- **WHEN** the user runs `uze i`
- **THEN** it behaves exactly as `uze install`, including its arguments
  and its report

### Requirement: What a project still owes is a reportable, non-error state
The system SHALL report drift between what a project declares
(`agents.yaml`), what this machine has installed (the Store) and what an
earlier release left in `AGENTS.md` as a normal, reportable state, not an
error and not collapsed into a generic "unhealthy" signal.

#### Scenario: Status reports a declared plugin this machine lacks
- **WHEN** the user runs `uze status` in a project that declares a plugin
  not present in the local Store
- **THEN** the report names it as not installed, distinguishable from an
  installed one, and names the command that installs it

#### Scenario: Reporting drift writes nothing
- **WHEN** drift is reported
- **THEN** no file in the project and nothing in the Store is created,
  modified or removed

### Requirement: A fresh machine installs from the declaration alone
`uze install` SHALL install the plugins a project declares on a machine with
no prior `uze market add` or `uze add` history for that project, taking each
marketplace's source and `ref:` from the declaration.

#### Scenario: Fresh machine with only the declaration
- **WHEN** the user runs `uze install` in a project that declares plugins
  not yet in the local Store
- **THEN** each is acquired from its declared marketplace and installed
  through the same lifecycle `uze add` uses

#### Scenario: Nothing to do
- **WHEN** the user runs `uze install` and every declared plugin is already
  installed
- **THEN** the command reports no changes and performs no acquisition

### Requirement: A project declares the plugins it uses
The system SHALL let a project declare, in `agents.yaml`, the marketplaces
it draws from and the plugins it takes from each, so that a clone holds what
`uze install` needs to bring them to another machine.

#### Scenario: Shorthand declares the plugin
- **WHEN** the author runs `uze flow@ai` in a project
- **THEN** `agents.yaml` declares `flow` under the `ai` marketplace

### Requirement: A declared plugin is recorded only once installed
`uze add` SHALL declare a plugin only after the package is in the Store, so
no declaration names a package this machine failed to install.

#### Scenario: A failed install leaves the declaration untouched
- **WHEN** `uze add` runs and installing the package fails, as on a package conflict
- **THEN** `agents.yaml` is not modified

### Requirement: The plan is computed from the declaration and the Store
The project environment plan SHALL compare what `agents.yaml` declares with
what this machine's Store holds, and nothing else. Computing it SHALL write
nothing and SHALL acquire nothing.

#### Scenario: A manifest edit is visible to the plan
- **WHEN** a plugin is added to `agents.yaml` and the plan is computed
  before anything is installed
- **THEN** the plan reports that declaration as pending work

#### Scenario: The plan is read-only
- **WHEN** the plan is computed in any state, drifted or not
- **THEN** no project file is written, and no package is acquired or ingested

### Requirement: What install does to a plugin no longer declared
`uze install` SHALL NOT remove from this machine's Store, or detach from any
harness, a plugin the manifest no longer declares: other projects may use
it, and it is machine scope (`uze remove -m`).

#### Scenario: A plugin taken out of the manifest
- **WHEN** the user removes a plugin from `agents.yaml` and runs `uze install`
- **THEN** the package is still in the Store and every harness still reads it

## MODIFIED Requirements

### Requirement: Project shorthand requires `@`
The `uze <plugin>@<marketplace>` shorthand SHALL require an explicit
`@marketplace` segment.

#### Scenario: Shorthand without `@` is rejected
- **WHEN** the user runs `uze flow` (no `@`)
- **THEN** the command fails with an error indicating `@marketplace` is
  required, and no declaration is written

### Requirement: Trust boundary preserved
A project's declaration SHALL NOT grant trust on its own. Installing a
declared plugin SHALL go through the same authorization decision as `uze
add`.

#### Scenario: Install honors the trust authority passed to it
- **WHEN** the user runs `uze install`, which resolves to a trust authority
  based on the `--trust` flag
- **THEN** each declared plugin's installation is authorized through that
  same authority, not silently trusted because a project declares it

### Requirement: Vendor neutrality
Reading and writing a project's declaration SHALL live in the vendor-neutral
core, never in a peer harness integration.

#### Scenario: Core has no integration dependency
- **WHEN** `uze-core` is compiled
- **THEN** it does not import any integration-specific code (Claude,
  Codex, Gemini, or OpenCode)

### Requirement: Project root resolution
The system SHALL deterministically resolve a project's root by walking
upward from the working directory, preferring `agents.yaml`, then the
repository's root, then `AGENTS.md`, falling back to the working directory
itself.

#### Scenario: Resolution from a subdirectory
- **WHEN** the user runs a project command from `<root>/subdir`, and
  `<root>` contains `agents.yaml`
- **THEN** the project root resolves to `<root>`

### Requirement: The client reports drift and never applies it
The workspace client SHALL surface project environment drift and offer
the action that resolves it, and SHALL NOT apply it on its own. Opening
the client must write nothing into a repository somebody is only looking
at, and that rule does not weaken because the write would be a helpful
one.

#### Scenario: Drift is surfaced with the action beside it
- **WHEN** the client is open on a project whose `agents.yaml` has
  changed since the last install
- **THEN** the drift is named where the project is described, with the
  action that applies it

#### Scenario: Opening the client applies nothing
- **WHEN** the client is opened on a drifted project and no action is
  taken
- **THEN** no project file and no attachment is written

#### Scenario: Reading drift costs no network
- **WHEN** the client computes the drift signal
- **THEN** it is answered from the project's own files and the Store's
  index alone, with no acquisition and no remote read

## REMOVED Requirements

### Requirement: Project-scoped desired state
**Reason**: It named `agents.lock` as the file a project declares in.
**Migration**: A project declares in `agents.yaml`, as the requirement above says.

### Requirement: Global vs project separation
**Reason**: It was worded against the lock, and named commands that no longer exist.
**Migration**: None: `command-grammar` states which scope each verb changes.

### Requirement: Remove disambiguation
**Reason**: It described removing from a project's lock, and a fallback to the machine that `command-grammar` retired.
**Migration**: None: "Removing undeclares; removing from the machine is asked for" holds.

### Requirement: Application API surface
**Reason**: It listed functions that were since renamed, and the lock they worked on is gone.
**Migration**: None: what the plan and the install do is stated by their own requirements.

### Requirement: Lock persistence ordering
**Reason**: There is no lock to persist.
**Migration**: None: the declaration keeps the same order, as the requirement above says.

### Requirement: The plan is founded on the manifest
**Reason**: It was worded against a plan founded on the lock.
**Migration**: None.

### Requirement: Install converges what the manifest no longer declares
**Reason**: What converged was the lock.
**Migration**: None: the package stays on the machine, as before.

### Requirement: Fresh-machine reproducibility
**Reason**: It reproduced what the lock recorded.
**Migration**: A fresh machine installs what each declared `ref:` names now. A project that needs one revision declares it there.

### Requirement: `desired ≠ actual` is a reportable, non-error state
**Reason**: It reported drift across four places, two of which are gone: the lock and the projected region.
**Migration**: None: what is declared and not installed is still reported.

### Requirement: Installing is one act
**Reason**: It reconciled a region of `AGENTS.md` UZE no longer writes.
**Migration**: None: `uze i` is still the same command.
