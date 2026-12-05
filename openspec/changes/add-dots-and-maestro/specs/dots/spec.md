## Purpose

A dots is a Git repository a team shares and the directory an agent is
opened in: it declares the repositories, roles, rules and plugins the team
works with, so none of it has to be committed to the repositories
themselves.

## ADDED Requirements

### Requirement: A dots is a project whose manifest declares repositories
A dots SHALL be a project whose `agents.yaml` declares `repos:`, each entry
naming a repository by `git`, with an optional `ref` and `path`. The
project root SHALL be found as for any project. An entry with a key the
schema does not know SHALL be refused, naming the entry and the key.

#### Scenario: A repository is declared
- **WHEN** `agents.yaml` declares `repos.back` with a `git` and a `ref`
- **THEN** the project lists `back` as a repository of the dots, at `back/` unless `path` says otherwise

#### Scenario: A mistyped key is an error
- **WHEN** an entry writes `delivry: push`
- **THEN** the manifest is refused and the message names `repos.back` and `delivry`

### Requirement: A repository entry overrides the common policy key by key
An entry's policy keys SHALL override the manifest's common policy for
that repository only, key by key; a key the entry omits SHALL keep the
common value. An `agents.yaml` the repository itself holds SHALL win over
both inside that repository.

#### Scenario: One key is overridden
- **WHEN** the common policy sets `delivery: push` and `branch: conventional`, and `repos.back` sets only `delivery: pull-request`
- **THEN** agents in `back` deliver by pull request and name branches as conventional

#### Scenario: The repository's own manifest wins
- **WHEN** `back` holds its own `agents.yaml` declaring `delivery: push`
- **THEN** agents in `back` deliver by push, whatever the dots' entry says

### Requirement: A personal overlay never reaches the team
`agents.local.yaml` SHALL have the shape of `agents.yaml` and its values
SHALL win over it. The system SHALL keep it out of Git and SHALL NOT push
it, and `uze dots check` SHALL report one that is tracked.

#### Scenario: A personal limit
- **WHEN** `agents.yaml` caps live spawned agents at six and `agents.local.yaml` caps them at three
- **THEN** the cap in effect is three, and `git status` shows no change

#### Scenario: A tracked overlay is reported
- **WHEN** `agents.local.yaml` is tracked by Git
- **THEN** `uze dots check` reports it and names `git rm --cached`

### Requirement: Clones live in the dots and are ignored by it
Each declared repository SHALL be cloned at its path inside the dots. The
system SHALL keep the dots' ignore list in step with `repos:` without
editing a file the team shares, and SHALL NOT commit a clone. A clone
SHALL be moved only by fast-forward and only on an explicit action.

#### Scenario: A new repository is ignored
- **WHEN** a repository is added to `repos:` and cloned
- **THEN** the dots' `git status` does not list it

#### Scenario: A clone that cannot fast-forward is left alone
- **WHEN** the clone holds local commits the remote lacks
- **THEN** it is not moved and the report says why

### Requirement: Install clones what the dots declares
`uze install` in a dots SHALL clone each declared repository that is
missing, and SHALL leave an existing clone as it is. A repository that
fails SHALL be reported with its reason and SHALL NOT stop the others.

#### Scenario: One repository is unreachable
- **WHEN** `front` cannot be cloned and `back` and `landing` can
- **THEN** `back` and `landing` are cloned and the report names `front` and why it failed

### Requirement: A dots is created, kept and checked by its own verbs
`uze dots init` SHALL scaffold a dots in the current directory and refuse
where an `agents.yaml` exists. `uze dots add <git>` SHALL declare and fetch
one. `uze dots pull` and `uze dots push` SHALL act on the dots only, never
on a clone. `uze dots check` SHALL report a manifest that does not read, a
declared repository that is not cloned or not ignored, a role whose
frontmatter does not read, and an overlay that is tracked.

#### Scenario: Init refuses an existing manifest
- **WHEN** `uze dots init` runs where `agents.yaml` exists
- **THEN** it exits with a usage error and writes nothing

#### Scenario: Push never touches a clone
- **WHEN** `uze dots push` runs while `back` holds unpushed commits
- **THEN** only the dots repository is pushed

#### Scenario: Check names what is out of step
- **WHEN** a role's frontmatter has an unknown key and a declared repository is not cloned
- **THEN** `uze dots check` reports both and exits non-zero

### Requirement: What a pulled dots runs needs the operator's approval
A command that arrives with a dots, such as a repository's `setup`, SHALL
NOT run until the operator has approved it, and a pull that changes one
SHALL ask again.

#### Scenario: A pull changes a setup command
- **WHEN** `uze dots pull` brings a different `setup` for `back`
- **THEN** it does not run in any new checkout until the operator approves it
