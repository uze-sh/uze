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
neighbour, and an Enter with no other key since SHALL do nothing. Pressing a
button with the pointer SHALL leave no control focused.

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
click on a field, a key on the focused one, or Tab from a field typed into to
the next SHALL start it. A field SHALL be the same one while its key, its
row's `id`, its form's action and its form's item are.

#### Scenario: A refresh takes the field and brings it back
- **WHEN** a drawer's field is typed into, one answer removes it and the next brings it back, and the operator types a letter
- **THEN** the field stays as it was and nothing else hears the letter

#### Scenario: A refresh that changes the row
- **WHEN** a field repeated by a row without an `id` is typed into and an answer changes another field of that row
- **THEN** the next letter goes into the same field

#### Scenario: A form about another item
- **WHEN** a field of a form that sends an item is typed into, an answer puts another item in its place, and the operator presses Enter
- **THEN** the action runs on neither item, and the field is no longer typed into

#### Scenario: Opened again
- **WHEN** an overlay is closed while typed into and opened again
- **THEN** none of its fields is typed into

### Requirement: What was typed for a field that went is for nothing else
When typing ends with no gesture of the person's, as when an answer, a
resize or another compile takes the field or changes what its form sends, text
and Enter SHALL reach nothing: no action, no chosen row, no agent. That SHALL
last until a gesture that is not text, of which Esc SHALL do nothing more, or
one second with no key. Typing the person ended SHALL hold nothing back.

#### Scenario: A letter that is an action's key
- **WHEN** a view's field is typed into, an answer removes it, and the operator types a letter that is the key of one of the view's actions
- **THEN** the action does not run, and after an arrow the same letter runs it

#### Scenario: Enter beside the agent
- **WHEN** a drawer's field is typed into, an answer removes it, and the operator presses Enter
- **THEN** the agent's pane receives nothing

#### Scenario: Scrolled away by the person
- **WHEN** the operator scrolls a drawer's field out of sight and types a letter
- **THEN** the letter reaches the agent's pane

### Requirement: A gesture is for what is drawn on top
When several things stand in front of the operator, a key or a press SHALL be
for the one drawn on top, and a press that misses its controls SHALL reach
nothing under it. While a question of uze's stands, nothing else SHALL open,
and another under it SHALL wait for it. A question SHALL answer nothing until
it was on screen for a moment.

#### Scenario: A question that has just come
- **WHEN** a question comes under the pointer or the keys and the operator presses before it was on screen for 300 ms
- **THEN** it is not answered, nor is anything under it, and the same press after that answers it

#### Scenario: A question over an open menu
- **WHEN** a question comes while a menu is open and the operator presses Esc
- **THEN** the question is put away and the menu is still open

#### Scenario: A card over a control
- **WHEN** something of uze's stands over an overlay's button and the operator presses where the button is
- **THEN** the button's action does not run

### Requirement: Enter in a form's field sends the form on screen
Enter in a field of a form SHALL send it only while the form's button is in
sight as the last frame drew it. Out of sight, Enter SHALL only bring it into
sight with focus on it. On a tree that just landed, Enter SHALL do nothing
and leave the typing as it is.

#### Scenario: The button under the edge
- **WHEN** a form's field is typed into with its button out of sight, and the operator presses Enter twice
- **THEN** the first brings the button into sight and the second sends the form once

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
