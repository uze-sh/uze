## MODIFIED Requirements

### Requirement: An icon the data names never breaks a surface
A name that arrives as data, and one an installed extension's lookup table
gives, SHALL draw nothing when no icon has it, and the rest of the surface
SHALL be drawn. The inspector SHALL say which name had no icon, and the
check SHALL warn of one a fixture gives.

#### Scenario: An installed extension that passed an earlier check
- **WHEN** an extension installed before this rule has a lookup table naming `git-merge` for an `Icon`
- **THEN** it loads and draws as it did, with nothing in that icon's place, and its next `uze agent extension check` fails

#### Scenario: The author looks for the missing icon
- **WHEN** a source answers `git-merge` for `Icon "{state}"` and the author opens the inspector
- **THEN** the node says there is no icon `git-merge`
