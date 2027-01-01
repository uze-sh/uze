## MODIFIED Requirements

### Requirement: A lock an earlier release left is named and kept
Where a project's main working tree holds an `agents.lock` UZE generated, `uze
install` and `uze status` SHALL name it as no longer read. UZE SHALL NOT change it, and SHALL
remove it only with the project's `agents.yaml`, on the operator's yes (`workspace-settings`).
Alone, it SHALL raise no question.

#### Scenario: A project that still holds one
- **WHEN** `uze install` runs in a project whose tree holds a generated `agents.lock` and no `agents.yaml`
- **THEN** the file keeps its bytes, and the report says it is no longer read and can be deleted

#### Scenario: An isolated checkout
- **WHEN** `uze install` runs in an agent's own checkout that holds one
- **THEN** the file is unchanged, and nothing is said of it

## REMOVED Requirements

### Requirement: Rule copies are compared with the installed plugin
**Reason**: UZE copies no rule any more: they are read from the installed plugin (`solution-rules`).
**Migration**: Copies a project committed stay its own and go on being handed over.
