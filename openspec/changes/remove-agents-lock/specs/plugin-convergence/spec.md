## Purpose

Brings declared plugins to this machine, which holds each in one version for
every project, and says what moves them, with no lock kept beside the
declaration.

## ADDED Requirements

### Requirement: No project file records what was resolved
UZE SHALL NOT write, beside what declares a plugin, a file recording the
revision or digest it resolved to, and SHALL NOT read one. What is installed SHALL be answered
by this machine's Store alone.

#### Scenario: Adding a plugin
- **WHEN** `uze add flow@ai` runs where plugins are declared
- **THEN** `flow` is declared and installed, and no `agents.lock` exists

### Requirement: Install adds what is missing and moves nothing
`uze install` SHALL install each declared plugin this machine lacks, from the
`ref:` its marketplace declares. A declared plugin already installed SHALL be
left at its revision.

#### Scenario: A fresh machine
- **WHEN** `uze install` runs where none of three declared plugins is installed
- **THEN** the three are installed and delivered, and the report names the revision of each

#### Scenario: An older revision is installed
- **WHEN** `flow` is installed at an older commit than its branch now holds and `uze install` runs
- **THEN** `flow` stays at that commit, and the report names `uze update` as what moves it

### Requirement: Update moves a plugin to what its marketplace declares
`uze update` SHALL move each declared plugin on this machine to the commit its
declared `ref:` names now, for everything that uses it. A `ref:` naming a full commit
SHALL hold the plugin there, and no `ref:` SHALL name the repository's default
branch, whatever ref this machine registered the marketplace at.

#### Scenario: A branch
- **WHEN** a marketplace declares `ref: main`, `main` moved, and `uze update` runs
- **THEN** the plugin is installed at the new commit and no file but the Store's own records it

#### Scenario: No ref declared
- **WHEN** this machine registered a marketplace at `v1`, a marketplace declares no `ref:`, and `uze update` runs
- **THEN** the plugin is at the default branch's commit, and every later update on this machine keeps following that branch

#### Scenario: A tag moved at its source
- **WHEN** a marketplace declares a tag as `ref:`, its author moved the tag, and `uze update` runs
- **THEN** the plugin is installed at the commit the tag names now

#### Scenario: A commit holds
- **WHEN** a marketplace declares a commit as `ref:` and `uze update` runs
- **THEN** the plugin stays at that commit

### Requirement: A marketplace held differently is named, never replaced
Where a declaration names a marketplace from another source or `ref:` than the
one this machine's plugins came from, `uze install` and `uze status` SHALL name
both, and SHALL leave what is installed.

#### Scenario: Two declarations, two refs
- **WHEN** `flow` was installed from `ai` at `v1`, another declaration names `ai` at `v2`, and `uze install` runs for it
- **THEN** `flow` stays at `v1`, and the report names `v1`, `v2` and `uze update`

### Requirement: A built-in plugin follows the running binary
A declared plugin of the marketplace built into uze SHALL be brought to the
running binary's bytes by `uze install` and `uze update`, and reported as
updated when they differed. The binary is its only source.

#### Scenario: Another build was here
- **WHEN** the machine holds bytes of a built-in plugin another uze build left
- **THEN** `uze install` replaces them with this binary's and reports the update

### Requirement: Rule copies are compared with the installed plugin
Where UZE copies a plugin's rules beside what declares it, each copy SHALL be
compared with the plugin this machine has installed. A copy that differs SHALL be named and never
overwritten by `uze install`. With the plugin not installed, its copies SHALL
be reported as not verified.

#### Scenario: A copy differs
- **WHEN** a copied rule differs from the installed plugin's and `uze install` runs
- **THEN** the file keeps its bytes and the report names it

#### Scenario: The plugin is not installed
- **WHEN** `uze status` runs in a clone whose plugin this machine lacks
- **THEN** its rule copies are reported as not verified, and nothing is fetched

### Requirement: A lock an earlier release left is named and kept
Where a project's main working tree holds an `agents.lock` UZE generated, `uze
install` and `uze status` SHALL name it as no longer read. UZE SHALL NOT delete
or change it, and SHALL ask nothing about it: it is in the project's Git, and the
person removes it.

#### Scenario: A project that still holds one
- **WHEN** `uze install` runs in a project whose tree holds a generated `agents.lock`
- **THEN** the file keeps its bytes, and the report says it is no longer read and can be deleted

#### Scenario: An isolated checkout
- **WHEN** `uze install` runs in an agent's own checkout that holds one
- **THEN** the file is unchanged, and nothing is said of it
