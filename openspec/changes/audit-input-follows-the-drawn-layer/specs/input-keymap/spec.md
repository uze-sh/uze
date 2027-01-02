## MODIFIED Requirements

### Requirement: Scope decides where an action is live, never what a chord means
Actions SHALL resolve against a stack of scopes derived from what is
currently open, innermost first. Within one mode a *mnemonic* — a chord
whose key is a character, a digit or a function key — SHALL name exactly
one action, whatever the scopes involved. A structural key (Enter, Escape,
Tab, an arrow) is contextual by nature and is exempt: its meaning is read
from the surface in front of the reader, and no one memorizes it.

#### Scenario: The innermost open surface answers first
- **WHEN** a modal surface is open and a chord bound outside it is pressed
- **THEN** the modal surface's binding wins if it has one, and the outer
  binding does not fire

#### Scenario: Modal precedence is uniform
- **WHEN** any modal surface is open
- **THEN** every binding outside it and outside the global scope behaves
  the same way — none fires, and none fires merely because it happened to
  be tested earlier than the modal's own arm

#### Scenario: Leaving and asking for help survive a sealed surface
- **WHEN** a modal surface that asks no question is open
- **THEN** the global actions — switching mode, leaving, and opening the
  index — still resolve, which is what makes sealing everything else safe

#### Scenario: A question is answered before anything else is opened
- **WHEN** a question stands and the operator asks for the index or to
  switch mode
- **THEN** neither opens and the question stands unanswered, while leaving
  still resolves

#### Scenario: The pane is the last scope and it is total
- **WHEN** a key is pressed with nothing of uze's open and no binding
  matches it
- **THEN** it reaches the pane's program unchanged

#### Scenario: A mnemonic means one thing per mode
- **WHEN** the built-in keymap is validated
- **THEN** no mnemonic in a mode resolves to two different actions, and a
  keymap that introduces such a pair is reported as a conflict rather than
  silently resolved by order

#### Scenario: A structural key stays contextual
- **WHEN** Enter opens a row on one screen and confirms a dialog on
  another
- **THEN** that is not a conflict, and nothing asks anyone to remember
  which is which

## ADDED Requirements

### Requirement: Only the layer drawn on top takes input
When several layers of the workspace client stand at once, a key, a paste or a
press SHALL be for the one drawn on top, and SHALL neither answer nor change one
under it. A layer standing where the pane is SHALL cover the pane's program for
all three. A notification is drawn over every layer and answers its own press.

#### Scenario: A card over an approval
- **WHEN** a card is drawn over the question about a project's commands and the
  operator presses a key that would choose or give an answer
- **THEN** the key is the card's, and the commands stay unapproved

#### Scenario: A question under another
- **WHEN** two questions stand and the operator answers the one on top
- **THEN** the one under it is still asked, unanswered

#### Scenario: A row beside a question
- **WHEN** a question stands and the operator right-clicks a row of the sidebar
- **THEN** no menu opens

#### Scenario: The overview over the pane
- **WHEN** the space overview is open and the operator clicks, drags or pastes
  over a blank part of it
- **THEN** the program in the pane receives nothing, and none of its text is
  selected or copied

### Requirement: A question answers only once it was on screen
A question that comes to the front SHALL answer no key, paste or press until a
frame has shown it for 300 ms, since what is pressed before that was aimed at
what was there.

#### Scenario: A key already on its way
- **WHEN** a question comes to the front and the operator presses a key within
  300 ms of its first frame
- **THEN** the question is not answered, and the same key pressed later answers it

#### Scenario: Two keys in one burst
- **WHEN** two questions stand and two keys arrive with no frame between them
- **THEN** only the one on top is answered
