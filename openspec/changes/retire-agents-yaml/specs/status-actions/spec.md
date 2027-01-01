## MODIFIED Requirements

### Requirement: A project declares one instruction per state
A project's settings (`workspace-settings`) MAY declare `actions`: one plain-text instruction per state, keyed `on_change` (uncommitted), `on_publish` (published), `on_conflict` (conflicted) and `on_fail` (failed). Ready, in review and delivered take none, since the next step from each is the delivery, a reviewer or nobody. An unknown key or an empty instruction SHALL be reported and left out, and SHALL NOT stop the rest of the declaration from being read.

#### Scenario: A declared instruction makes its state clickable
- **WHEN** the settings declare `actions.on_publish` and the selected agent's work is published
- **THEN** the chip is drawn as an action

#### Scenario: An unknown state is reported, not fatal
- **WHEN** `actions` names a key outside that set
- **THEN** the project's agents are still read and placed, the other declared states still work, and the unknown one is reported once

#### Scenario: Work in flight takes no instruction
- **WHEN** a delivery is running for the selected agent
- **THEN** the chip shows it in flight and is not clickable, whatever `actions` declares
