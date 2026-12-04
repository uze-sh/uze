## MODIFIED Requirements

### Requirement: A new agent is chosen beside the `new` it was asked from
The popup SHALL be anchored beside the `new` of the space it was asked
from, floating over the pane, and nothing in the sidebar SHALL move while
it is open. In the focused layout, it SHALL be anchored beside the top
strip's control for the space and agent instead. Its listing SHALL keep the height it opened
with, up to nine rows, scrolling inside it. Its foot SHALL name its keys,
each one a target that does what the key does.

#### Scenario: The popup opens beside `new`
- **WHEN** the operator presses `new` on a space
- **THEN** the popup opens beside that `new`, over the pane, and every row of the sidebar stays where it was

#### Scenario: The foot names the keys
- **WHEN** the popup is open with a harness set up
- **THEN** its foot reads `enter new · ←→ harness`, with `esc close` against its end, and a click on `new` starts the agent

#### Scenario: Asked in the focused layout
- **WHEN** the workspace is in the focused layout and a new agent is asked for
- **THEN** the popup opens beside the strip's control, not at the screen's corner
