## MODIFIED Requirements

### Requirement: Disk by tier
The disk table SHALL have a row for the checkouts UZE made for agents and subagents in every project it keeps records for, one per tier of UZE's home (packages, records, generated, cache, settings), then a total. A primary checkout, one a person made and a harness's own are not UZE's and SHALL NOT be counted; a checkout nested in one of UZE's SHALL NOT be counted with it; a project whose directory is gone SHALL be skipped.

#### Scenario: Someone else's checkout
- **WHEN** a person added a worktree by hand beside an agent's slot
- **THEN** only the slot is in the checkouts row

#### Scenario: A harness's checkout inside a slot
- **WHEN** a harness keeps a worktree of its own inside an agent's slot
- **THEN** its bytes are not in the checkouts row

#### Scenario: A broken declaration
- **WHEN** the `dots.yaml` of a project's solution does not parse
- **THEN** its agents' checkouts are still measured
