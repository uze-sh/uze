## MODIFIED Requirements

### Requirement: Removing undeclares; removing from the machine is asked for

`uze remove <plugin>` SHALL remove the plugin from the project that is
present and SHALL leave the package on the machine and in every harness,
because other projects share them.

`uze remove <plugin> -m` SHALL remove it from this machine, inspecting every
managed artifact before detaching it and refusing when any has drifted.

The system SHALL NOT infer whether another project still wants a package:
nothing on this machine records which projects declare which plugins.

#### Scenario: Removing from a project keeps the package
- **WHEN** `uze remove <plugin>` runs inside a project that declares it
- **THEN** the declaration is gone, and the package is
  still installed and still delivered to every harness

#### Scenario: Removing from the machine is refused on drift
- **WHEN** `uze remove <plugin> -m` runs and a managed artifact has drifted
- **THEN** nothing is detached or deleted, and the drift is reported

#### Scenario: Removing a plugin this project does not declare
- **WHEN** `uze remove <plugin>` runs where the plugin is installed but not
  declared here
- **THEN** nothing is removed, and the message names `-m` as the way to take
  it off this machine

### Requirement: The root verbs act on the machine, and on the project when there is one

`uze add`, `uze remove`, `uze update` and `uze status` SHALL act on this
machine. When they run inside a project they SHALL also maintain that
project's `agents.yaml`; when they do not, they SHALL do
the machine half alone. `uze <plugin>@<marketplace>` SHALL be `uze add`
without its verb.

Every one of them SHALL report which scopes it changed. A command SHALL NOT
change a scope without naming it.

#### Scenario: Using a plugin inside a project declares it
- **WHEN** `uze add <plugin>@<marketplace>` runs inside a project
- **THEN** the package is installed and delivered, the project declares it,
  and the report names both

#### Scenario: Using a plugin outside a project declares nothing
- **WHEN** `uze add <plugin>@<marketplace>` runs where there is no project
- **THEN** the package is installed and delivered, no project file is
  written anywhere, and the report says nothing was declared

#### Scenario: The shorthand is the same command
- **WHEN** `uze <plugin>@<marketplace>` runs with any of `add`'s flags
- **THEN** it does exactly what `uze add` does with them

#### Scenario: A plugin installed outside a project still works everywhere
- **WHEN** a package was installed where there was no project
- **THEN** every harness resolves it in every project, because delivery is
  user-scope and belongs to no project

### Requirement: Install reproduces the project and adds nothing

`uze install [path]` SHALL install what the project declares — the project
here, or the one whose root `path` is — and SHALL NOT take a plugin. A
plugin spec, or a path that is not a project's root, SHALL be refused with
the `uze add` it meant, and nothing SHALL be written.

#### Scenario: Install converges the project
- **WHEN** `uze install` runs in a project that declares plugins
- **THEN** each that is missing on this machine is installed and delivered, and no other project file is written

#### Scenario: A plugin handed to install is refused
- **WHEN** `uze install <plugin>@<marketplace>` runs
- **THEN** it exits with a usage error naming `uze add
  <plugin>@<marketplace>`, and no project file is written

#### Scenario: A flag of add handed to install is refused
- **WHEN** `uze install -m` or `uze install --alias <name>` runs
- **THEN** it exits with a usage error and no project file is written
