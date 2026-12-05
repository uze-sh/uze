## ADDED Requirements

### Requirement: `uze dots` is the verb family of the shared repository
`uze dots` SHALL have the verbs `init`, `add`, `pull`, `push` and `check`,
each with one meaning, and SHALL act on the dots in the current project.
Outside a dots each SHALL be refused with what it needs, and none SHALL
create a project file as a side effect except `init` and `add`.

#### Scenario: A verb outside a dots
- **WHEN** `uze dots pull` runs in a project that declares no `repos:`
- **THEN** it exits with a usage error saying the project is not a dots, and writes nothing

## MODIFIED Requirements

### Requirement: Install reproduces the project and adds nothing

`uze install [path]` SHALL install what the project declares — the project
here, or the one whose root `path` is — and SHALL NOT take a plugin. Where
the project declares `repos:`, it SHALL also clone each repository that is
missing. A plugin spec, or a path that is not a project's root, SHALL be
refused with the `uze add` it meant, and nothing SHALL be written.

#### Scenario: Install converges the project
- **WHEN** `uze install` runs in a project that declares plugins
- **THEN** `agents.lock` records them and each is installed and delivered

#### Scenario: Install clones the declared repositories
- **WHEN** `uze install` runs in a dots whose `repos:` names `back` and `back/` does not exist
- **THEN** `back` is cloned, and a clone that already exists is left as it is

#### Scenario: A plugin handed to install is refused
- **WHEN** `uze install <plugin>@<marketplace>` runs
- **THEN** it exits with a usage error naming `uze add
  <plugin>@<marketplace>`, and no project file is written

#### Scenario: A flag of add handed to install is refused
- **WHEN** `uze install -m` or `uze install --alias <name>` runs
- **THEN** it exits with a usage error and no project file is written
