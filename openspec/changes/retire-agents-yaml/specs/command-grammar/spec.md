## ADDED Requirements

### Requirement: A command acts on a solution, a project, or neither

From the working directory the system SHALL find the solution it belongs to, as
`dots` says, and the project: the repository root, else the nearest ancestor
holding `AGENTS.md`. A solution's own directory SHALL be no project. Either MAY
be absent, and no command SHALL treat the working directory as one for lack of
another. A nested `AGENTS.md` SHALL NOT take precedence over its repository.

#### Scenario: A checkout in a solution
- **WHEN** a command runs in a subdirectory of the clone recorded as `back` in the solution `acme`
- **THEN** the project is `back` and the solution is `acme`

#### Scenario: The solution's directory
- **WHEN** a command runs in `$UZE_HOME/dots/acme`
- **THEN** the solution is `acme`, and there is no project

#### Scenario: A nested AGENTS.md does not become the project root
- **WHEN** a repository holds `AGENTS.md` in a subdirectory
- **THEN** the project root is the repository root

#### Scenario: A plain directory is neither
- **WHEN** a command runs in a directory that is in no solution and no repository, with no `AGENTS.md` above
- **THEN** there is no project and no solution, and no file is created anywhere

#### Scenario: A worktree is a repository
- **WHEN** a command runs inside a Git worktree, where the repository marker is a file
- **THEN** the worktree's root is found as a repository root

### Requirement: The root verbs act on the machine, and on the solution when there is one
`uze add`, `uze remove`, `uze update` and `uze status` SHALL act on this
machine. In a solution `add` and `remove` SHALL also maintain its `dots.yaml`;
outside one they SHALL do the machine half alone, in a project or not. `uze
<plugin>@<marketplace>` SHALL be `uze add` without its verb.

Every one of them SHALL report which scopes it changed. A command SHALL NOT
change a scope without naming it.

#### Scenario: Using a plugin inside a solution declares it
- **WHEN** `uze add <plugin>@<marketplace>` runs inside a solution, in its directory or in one of its projects
- **THEN** the package is installed and delivered, `dots.yaml` declares it, the project has no changed file, and the report names both scopes

#### Scenario: Using a plugin outside a solution declares nothing
- **WHEN** `uze add <plugin>@<marketplace>` runs in a repository no solution declares
- **THEN** the package is installed and delivered, no file is written in the repository, and the report says nothing was declared

#### Scenario: The shorthand is the same command
- **WHEN** `uze <plugin>@<marketplace>` runs with any of `add`'s flags
- **THEN** it does exactly what `uze add` does with them

#### Scenario: A plugin installed outside a solution still works everywhere
- **WHEN** a package was installed where there was no solution
- **THEN** every harness resolves it in every project, because delivery is
  user-scope and belongs to no solution

### Requirement: Removing undeclares in the solution; removing from the machine is asked for

`uze remove <plugin>` SHALL remove the plugin from the solution it
runs in and SHALL leave the package on the machine and in every harness,
because other solutions share them.

`uze remove <plugin> -m` SHALL remove it from this machine, inspecting every
managed artifact before detaching it and refusing when any has drifted.

The system SHALL NOT infer whether another solution still wants a package.

#### Scenario: Removing from a solution keeps the package
- **WHEN** `uze remove <plugin>` runs inside a solution that declares it
- **THEN** the declaration is gone, and the package is
  still installed and still delivered to every harness

#### Scenario: Removing from the machine is refused on drift
- **WHEN** `uze remove <plugin> -m` runs and a managed artifact has drifted
- **THEN** nothing is detached or deleted, and the drift is reported

#### Scenario: Removing a plugin no solution here declares
- **WHEN** `uze remove <plugin>` runs where the plugin is installed but not
  declared here
- **THEN** nothing is removed, and the message names `-m` as the way to take
  it off this machine

### Requirement: Install brings a solution about and adds nothing

`uze install [path]` SHALL install what the solution declares and this machine
lacks, and clone its missing projects, for the solution `path` or the working
directory belongs to. It
SHALL NOT take a plugin. Outside a solution it SHALL say there is nothing
declared and name `uze dots init` and `uze add`, once it asked about an `agents.yaml` found there
(`workspace-settings`). A plugin handed to it SHALL be
refused with the `uze add` it meant.

#### Scenario: Install converges the solution
- **WHEN** `uze install` runs in a solution declaring two plugins and two projects, on a machine with none of them
- **THEN** the plugins are installed and delivered, and the projects are cloned

#### Scenario: Outside a solution
- **WHEN** `uze install` runs in a repository no solution declares, with no `agents.yaml`
- **THEN** it exits with a usage error, and writes nothing

#### Scenario: Outside a solution, with an `agents.yaml`
- **WHEN** it runs there in a terminal and the operator says yes to moving the file
- **THEN** the settings are in `config.toml`, no plugin is installed, and it exits with success

#### Scenario: A plugin handed to install is refused
- **WHEN** `uze install <plugin>@<marketplace>` runs
- **THEN** it exits with a usage error naming `uze add <plugin>@<marketplace>`, and nothing is written

#### Scenario: A flag of add handed to install is refused
- **WHEN** `uze install -m` or `uze install --alias <name>` runs
- **THEN** it exits with a usage error and nothing is written

## REMOVED Requirements

### Requirement: A directory is a project only on evidence, and may be none
**Reason**: `agents.yaml` no longer marks a project.
**Migration**: The requirement above replaces it. `uze dots init` carries a project's `agents.yaml` over.

### Requirement: The root verbs act on the machine, and on the project when there is one
**Reason**: No project declares anything any more: a solution does.
**Migration**: The requirement above replaces it. `uze dots init` carries a project's `agents.yaml` over.

### Requirement: Removing undeclares; removing from the machine is asked for
**Reason**: No project declares anything any more: a solution does.
**Migration**: The requirement above replaces it. `uze dots init` carries a project's `agents.yaml` over.

### Requirement: Install reproduces the project and adds nothing
**Reason**: No project declares anything any more: a solution does.
**Migration**: The requirement above replaces it. `uze dots init` carries a project's `agents.yaml` over.
