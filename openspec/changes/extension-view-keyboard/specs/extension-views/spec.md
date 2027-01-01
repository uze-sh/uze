## ADDED Requirements

### Requirement: A view's controls answer the keyboard
In a `view` and an `overlay`, focus SHALL stop at every `Button`, `Toggle`,
`Select`, `Field` and `Form`, in the order drawn, one per repeated row. →
SHALL move it on and ← back, around at either end, starting from the row
chosen in a list. Enter and Space SHALL do what a click on the focused
control does, once it is in sight. It SHALL be drawn focused.

#### Scenario: A button pressed without a mouse
- **WHEN** a view holds a toggle and a button, and the operator presses →, → and Enter
- **THEN** the button is drawn focused and its action runs once, as a click on it would

#### Scenario: Going back
- **WHEN** the second control has focus and the operator presses ←
- **THEN** the first has it, and ← again goes around to the last

#### Scenario: From a chosen row
- **WHEN** the operator chooses the fifth row of a list whose rows each hold a button, and presses →
- **THEN** the fifth row's button has focus

#### Scenario: Out of sight
- **WHEN** the view is scrolled until the focused button is out of sight and the operator presses Enter
- **THEN** the button is brought into sight and nothing runs

### Requirement: Tab moves over the controls of a view without tabs
Tab and Shift+Tab SHALL switch the `Tabs` of a surface that has them, and
move focus on and back over its controls where it has none. While a field
is typed into, they SHALL go to the next control and the one before.

#### Scenario: A drawer without tabs
- **WHEN** a drawer with a toggle and no `Tabs` holds the keys and the operator presses Tab and Enter
- **THEN** the toggle flips

#### Scenario: A key the agent needs
- **WHEN** the same drawer holds the keys and the operator presses Space or ←
- **THEN** the key reaches the agent's pane and the toggle stays as it was

### Requirement: A question is asked in the view already open
An action with `confirm` SHALL ask in the extension's own view wherever it
was triggered. When that view already stands in the pane, it SHALL stay and
show the question, and SHALL remain once it is answered.

#### Scenario: A drawer's row beside the open view
- **WHEN** the extension's view is open and the operator presses a drawer's row whose action has `confirm`
- **THEN** the view shows the question, and accepting it runs the action once
