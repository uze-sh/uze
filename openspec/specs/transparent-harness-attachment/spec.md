# transparent-harness-attachment Specification

## Purpose
Lets a user run `uze setup` once per machine and `uze add <package>` once per
package, then use `claude` and `codex` normally, with the installed Agent
Skill available in every session — no per-invocation flags, no launcher, and
no manual per-project vendor configuration.

## Requirements

### Requirement: Machine-level setup is idempotent and harness-scoped
`uze setup` SHALL detect each supported harness independently (binary
present, version when cheaply obtainable) and install or refresh that
harness's UZE integration without requiring the other harness to be present.
Running `uze setup` more than once SHALL NOT duplicate installed state,
duplicate managed artifacts, or fail because a prior run already completed.
`uze setup` for one harness SHALL NOT write to another harness's
configuration.

#### Scenario: Second run is a no-op beyond refreshing state
- **WHEN** `uze setup` runs a second time with no change to the installed
  packages or the harness's own configuration
- **THEN** no new managed artifact is created
- **AND THEN** previously recorded integration state is left equivalent, not
  duplicated

#### Scenario: One harness is absent
- **WHEN** only one of the supported harnesses is installed on the machine
- **THEN** `uze setup` installs the integration for the detected harness
- **AND THEN** it reports the absent harness as not configured rather than
  failing the whole command

### Requirement: Package installation triggers attachment refresh, not a second install
When a package is installed with `uze add`, every harness with a completed
`uze setup` SHALL have its managed attachment for that package's Agent Skill
created or refreshed as part of that same `uze add` operation. The user
SHALL NOT need to run a separate sync, prepare, or per-harness command
afterward for the skill to become visible to a normal harness invocation.

#### Scenario: Adding a package after setup requires no further action
- **WHEN** `uze setup` has already completed for Claude Code and Codex
- **AND WHEN** the user runs `uze add <package>` for a package containing one
  Agent Skill
- **THEN** both harnesses' managed attachments for that skill exist
  immediately after `uze add` returns
- **AND THEN** no `uze sync` or equivalent command exists or is required

### Requirement: Attachment is a persistent, UZE-managed, user-scope reference
A transparent attachment SHALL be an artifact UZE materializes from the
package in the UZE store into the harness's own user-scope discovery
location. A file UZE renders (a `SKILL.md`, an agent definition, a manifest,
an MCP configuration, a policy sidecar) SHALL be written as a regular file,
and a file UZE carries unchanged SHALL be copied as a regular file; neither
SHALL be a link, and nothing a harness reads SHALL resolve into the store.

#### Scenario: Store update is reflected without a rewrite
- **WHEN** a UZE-managed attachment was materialized from a package in the
  UZE store
- **AND WHEN** that store package's content changes through UZE
- **THEN** the harness resolves the updated content without the operator
  rewriting or recreating anything: UZE rebuilds the attachment itself
- **AND THEN** the receipt proves the new content

#### Scenario: Removing a package removes its attachment
- **WHEN** a package with an active transparent attachment is removed from
  the UZE store
- **THEN** UZE removes the managed artifact for every harness that had it
- **AND THEN** nothing is left in any harness's discovery location

#### Scenario: A loose skill keeps its supporting files visible
- **WHEN** a skill with `references/` and `scripts/` is delivered to OpenCode
  through its own global root, `~/.config/opencode/skills`
- **THEN** `~/.config/opencode/skills/<label>` is a regular directory holding the
  rendered `SKILL.md` and copies of those files
- **AND THEN** OpenCode lists them in the skill's `<skill_files>`

#### Scenario: An edited delivered skill is drift, not a silent source
- **WHEN** the operator edits a file inside a delivered skill directory
- **THEN** `uze doctor` reports the attachment Drifted
- **AND THEN** UZE does not remove or overwrite it without the operator's
  action

### Requirement: UZE owns an attachment's lifecycle through a receipt
UZE SHALL own the artifact's lifecycle through a receipt that proves its
content: it SHALL rebuild the artifact when the store package changes through
UZE and SHALL remove it on `uze remove`/uninstall. The store SHALL remain the
single source of truth; a materialized artifact SHALL be reproducible from
the store and the engine alone.

#### Scenario: The receipt proves what was materialized
- **WHEN** UZE materializes an attachment into a harness's discovery location
- **THEN** a receipt records the artifact and the content that proves it

#### Scenario: An attachment is reproducible from the store
- **WHEN** a materialized attachment is deleted and UZE delivers the package
  again
- **THEN** the same artifact is produced from the store and the engine alone,
  with nothing read from the deleted copy

### Requirement: Attachment never disturbs unrelated entries in a shared discovery location
A harness's user-scope discovery location MAY already contain entries UZE
did not create. UZE SHALL namespace and track only the entries it manages,
SHALL NOT modify, move, or remove an entry it did not create, and SHALL
detect and avoid name collisions with existing entries.

#### Scenario: Pre-existing unrelated entry is left untouched
- **WHEN** a harness's user-scope discovery location already contains an
  entry not created by UZE
- **AND WHEN** `uze setup` or `uze add` runs
- **THEN** that pre-existing entry is unchanged
- **AND THEN** UZE's own entries are distinguishable as UZE-managed

### Requirement: Real project cwd is preserved and no manual per-project vendor config is required
Because attachment lives at harness user scope, resolving a project through
an attached harness SHALL use the real project working directory. The user
SHALL NOT be required to create, edit, or maintain any vendor-specific file
or directory inside the project for the attached skill to be available.

#### Scenario: Project directory contains no UZE-authored vendor files
- **WHEN** a package's Agent Skill is transparently attached through user
  scope
- **AND WHEN** the user opens a project directory that never received
  explicit UZE project-level exposure
- **THEN** the project directory contains no UZE-authored `.claude` or
  `.agents` vendor configuration
- **AND THEN** the harness still resolves the attached skill through its own
  user-scope discovery

### Requirement: No launcher and no wrapper are required for normal invocation
The system SHALL NOT require `uze claude`, `uze codex`, or any UZE-specific
subcommand to start a harness with the attached capability available. It
SHALL NOT install a process wrapper replacing the harness's executable on
the user's PATH, nor edit the user's shell startup files. Outside the
workspace, a harness command SHALL run the harness's own executable. Where a
capability reaches a harness only through the workspace's launch, the system
SHALL report that, never leave it silently missing.

#### Scenario: Plain harness invocation is sufficient
- **WHEN** `uze setup` and `uze add` have completed for a harness
- **THEN** starting that harness with its own normal command and no UZE
  arguments makes the attached skill available
- **AND THEN** no UZE-provided executable is required to be on PATH ahead of
  the harness's own executable

#### Scenario: Setup leaves the shell alone
- **WHEN** `uze setup` completes for any harness
- **THEN** no shell startup file under the user's home has changed

#### Scenario: A capability only the workspace can deliver
- **WHEN** a project authors skills under `.agents/skills` and a harness
  reads them only through the workspace's launch
- **THEN** `uze inspect` and `uze status` say they reach that harness inside
  the workspace

### Requirement: Minimal integration state is recorded without harness secrets
UZE SHALL record, per harness, at least: harness identifier, detected
version (when available), integration strategy, whether setup completed, and
the managed artifact paths it created. UZE SHALL NOT store harness
authentication credentials or other harness secrets in this state.

#### Scenario: Doctor reports integration state
- **WHEN** `uze doctor` runs after `uze setup` has completed for a harness
- **THEN** it reports that harness's installed/configured status without
  printing any credential material

### Requirement: Setup and runtime transparency are verified as distinct phases
An opt-in conformance test for transparent attachment SHALL distinguish a
setup phase (`uze setup` completing and producing the expected managed
state, verified independently of process invocation) from a runtime phase (a
plain harness invocation with no UZE-specific arguments and no test-authored
preparation step executed immediately before that invocation). A test SHALL
NOT claim runtime transparency was verified solely because setup succeeded.

#### Scenario: Setup-only success is not reported as runtime-verified
- **WHEN** a setup-phase test confirms the managed attachment exists on disk
- **AND WHEN** no runtime-phase invocation of the real harness has run
- **THEN** the capability's transparent-attachment verification remains
  unverified, not verified

### Requirement: Real-harness conformance runs isolated and names environment blocks
Real-harness conformance SHALL run against a temporary, isolated home
directory and UZE home, never the operator's real harness configuration.
Authentication or quota failures during a runtime probe SHALL be classified
as an environment block, never as incompatibility.

#### Scenario: A conformance run leaves the operator's configuration alone
- **WHEN** a real-harness conformance run completes
- **THEN** it ran with a temporary home directory and UZE home, and the
  operator's real harness configuration is unchanged

#### Scenario: Quota failure during a runtime probe is an environment block
- **WHEN** a runtime-phase probe invokes the real harness and the harness
  reports an authentication or quota condition
- **THEN** the probe's verification result is an environment block
- **AND THEN** the capability is not reported as incompatible or unsupported

### Requirement: A generated directory is replaced whole
When UZE rebuilds a directory a harness reads (a generated plugin, a skill
directory), it SHALL build the new tree beside the destination and replace
the destination in one rename, so a reader observes either the previous tree
or the new one and never a partially written one. A build that fails SHALL
leave the destination as it was and SHALL remove what it staged.

#### Scenario: A session open during install reads a whole plugin
- **WHEN** Claude Code reads a UZE-generated plugin from its directory
  marketplace while `uze install` rebuilds that plugin
- **THEN** every file Claude reads belongs to the same build

#### Scenario: A failed rebuild keeps the delivered tree
- **WHEN** a rebuild fails because a supporting file links outside its package
- **THEN** the previously delivered directory is unchanged
- **AND THEN** no staging directory is left beside it

### Requirement: A receipt from an earlier shape is retired before the current one is attached
When a capability already has a receipt for an integration whose artifact is
a different kind than the one this build plans for it, UZE SHALL inspect the
earlier artifact before attaching: a matched one SHALL be detached and its
receipt forgotten, a missing one SHALL be forgotten, and anything else SHALL
be left in place with the capability reported as held back and the reason.

#### Scenario: A beta.3 skill link becomes a directory
- **WHEN** a skill was attached by an earlier build as a symlink at
  `~/.agents/skills/flow:review`
- **AND WHEN** this build installs the same package
- **THEN** the symlink is removed and a regular directory takes its place
- **AND THEN** the ledger holds only the new receipt

#### Scenario: A changed earlier artifact is not overwritten
- **WHEN** the earlier symlink was repointed by the operator
- **THEN** it is left in place
- **AND THEN** the install reports the skill held back for that harness

### Requirement: Delivery is derived from a measured dialect table
The system SHALL keep, per harness, a table of measured facts about what the
harness discovers, follows, expands and accepts, each fact stating the
harness version it was measured on and the conformance check that proves it.
A test SHALL fail a fact that names no measured version, or whose check is
not a function the conformance Lab defines, and the table SHALL be rendered
into the published harness matrix.

#### Scenario: A fact names a check the Lab defines
- **WHEN** a harness states a fact whose `proven_by` names a function the
  conformance tree does not define, or the fact names no measured version
- **THEN** the workspace test suite fails, naming the harness and the fact

#### Scenario: A fact proved by the contract is rechecked by the conformance run
- **WHEN** a fact names a check under `conformance/contract/` and a new
  harness version stops behaving as the fact says
- **THEN** that contract check fails in the conformance run, while a fact
  proved only by an experiment under `conformance/experiments/` is
  rechecked only when that experiment is run on demand

### Requirement: A harness's agent dialect is declared once
The fields a harness accepts on an agent SHALL be declared as data in that
harness's vertical (its agent dialect), and that one declaration SHALL render
the delivered file, answer `plugin check` and state the loss at install, so
the three never disagree.

#### Scenario: A harness that drops a field is told before install
- **WHEN** an agent declares `model: haiku` at the root and OpenCode's
  agent dialect does not carry it
- **THEN** the install delivers the agent without the field and reports it
  Degraded for OpenCode, naming the field

### Requirement: A harness reads only its own vendor store
No configuration or discovery file of a harness that UZE, or a vendor CLI on
its behalf, writes SHALL name a path under `$UZE_HOME` outside that harness's
vendor store. The exceptions are a launch argument or environment for one
process, a scratch directory its reader recreates on demand, an earlier
artifact reported as drifted, and the harness's own transcripts.

#### Scenario: Every harness file points only into its store
- **WHEN** plugins with skills, agents, MCP servers, hooks and rules are installed for every harness
- **THEN** every `$UZE_HOME` path in any harness configuration or discovery file lies inside the vendor store of the harness that owns the file

#### Scenario: The disposable tiers really are
- **WHEN** `runtime/` and `cache/` are moved away after an install
- **THEN** each harness still lists and loads every delivered plugin, skill, agent and MCP server, and its hooks and rules still run

#### Scenario: A workspace launch is per process
- **WHEN** the workspace launches an agent with a context directory under `$UZE_HOME`
- **THEN** that path appears only in the launched process's arguments or environment, never in a harness configuration file

### Requirement: A delivery never depends on the package bytes being present
A package whose bytes are missing from the sources SHALL keep its builds, its
place in every catalogue and its receipts. It SHALL be reported as missing
its bytes, and SHALL NOT be pruned, detached or rebuilt until the bytes
return.

#### Scenario: Sources moved away
- **WHEN** `sources/` is moved away and `uze doctor` or the workspace starts
- **THEN** every harness still lists and loads every delivered plugin
- **AND** each package is reported as missing its bytes, and no receipt is detached

### Requirement: A vendor store is the one marketplace UZE registers
Each harness that installs plugins from a marketplace SHALL have exactly one
UZE marketplace, and it SHALL be that harness's vendor store. It SHALL hold
the builds of author-enveloped and generated packages alike, each build
recording its origin. Publishing SHALL replace only builds whose key changed.

#### Scenario: Both origins in one marketplace
- **WHEN** a package with its own Claude Code envelope and a package without one are installed for Claude Code
- **THEN** both are plugins of the one UZE marketplace Claude records, and that marketplace is Claude Code's vendor store

#### Scenario: An unchanged package is not rebuilt
- **WHEN** one package is updated while another stays the same
- **THEN** only the updated package's build is replaced, and a file a hook added to the other build is still there

#### Scenario: An upgrade of UZE re-renders
- **WHEN** UZE is upgraded to a build whose rendering changed and no package changed
- **THEN** every build is rendered again

#### Scenario: An earlier install moves without losing its plugins
- **WHEN** a machine with plugins under `uze-local` and `uze-store`, pointing into `runtime/`, is upgraded and installs again
- **THEN** every plugin is installed from the vendor store's one marketplace, no receipt still names `uze-local`, and `uze-local` is no longer registered
- **AND** every `uze-store` plugin was repointed, not uninstalled and installed again

#### Scenario: A disabled Codex plugin under uze-local
- **WHEN** the operator had disabled a Codex plugin installed under `uze-local`
- **THEN** it is left as it is and reported, and it is not installed a second time

#### Scenario: A repoint that fails on Codex
- **WHEN** re-adding Codex's marketplace from the vendor store fails
- **THEN** the previous marketplace root is registered again and the failure is reported

### Requirement: A managed reference that resolves to nothing is adopted, not preserved

When UZE attaches a capability and finds a reference already occupying the
name it needs, it SHALL distinguish by whether that reference resolves.

A reference that resolves to nothing carries no capability into the harness,
so preserving it protects no work and blocks the attachment permanently.
UZE SHALL replace it with the reference it meant to create. A UZE-owned
target that moved leaves this shape behind on every machine that had one.

#### Scenario: A reference pointing at a path that no longer exists is replaced
- **WHEN** attaching a capability whose discovery name is occupied by a
  reference whose target does not exist
- **THEN** the reference is replaced with the one being attached, the
  attachment succeeds, and the operation it is part of continues

### Requirement: A reference that still resolves is preserved

A reference that still resolves MAY be somebody's own — a managed-looking
name is not ownership proof — and SHALL continue to be preserved, with the
attachment refused and the reason reported.

#### Scenario: A reference somebody repointed at their own content is preserved
- **WHEN** attaching a capability whose discovery name is occupied by a
  reference that resolves to content UZE was not attaching
- **THEN** the reference is left exactly as it is, the attachment is refused,
  and the reason names the path

### Requirement: A reference whose target cannot be read is preserved

Absence is the only ground for adoption. A reference whose target cannot be
read for any other reason — a directory this user may not traverse, a volume
not mounted, a dead network path — SHALL be preserved: UZE cannot tell it
apart from one that resolves, and what it cannot tell about it does not
touch.

#### Scenario: A reference whose target cannot be read is preserved
- **WHEN** attaching a capability whose discovery name is occupied by a
  reference whose target cannot be read for a reason other than its absence
- **THEN** the reference is left exactly as it is and the attachment is
  refused

### Requirement: A held name stops only its own capability

A name held by something UZE does not own SHALL stop that capability and no
other. Since the package is already in the Store and its other capabilities
attached by then, it SHALL be reported the way a derived view that failed to
refresh already is: named, warned about, and not the installation's verdict.

The refusal SHALL be explicit in every case. A silent skip, and an automatic
retry under a different name, are both forbidden.

#### Scenario: One blocked reference does not decide the whole operation's fate
- **WHEN** an install delivers several capabilities and one discovery name is
  occupied by a reference that still resolves
- **THEN** the refusal names that capability, the capabilities that could be
  delivered are delivered, and the occupant is untouched

#### Scenario: A blocked capability is never silent
- **WHEN** any capability is not delivered because its name is held
- **THEN** the command says which capability, for which harness, and why

### Requirement: A dangling reference UZE wrote is detectable and removable

A reference in a harness's user-scope discovery location that resolves to
nothing, points inside `$UZE_HOME`, and is claimed by no receipt SHALL be
reported by `uze doctor` and SHALL be removable through it. Nothing but UZE
writes inside `$UZE_HOME`, so such a reference can only be UZE's own — left
by a capability that was renamed or removed while its receipt was lost.

A reference that resolves, or that points anywhere outside `$UZE_HOME`,
SHALL NOT be reported or touched by this sweep.

#### Scenario: A renamed capability's leftover is found
- **WHEN** a discovery location holds a reference into `$UZE_HOME` that
  resolves to nothing and that no receipt claims
- **THEN** `uze doctor` reports it, names its path, and offers to remove it

#### Scenario: Somebody else's entry is never swept
- **WHEN** a discovery location holds a reference that resolves, or one
  pointing outside `$UZE_HOME`
- **THEN** the sweep neither reports nor touches it

#### Scenario: A healthy machine reports no leftovers
- **WHEN** every reference in every discovery location resolves and is
  claimed by a receipt
- **THEN** `uze doctor` reports no leftovers
