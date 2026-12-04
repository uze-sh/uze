## MODIFIED Requirements

### Requirement: Recent is a mode of the sidebar
The workspace sidebar SHALL have two modes, the tree and recent, and SHALL
show one of them at a time. The tree SHALL be the mode the client starts
in. Recent SHALL be entered from the sidebar header or by its key, and
left by its key, by escape, by a click outside it, or by resuming an
agent. In the focused layout, entering recent SHALL open the menu of
agents showing it, and leaving recent SHALL close a menu that recent
opened. Leaving recent and
entering it again SHALL return to the row that was selected, while that
row is still listed. No other surface SHALL list kept work.

#### Scenario: Opening recent replaces the tree
- **WHEN** the operator opens recent
- **THEN** the sidebar lists recent work and the tree is not drawn until recent is left

#### Scenario: The selection survives leaving
- **WHEN** the operator selects a row in recent, leaves recent and opens it again
- **THEN** the same row is selected

#### Scenario: Recent in the focused layout
- **WHEN** the workspace is in the focused layout and the operator opens recent by its key
- **THEN** the menu of agents opens showing recent, and leaving recent closes it
