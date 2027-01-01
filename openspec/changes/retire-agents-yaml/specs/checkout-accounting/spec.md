## MODIFIED Requirements

### Requirement: The idle age is the only thing a project declares about the pool
A project MAY declare the age as `idle_days` in its settings; it
SHALL NOT be able to declare a number of checkouts to keep.

#### Scenario: A declared age replaces the default
- **WHEN** a project declares `idle_days: 7` and a free checkout has gone unused for five days
- **THEN** its directory is kept

#### Scenario: A manifest still declaring a spare count
- **WHEN** a project's settings declare `spare`
- **THEN** the operator is told the settings declare an unknown key named `spare`, as for any other unknown key, and it changes nothing
