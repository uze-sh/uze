## Purpose

A dots is a Git repository a team shares and the directory an agent is
opened in: it declares the repositories, rules and plugins the team works
with, so none of it has to be committed to the repositories themselves.

## ADDED Requirements

### Requirement: A dots is a project whose manifest declares the projects it groups
A dots SHALL be a project whose `agents.yaml` declares `projects:`, each entry
naming a Git repository by `git`, with an optional `ref` and `path`. A key an
entry or its policy does not know SHALL be refused, naming the entry and the
key.

#### Scenario: A repository is declared
- **WHEN** `agents.yaml` declares `projects.back` with a `git` and a `ref`
- **THEN** the dots lists `back` as one of its projects, at `back/` unless `path` says otherwise

#### Scenario: A mistyped key is an error
- **WHEN** an entry writes `delivry: push`
- **THEN** the manifest is refused and the message names `projects.back` and `delivry`

### Requirement: A dots may carry a label that names it for people
`agents.yaml` MAY declare `label:` at its top level, one to sixty printable
characters, and the client SHALL offer it as the default name of a space
created from the dots. The operator's own label for the project, which
`project-labels` keeps on this machine, SHALL win. The label SHALL NOT
identify the dots: identity stays its origin, and changing it SHALL NOT
change what is approved or cloned.

#### Scenario: A label names the space
- **WHEN** a space is created from a dots whose manifest says `label: Payments squad` and the operator has set none
- **THEN** the space is offered the name `Payments squad`

#### Scenario: The operator's label wins
- **WHEN** the operator has labelled the project on this machine
- **THEN** the operator's label is shown

#### Scenario: A label is not an identity
- **WHEN** the label changes and nothing else
- **THEN** no approval is asked again and no clone moves

### Requirement: An entry's path is a destination inside the dots
An entry's `path` SHALL be the directory its clone is made at: relative,
inside the dots, not within `.git` or `.agents`, and not overlapping another
entry's. An entry that breaks one SHALL be refused naming the entry and the
rule.

#### Scenario: A path that leaves the dots
- **WHEN** an entry sets `path: ../elsewhere`
- **THEN** it is refused, naming the entry and that the path must stay inside the dots

### Requirement: A directory in a declared clone belongs to the dots
Where the walk for a project root meets a repository whose parent
directory's manifest lists that directory in `projects:`, the root SHALL be
that manifest's, for the clone and for any checkout of it. Policy edits for
such a directory SHALL go to the dots' entry and SHALL NOT create a manifest
in the clone. A repository the manifest does not list SHALL remain a project
of its own.

#### Scenario: An agent in a clone reads the dots' policy
- **WHEN** an agent works in `back/`, which the dots declares
- **THEN** the dots' policy and `projects.back` apply to it

#### Scenario: A policy edit never lands in the clone
- **WHEN** a policy is changed for an agent working in `back/`
- **THEN** the dots' `projects.back` entry changes and `back/` gains no file

#### Scenario: An unlisted repository is its own project
- **WHEN** a repository stands inside the dots and `projects:` does not list it
- **THEN** it is a project of its own and inherits nothing

### Requirement: An entry overrides the common policy key by key
An entry's policy keys SHALL override the manifest's common policy for that
repository only, key by key; a key it omits SHALL keep the common value. A
tracked `agents.yaml` the repository itself holds SHALL win over both
inside that repository.

#### Scenario: One key is overridden
- **WHEN** the common policy sets `delivery: push` and `branch: conventional`, and `projects.back` sets only `delivery: pull-request`
- **THEN** agents in `back` deliver by pull request and name branches as conventional

#### Scenario: The repository's own tracked manifest wins
- **WHEN** `back` tracks its own `agents.yaml` declaring `delivery: push`
- **THEN** agents in `back` deliver by push, whatever the dots' entry says

### Requirement: A personal overlay is narrow and never reaches the team
`agents.local.yaml` SHALL accept only `max_spawned`, which it MAY lower and
never raise, and `harness`. It SHALL be kept out of Git, SHALL NOT enter
`agents.lock` or any approval, and `uze dots check` SHALL report one that is
tracked or that holds another key.

#### Scenario: A personal cap
- **WHEN** `agents.yaml` caps spawned agents at six and `agents.local.yaml` sets three
- **THEN** the cap in effect is three, and `git status` shows no change

#### Scenario: A key the overlay may not hold
- **WHEN** `agents.local.yaml` declares `marketplaces:`
- **THEN** `uze dots check` reports it and the plugin reaches neither the lock nor the dots

### Requirement: Clones live in the dots and are ignored by it
Each declared repository SHALL be cloned at its path in the dots. The system
SHALL keep it out of the dots' Git through lines it marks in the dots' local
exclude file, SHALL remove the lines of a dropped entry, SHALL report a
hand-edited line and leave it, and SHALL NOT commit a clone. A clone SHALL
be moved only by fast-forward, on an explicit action.

#### Scenario: A new repository is ignored
- **WHEN** a repository is added to `projects:` and cloned
- **THEN** the dots' `git status` does not list it

#### Scenario: A clone that cannot fast-forward is left alone
- **WHEN** the clone holds local commits the remote lacks
- **THEN** it is not moved and the report says why

#### Scenario: A dropped entry leaves the exclude
- **WHEN** an entry is removed from `projects:`
- **THEN** its marked exclude line is removed and its clone is left on disk

### Requirement: Install clones what the dots declares
`uze install` in a dots SHALL clone each declared repository that is
missing and SHALL leave an existing clone as it is. A repository that fails
SHALL be reported with its reason without stopping the others, and the
command SHALL exit non-zero.

#### Scenario: One repository is unreachable
- **WHEN** `front` cannot be cloned and `back` and `landing` can
- **THEN** `back` and `landing` are cloned, the report names `front` and why, and the exit is non-zero

### Requirement: A dots is made and fetched by `init` and `add`
`uze dots init` SHALL write `agents.yaml` and the exclude lines in the
current Git working tree, never `AGENTS.md`, and refuse where `agents.yaml`
exists or where there is no working tree. `uze dots add <git> [path]` SHALL
clone a dots into a new directory and record it as known on this machine.

#### Scenario: Init refuses an existing manifest
- **WHEN** `uze dots init` runs where `agents.yaml` exists
- **THEN** it exits with a usage error and writes nothing

#### Scenario: Add refuses an existing directory
- **WHEN** `uze dots add <git> acme` runs and `acme/` exists
- **THEN** it exits with a usage error and writes nothing

### Requirement: A dots is synced by `pull` and `push`
`uze dots pull` SHALL fast-forward the dots, refresh the exclude, clone new
entries and ask again for approval of a changed command. `uze dots push`
SHALL refuse while an overlay is tracked. Neither SHALL touch a clone.

#### Scenario: Push refuses a tracked overlay
- **WHEN** `agents.local.yaml` is tracked and `uze dots push` runs
- **THEN** nothing is pushed and the message says why

#### Scenario: Pull clones a new entry
- **WHEN** a pull brings an entry whose clone does not exist
- **THEN** the repository is cloned and its exclude line is written

### Requirement: A dots is checked by `check`
`uze dots check` SHALL report a manifest that does not read, a declared
repository not cloned or not ignored, and an overlay that is tracked or
holds another key, and SHALL exit non-zero when it reports any.

#### Scenario: Check names what is out of step
- **WHEN** a declared repository is not cloned and the overlay is tracked
- **THEN** `uze dots check` reports both and exits non-zero

### Requirement: What a dots runs needs the operator's approval
A command a dots declares, such as an entry's `setup`, SHALL NOT run until
the operator approves it. The approval SHALL be keyed on the dots' root and
cover the merged commands of every entry, never the overlay, and a pull that
changes one SHALL ask again.

#### Scenario: A pull changes a setup command
- **WHEN** `uze dots pull` brings a different `setup` for `back`
- **THEN** it does not run in any new checkout until the operator approves it

### Requirement: Dots operations take one lock
An operation that changes a dots, a clone, a pull, an exclude edit or a load,
SHALL hold one lock on that dots; a second SHALL wait or be refused saying
which is running.

#### Scenario: Two clients, one dots
- **WHEN** two clients start a pull on the same dots together
- **THEN** one runs and the other waits or is told it is running
