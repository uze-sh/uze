## MODIFIED Requirements

### Requirement: A project's label is the operator's, kept on this machine
A project's label SHALL be kept in the operator's `config.toml`, under the
project's root (its nearest `marketplace.json`, else its Git repository,
else the directory itself), and SHALL NOT be written into
the project. Every checkout of one project SHALL share its label. A label
written into the file by hand SHALL read as one set from the workspace.

#### Scenario: Two agents in their own checkouts
- **WHEN** the operator labels a project while two of its agents work in checkouts of their own
- **THEN** both agents' rows name the project by the new label

#### Scenario: Nothing reaches the project
- **WHEN** the operator labels a project
- **THEN** the project's working tree and its solution's `dots.yaml` are unchanged

#### Scenario: A label written by hand
- **WHEN** the operator writes a label for a project into `config.toml` and opens the workspace
- **THEN** the project's agents' rows name it by that label

#### Scenario: A directory outside Git
- **WHEN** the operator labels the project of an agent working in a directory that is no Git repository
- **THEN** the label is kept under that directory and its rows name it by the label

#### Scenario: Forgetting work keeps the label
- **WHEN** the operator forgets, in recent, the last work of a labelled project
- **THEN** the project's label is still in `config.toml`
