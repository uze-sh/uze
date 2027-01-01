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

### Requirement: Focus belongs to what is drawn
Focus SHALL stop only at a control the frame has a click target for. A
repeated control SHALL be known by its row's item, never by its position.
When the control or its item goes, focus SHALL end and never move to a
neighbour, and the next Enter SHALL do nothing. Pressing a button with the
pointer SHALL leave no control focused.

#### Scenario: A row that no longer offers it
- **WHEN** Enter runs a row's focused button, the answer takes that button away, and the operator presses Enter again
- **THEN** nothing runs, and no other row's button has focus

#### Scenario: A row that moved
- **WHEN** a row's button has focus and the source answers with another row before it
- **THEN** the same row's button has focus

#### Scenario: No room for it
- **WHEN** a drawer is too narrow for the second button of a row and the operator presses Tab
- **THEN** focus passes over that button

#### Scenario: A click after Tab
- **WHEN** one button has focus, the operator clicks another and presses Enter
- **THEN** only the clicked button's action ran, once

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

### Requirement: A header keeps its own keys
`Tabs` in a drawer's header SHALL be the surface's tabs, which Tab and
Shift+Tab switch. A `Button` in a header SHALL answer its action's key and
a click, and focus SHALL never stop at it. Focus SHALL change nothing in the
header's row.

#### Scenario: A button over the controls
- **WHEN** a drawer has a header with a button and no tabs, holds the keys, and the operator presses Tab and Enter
- **THEN** the first control under the header answers and the button's action does not run

### Requirement: A field takes what is typed wherever it stands
While a `Field` of a view, an overlay or a drawer is typed into, letters,
Space and the first line of a paste SHALL go into it. Esc SHALL end the
typing and leave the surface open, which a hint bar SHALL say. A drawer SHALL
show on its edge that it is typed into. A paste SHALL go wherever a letter
would.

#### Scenario: An overlay's field
- **WHEN** the operator clicks a field of an overlay and types
- **THEN** the field holds what was typed, and Esc ends the typing with the overlay still open

#### Scenario: Something over it
- **WHEN** the action index stands over an overlay whose field is typed into and the operator pastes
- **THEN** the paste goes to the index and the field stays as it was

#### Scenario: A field scrolled away in a view
- **WHEN** the field typed into is scrolled out of sight and the operator types a letter
- **THEN** the field is brought into sight with the letter in it

### Requirement: Typing ends with its field
Typing SHALL end when its field leaves the view, its surface closes or loses
the keys, and in a drawer when the field goes out of sight. Nothing that
comes back later SHALL resume it: the field, the surface or the keys. Only a
click on a field or a key on the focused one SHALL start it.

#### Scenario: A refresh takes the field and brings it back
- **WHEN** a drawer's field is typed into, one answer removes it and the next brings it back, and the operator types a letter
- **THEN** the letter reaches the agent's pane and the field stays as it was

#### Scenario: Opened again
- **WHEN** an overlay is closed while typed into and opened again
- **THEN** none of its fields is typed into

### Requirement: A drawer's field takes nothing meant for the agent
A drawer SHALL take a letter only while it holds the keys and one of its
fields, opened by a click on it or by Enter, is typed into. Whatever gives
the keys back SHALL end the typing.

#### Scenario: A field with focus
- **WHEN** Tab brought focus to a drawer's field and the operator types a letter
- **THEN** the letter reaches the agent's pane

#### Scenario: The agent's chord
- **WHEN** a drawer's field is typed into and the operator presses Ctrl+C and then a letter
- **THEN** both reach the agent's pane and the field is no longer typed into
