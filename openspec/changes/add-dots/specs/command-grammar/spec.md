## ADDED Requirements

### Requirement: `uze dots` makes, brings and lists solutions
`uze dots` SHALL have the verbs `init`, `add`, `list` and `project add`, and no
spelling of what Git already does in a solution's directory. All SHALL be listed in
the help a person reads.

#### Scenario: Syncing a solution
- **WHEN** `uze dots pull` is invoked
- **THEN** it is not recognized, and the message says a solution is a Git repository, and names where to pull it

## MODIFIED Requirements

### Requirement: A directory is a project only on evidence, and may be none

The project root SHALL be resolved by walking up from the working directory
and taking, in this order: the nearest ancestor holding `agents.yaml`; else
the repository root; else the nearest ancestor holding `AGENTS.md`. When
none of the three is found, there SHALL be **no project**, and no command
SHALL treat the working directory as one. A nested `AGENTS.md` SHALL NOT take
precedence over a repository root. A solution's own directory SHALL be no
project: the root verbs there act on the solution, as `dots` says.

#### Scenario: A nested AGENTS.md does not become the project root
- **WHEN** a repository holds `AGENTS.md` in a subdirectory and no
  `agents.yaml` anywhere
- **THEN** the project root is the repository root

#### Scenario: A plain directory is not a project
- **WHEN** a command runs in a directory that has no `agents.yaml`, is not
  inside a repository, and has no `AGENTS.md`
- **THEN** there is no project, and no project file is created anywhere

#### Scenario: A manifest wins over the repository it sits in
- **WHEN** a repository holds `agents.yaml` in a subdirectory
- **THEN** that subdirectory is the project root

#### Scenario: A worktree is a repository
- **WHEN** a command runs inside a Git worktree, where the repository marker
  is a file rather than a directory
- **THEN** the worktree's root is found as a repository root

#### Scenario: A solution's directory
- **WHEN** `uze add flow@acme` runs in `$UZE_HOME/dots/acme`
- **THEN** `dots.yaml` declares it, and no `agents.yaml` is written there
