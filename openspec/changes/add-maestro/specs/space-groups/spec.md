## ADDED Requirements

### Requirement: A solution's space offers its maestro
In a space opened on a solution, the new agent's popup SHALL offer the maestro
beside the solution's projects, asking for nothing but the harness. It SHALL be
unavailable until the solution is in place, and no other space SHALL offer one.

#### Scenario: Starting a maestro
- **WHEN** the operator chooses the maestro in the popup of a solution's space
- **THEN** it starts in the solution's directory with the harness chosen, and no directory is asked

#### Scenario: A space of no solution
- **WHEN** the operator starts a new agent in a space created by its name
- **THEN** no maestro is offered
