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
UZE SHALL take no plugin and no setting from a project's `agents.yaml`. Where a main working
tree holds one, `uze status` SHALL say it is no longer read, and name `uze install` there as the
way to move it and `uze dots init` as the way to share it.

#### Scenario: Not moved yet
- **WHEN** a project in no solution has an `agents.yaml` declaring `delivery: push` and nobody moved it
- **THEN** its agents take the built-in delivery, and `uze status` names the file and how to move it

### Requirement: Moving an `agents.yaml` is one question
When the workspace first opens a project with an `agents.yaml`, or `uze install` runs there in a
terminal, UZE SHALL ask once whether to move its settings to the project's table in `config.toml`
and remove the files. The answers SHALL be to move or not now. After not now the workspace SHALL
NOT ask again for that project, and `uze install` SHALL. The question SHALL say that nothing is
committed, and that colleagues on an earlier release lose the file once it is.

#### Scenario: Not now
- **WHEN** the operator answers not now and opens the project again
- **THEN** nothing is asked, no file changed, and `uze status` names the file and `uze install`

#### Scenario: Asked for again
- **WHEN** `uze install` runs in that project in a terminal
- **THEN** the question is asked

### Requirement: A move writes first, removes after and commits nothing
On a yes UZE SHALL write `config.toml`, where a key the project's table already has wins, and only
then remove from the main working tree `agents.yaml`, a generated `agents.lock`, and each rule
copy whose bytes are the installed plugin's. If a file does not parse or the write fails, nothing
SHALL be removed. UZE SHALL stage and commit nothing.

#### Scenario: A lone project
- **WHEN** `agents.yaml` declares `delivery: push` and `target: main`, the table has `target = "develop"`, and the operator says yes
- **THEN** the table has `delivery = "push"` and `target = "develop"`, and `git status` lists the files as deleted and not staged

#### Scenario: The write fails
- **WHEN** `config.toml` does not parse
- **THEN** both files and every copy keep their bytes, and the reason is said

#### Scenario: A copy that differs
- **WHEN** a rule copy differs from the installed plugin's, or its plugin is not installed
- **THEN** it stays, is named, and is still handed over as the project's own

#### Scenario: A command from a clone
- **WHEN** a cloned project's `agents.yaml` declares a `setup` command nobody approved and the operator says yes
- **THEN** the command is written and still waits for approval

### Requirement: What a move leaves out is named before the answer
The question SHALL name each key with no place in `config.toml`, each declared plugin this machine
lacks, each plugin whose rules will stop reaching the project, with `uze add`, and each file Git
could not give back. A move SHALL install and remove no plugin.

#### Scenario: A plugin not installed
- **WHEN** `agents.yaml` declares `flow@acme` and this machine lacks it
- **THEN** the question names `uze add flow@acme`, and a yes does not install it

#### Scenario: A file not committed
- **WHEN** `agents.yaml` has uncommitted changes
- **THEN** the question says Git cannot give them back

### Requirement: In a solution's project a move carries only what is the machine's
For a declared project the question SHALL say that the solution's settings apply. A yes SHALL move
only `slots` and `idle_days` to `config.toml` and SHALL NOT change `dots.yaml`. Each other setting
that differs from the solution's, and each plugin it does not declare, SHALL be named as not
carried.

#### Scenario: A project that entered a solution
- **WHEN** `back`'s `agents.yaml` declares `slots: 3` and `delivery: merge`, its solution declares `push`, and the operator says yes
- **THEN** `slots` is in `back`'s table, `delivery: merge` was named as not carried, `dots.yaml` is unchanged, and the files are removed

### Requirement: Only a person at a terminal moves an `agents.yaml`
Without a terminal, for an agent UZE launched, or in an agent's checkout, UZE SHALL NOT ask, move
or remove anything. No flag SHALL stand for the answer.

#### Scenario: An agent runs install
- **WHEN** an agent UZE launched runs `uze install` in a project with an `agents.yaml`
- **THEN** the report names the file, and no file changes

#### Scenario: A pipeline
- **WHEN** `uze install` runs there without a terminal
- **THEN** nothing is asked and no file changes
