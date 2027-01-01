## ADDED Requirements

### Requirement: A project's configuration is carried into the solution it starts
`uze dots init` in a project SHALL show what it would carry from the project's
`agents.yaml` and its table in `config.toml`, the table winning where both declare
a key, and SHALL write it to `dots.yaml` on the operator's yes, which then removes the files as
a move does (`workspace-settings`). Values of the operator's own `[workspace]` SHALL be offered apart, and none carried unasked.

#### Scenario: Both files
- **WHEN** `agents.yaml` declares a plugin and `delivery: push`, and the project's table declares `target = "develop"`
- **THEN** `dots.yaml` declares the three once the operator agrees, and then `agents.yaml` is removed and nothing is committed

#### Scenario: A personal default
- **WHEN** `config.toml`'s `[workspace]` declares `delivery = "merge"` and nothing else does
- **THEN** the operator is asked whether the solution should declare it, and it is left out on a no

### Requirement: Starting a solution in a project says where its agents will work
`uze dots init` in a project SHALL say that agents there will start in a checkout of their
own. It SHALL carry no `worktree`, `slots` or `idle_days` into `dots.yaml`: it SHALL say the
first no longer applies, and SHALL offer the other two to the operator's `config.toml`.

#### Scenario: Nothing declared
- **WHEN** `uze dots init acme` runs in a project that declares no `worktree`
- **THEN** the report says its agents start in a checkout of their own

#### Scenario: What is a machine's
- **WHEN** the project's `agents.yaml` declares `worktree: manual` and `slots: 3`
- **THEN** neither is in `dots.yaml`, the report says so of the first, and `slots` is written to the project's table only on a yes

### Requirement: Nothing of UZE's is written into a project
UZE SHALL create, change or stage no file that Git would list in a project's
repository. It SHALL remove one an earlier release left there only on the operator's yes
(`workspace-settings`).

#### Scenario: A solution in daily use
- **WHEN** a solution is installed, a plugin with rules is added, and an agent is launched and ends in `back`
- **THEN** `git status` in `back` lists nothing UZE wrote

#### Scenario: Files from before
- **WHEN** `back` holds an `agents.yaml` and copied rules an earlier release wrote, and nobody said yes
- **THEN** they keep their bytes, and `uze status` names them as no longer read or kept up

## MODIFIED Requirements

### Requirement: `dots.yaml` has a closed set of sections
`dots.yaml` MAY declare `marketplaces`, `projects` and `workspace`, and a project
MAY hold exceptions to the `workspace` settings beside its remote. A section it does
not define, or a key written twice, SHALL be refused, naming it. UZE SHALL edit the
file in place, keeping its comments, SHALL write no resolved revision into it, and
SHALL commit nothing.

#### Scenario: A mistyped section
- **WHEN** `dots.yaml` declares `project:`
- **THEN** it is refused, naming `project`

#### Scenario: A comment survives
- **WHEN** `uze add flow@acme` runs in a solution's directory whose `dots.yaml` has comments
- **THEN** `flow` is listed under `acme`, every comment is where it was, and the change is not committed
