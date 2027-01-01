## MODIFIED Requirements

### Requirement: A project declares a workspace policy only by choosing one
A `dots.yaml` the system creates SHALL declare nothing about the workspace that
the operator did not already have, and SHALL carry no workspace text at all, not
even commented. The workspace's settings live under one `workspace:` section
and a project's exceptions, which appear only after somebody chooses one,
through the workspace or by editing the file.

#### Scenario: The first install declares no policy
- **WHEN** `uze dots init acme` runs outside a project and a plugin is added
- **THEN** `dots.yaml` declares the plugin and its marketplace
- **AND** it carries no `workspace:` section and no commented workspace key

#### Scenario: A package-only project carries no workspace region
- **WHEN** plugins are installed in a solution where nobody chose a workspace setting
- **THEN** no project's `AGENTS.md` carries text about isolated checkouts, work naming or delivery

#### Scenario: Choosing a policy declares it
- **WHEN** the workspace sets a delivery behavior for every project of a solution whose `dots.yaml` has no `workspace:` section
- **THEN** `dots.yaml` gains a `workspace:` section holding that choice, and its `marketplaces:` and `projects:` are left byte for byte as they were

### Requirement: A workspace setting never fails a package-manager command
The system SHALL read `dots.yaml` for `install`, `update`, `remove`,
`status` and `inspect` without validating the `workspace:` section or a
project's exceptions. A setting that is invalid for the workspace SHALL
be reported by the workspace, and SHALL NOT stop a package-manager command.
An unknown key there SHALL NOT be rejected by the package manager for
being unknown to it.

#### Scenario: A linked path Git does not ignore
- **WHEN** `dots.yaml` declares a `workspace.link` path that a
  project does not ignore, and a person runs `uze install`
- **THEN** the install completes
- **AND** the workspace reports the path when it next reads its policy

#### Scenario: A project that is not a Git repository
- **WHEN** a person runs `uze status` in a directory that is in no Git
  repository and no solution
- **THEN** the status of this machine is reported
