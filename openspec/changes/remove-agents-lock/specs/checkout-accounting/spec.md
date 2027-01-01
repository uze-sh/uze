## ADDED Requirements

### Requirement: Only a leftover lock is not counted as work
Judging a checkout free or parked, the system SHALL NOT count as work an
uncommitted change confined to an `agents.lock` an earlier release generated,
which nothing reads. A checkout with only such a change SHALL be free if
nothing else holds it, and reuse SHALL discard it. Any other uncommitted change
SHALL be work. Rebase, join and delivery SHALL still require a working tree
with no uncommitted change.

#### Scenario: An earlier release rewrites the lock
- **WHEN** an earlier uze rewrites the committed `agents.lock` in an agent's checkout, nothing else changed, and the agent ends
- **THEN** nothing is shelved, the checkout is free, and the next agent placed there starts from the committed file

#### Scenario: An edit to the instruction file
- **WHEN** an agent ends with an uncommitted change to `AGENTS.md`, wherever in the file it is
- **THEN** the checkout holds work, and the change is shelved

#### Scenario: A delivery with the lock changed
- **WHEN** a delivery is asked for while the leftover lock has an uncommitted change
- **THEN** it is refused as for any uncommitted change

## REMOVED Requirements

### Requirement: Content UZE derives never parks a checkout
**Reason**: UZE derives neither a lock nor a region of `AGENTS.md` any more, so there is no pin to compare and no region to tell apart from an edit.
**Migration**: None. What an earlier release may still rewrite is the requirement above.
