## MODIFIED Requirements

### Requirement: An agent in the operator's checkout has no chip and no instruction
No work-state chip SHALL be drawn, and no declared instruction SHALL be sent, for an agent working in the space's own root: its branch is the operator's. A maestro's strip SHALL report where the solution's own repository stands and its lines changed, as a report chip, with no instruction and no delivery.

#### Scenario: A root agent with ready work
- **WHEN** an agent in the space's root has uncommitted changes and its project's settings declare `actions.on_change`
- **THEN** no chip is drawn for it and nothing is offered to send

#### Scenario: A maestro that wrote a spec
- **WHEN** a maestro is in front and the solution's repository has a file not committed
- **THEN** the strip reads uncommitted with the lines changed, and a click sends nothing
