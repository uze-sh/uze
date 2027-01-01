## MODIFIED Requirements

### Requirement: Uninstall never touches a project's work
Uninstall SHALL NOT change a project's files (`agents.yaml`, `.agents/`,
`AGENTS.md`), checkouts, branches or refs. It SHALL report checkouts and
shelves holding unlanded work, and SHALL remove workspace links that point
into `$UZE_HOME`.

#### Scenario: A checkout with unlanded commits
- **WHEN** a recorded checkout holds commits its target lacks
- **THEN** uninstall leaves it and names its path and commit count

#### Scenario: A context link
- **WHEN** a checkout holds a link UZE created that points into `$UZE_HOME`
- **THEN** uninstall removes the link
