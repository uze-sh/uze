## Purpose

Says which workspace settings apply to a project: the ones its solution
declares, or the operator's own when it belongs to no solution.

## ADDED Requirements

### Requirement: A project in a solution takes the solution's settings
For a declared project the system SHALL apply `dots.yaml`'s `workspace` settings
and, over them, the project's own exceptions, key by key. The operator's
`config.toml` settings SHALL NOT apply to it, save those of a machine. An undeclared key
SHALL take the built-in default.

#### Scenario: An exception
- **WHEN** `workspace` declares `delivery: push` and `branch: conventional`, and `projects.back` declares `delivery: merge`
- **THEN** agents in `back` deliver by merge and name branches as conventional, and agents in `front` deliver by push

#### Scenario: A personal default
- **WHEN** `config.toml` declares `delivery = "merge"` and the solution declares `push`
- **THEN** the solution's projects deliver by push

### Requirement: What depends on the machine is the operator's alone
`slots` and `idle_days` SHALL be read from `config.toml` for every project, in a solution or
not: the project's table, then `[workspace]`. `dots.yaml` SHALL refuse them, naming
`config.toml`.

#### Scenario: A project of a solution
- **WHEN** `[workspace]` sets `slots = 3` and `back` belongs to a solution
- **THEN** `back` has at most three checkouts on this machine

#### Scenario: Declared in the solution
- **WHEN** `dots.yaml` declares `workspace.slots: 3`
- **THEN** it is reported as refused, naming `config.toml`, and the other settings apply

### Requirement: A project outside a solution takes the operator's settings
For a project in no solution the system SHALL apply `config.toml`'s
`[workspace]` settings and, over them, those under `[projects."<root>"]`, key by
key, with the vocabulary `dots.yaml` uses.

#### Scenario: A personal default and an exception
- **WHEN** `[workspace]` sets `delivery = "push"` and the table of one project sets `target = "develop"`
- **THEN** that project delivers by push to `develop`, and another project delivers by push to its own default target

#### Scenario: Nothing declared
- **WHEN** neither table exists
- **THEN** every setting is the built-in default, and launching an agent writes nothing

### Requirement: Nothing in a checkout sets anything, and a mistake stops nothing
Settings SHALL be read from the solution's or the operator's file as it is now, the
same for every checkout of a project. Nothing in an agent's checkout SHALL declare or
override one. An unknown key or a refused value SHALL be reported by the workspace,
naming the file and the key, and SHALL NOT stop a package-manager command.

#### Scenario: A file in an agent's checkout
- **WHEN** an agent writes a `dots.yaml` or an `agents.yaml` in its checkout
- **THEN** no setting changes

#### Scenario: A mistyped exception
- **WHEN** `projects.back` declares `targt: develop` and `uze install` runs
- **THEN** the install completes, and the workspace reports `targt` under `projects.back`

### Requirement: Commands wait for approval wherever they are declared
A `setup` or `gate` command SHALL run only once the operator approved the
project's effective list, whichever file each line came from. A change to that
list, by a pull, an edit or an exception, SHALL ask again.

#### Scenario: A pull changes the common setup
- **WHEN** a pull of the solution changes `workspace.setup`
- **THEN** it runs in no project that takes it until the operator approves it there

### Requirement: An `agents.yaml` in a project is named, not read
UZE SHALL take no plugin and no setting from a project's `agents.yaml`. Where it
finds one it SHALL say the file is no longer read, and name `uze dots init` and,
for a project in no solution, the workspace's offer to copy its settings to
`config.toml`. Copying SHALL need the operator's yes.

#### Scenario: A lone project
- **WHEN** the workspace opens a project in no solution whose `agents.yaml` declares `delivery: push`
- **THEN** it offers to write that under the project's table in `config.toml`, and nothing is written until the operator agrees

#### Scenario: A file that came with a clone
- **WHEN** a cloned project's `agents.yaml` declares a `setup` command and the operator accepts the offer
- **THEN** the command is written and still waits for approval
