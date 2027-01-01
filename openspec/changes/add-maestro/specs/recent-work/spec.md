## MODIFIED Requirements

### Requirement: Recent lists agents, never checkouts
Recent SHALL list every agent no live pane carries whose work is kept, in
every project UZE has recorded, one row per agent. A checkout SHALL NOT be
a row: the checkout an agent holds is an attribute of that agent's row,
and a checkout no agent holds SHALL NOT be listed. No row and no detail
SHALL name a checkout's directory. An agent a live pane carries, and a worker
under its maestro, SHALL NOT be listed, since the tree shows it.

#### Scenario: An agent and its checkout are one row
- **WHEN** an agent with no live pane holds a checkout with uncommitted changes
- **THEN** recent lists one row for the agent, and its checkout appears only as that row's disk figure

#### Scenario: A free slot is not listed
- **WHEN** a project has a clean slot no agent holds
- **THEN** recent lists no row for it

#### Scenario: A running agent is not listed
- **WHEN** an agent is carried by a live pane
- **THEN** it is not in recent

#### Scenario: A worker that left the tree
- **WHEN** the operator closes the row of a worker whose work is not delivered
- **THEN** recent lists it with its work, as any agent

#### Scenario: A worker of a closed solution
- **WHEN** the space of `acme` is closed with a worker's work not delivered
- **THEN** recent does not list it, and its row is there when `acme` is opened again
