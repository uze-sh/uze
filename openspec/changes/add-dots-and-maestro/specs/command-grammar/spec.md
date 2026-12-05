## ADDED Requirements

### Requirement: `uze dots` is the verb family of the shared repository
`uze dots` SHALL have the verbs `init`, `add`, `pull`, `push` and `check`.
`init` and `add` SHALL run where there is no dots yet; the others SHALL act
on the dots of the current project and, outside one, SHALL be refused
saying the project is not a dots. `pull` and `push` SHALL each do what the
Git verb of that name does and the extra their requirement states, never a
second spelling of it. `uze dots add` SHALL be refused in a directory that
is already a project.

#### Scenario: A verb outside a dots
- **WHEN** `uze dots pull` runs in a project that declares no `projects:`
- **THEN** it exits with a usage error saying the project is not a dots, and writes nothing

#### Scenario: Add in a project
- **WHEN** `uze dots add <git>` runs in a directory that already holds an `agents.yaml`
- **THEN** it exits with a usage error and writes nothing

## MODIFIED Requirements

### Requirement: The agent grammar speaks of work

`uze agent work` SHALL be about the calling agent's own work and speak
upward to whoever started it: `name <type>/<subject>`, unchanged, and `done
"<summary>"`. `uze agent team` SHALL be about the agents the caller started
and speak downward: `add`, `list`, `show` and `merge`. `uze agent work
split|join|list` and `uze agent task` SHALL NOT be recognized, no alias SHALL
be kept, and the message SHALL name the verb that replaced each. The agent's
launch instructions SHALL carry the new spellings.

#### Scenario: An agent names its work with the new spelling
- **WHEN** an agent runs `uze agent work name feat/plugin-authoring`
- **THEN** the work is named, the branch renamed, and the answer is identical to what `task name` returned: only the noun changed

#### Scenario: The checkout verbs moved under team
- **WHEN** `uze agent work split parser` is invoked
- **THEN** it is not recognized, and the message names `uze agent team add --here`

#### Scenario: The old spelling is gone without an alias
- **WHEN** `uze agent task name …` is invoked
- **THEN** it is not recognized, and the message names `uze agent work`

### Requirement: A directory is a project only on evidence, and may be none

The project root SHALL be resolved by walking up from the working directory
and taking, in this order: the nearest ancestor holding `agents.yaml`; else
the repository root; else the nearest ancestor holding `AGENTS.md`. A
repository root SHALL end the walk, except where the parent directory's
manifest lists that directory under `projects:`, in which case the root is that
manifest's. When none of the three is found, there SHALL be **no project**,
and no command SHALL treat the working directory as one.

`AGENTS.md` SHALL NOT take precedence over a repository root: UZE writes
it, so it shows that something ran there, not that a project begins there.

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

#### Scenario: A declared clone is a member of its dots
- **WHEN** a command runs in `back/` and the parent's `agents.yaml` lists `back` under `projects:`
- **THEN** the project root is the dots

#### Scenario: A repository the parent does not list
- **WHEN** a command runs in a repository whose parent directory holds an `agents.yaml` that does not list it
- **THEN** the project root is that repository

### Requirement: Install reproduces the project and adds nothing

`uze install [path]` SHALL install what the project declares — the project
here, or the one whose root `path` is — and SHALL NOT take a plugin. Where
the project declares `projects:`, it SHALL also clone each repository that is
missing. A plugin spec, or a path that is not a project's root, SHALL be
refused with the `uze add` it meant, and nothing SHALL be written.

#### Scenario: Install converges the project
- **WHEN** `uze install` runs in a project that declares plugins
- **THEN** `agents.lock` records them and each is installed and delivered

#### Scenario: Install clones the declared repositories
- **WHEN** `uze install` runs in a dots whose `projects:` names `back` and `back/` does not exist
- **THEN** `back` is cloned, and a clone that already exists is left as it is

#### Scenario: A plugin handed to install is refused
- **WHEN** `uze install <plugin>@<marketplace>` runs
- **THEN** it exits with a usage error naming `uze add
  <plugin>@<marketplace>`, and no project file is written

#### Scenario: A flag of add handed to install is refused
- **WHEN** `uze install -m` or `uze install --alias <name>` runs
- **THEN** it exits with a usage error and no project file is written
