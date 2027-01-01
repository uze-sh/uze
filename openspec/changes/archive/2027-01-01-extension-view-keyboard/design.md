## Context

- Focus was the key an input's state is kept under, found again in node-id
  order, so a form came before its own fields and two inputs repeated by
  `each` were one.
- The row chosen in a list has the keys until focus moves to an input, and
  takes them back when a row is chosen again. Enter presses it only in
  sight (`Sight`, `chosen_hidden`).
- A drawer holding the keys takes Esc, ↑↓, Tab, Enter and the page keys and
  leaves the rest to the agent's pane.
- Showing a surface closes what stands in the slot first. An action that
  asks puts its question to the view and then shows it, so a view already
  open was closed with its question.

## Goals / Non-Goals

**Goals:** every control a pointer can use has a way from the keyboard, one
order both ways, and no key taken from the agent's pane.

**Non-Goals:** two-dimensional navigation (`Cells`), and focus moving between
several lists.

## Decisions

### D1 — One ring of controls, in the order drawn

The binder notes each control as it places it, a form after its children,
where its button is drawn. A control is known by its node, the action it
runs, and the identity of every `each` item it stands in and of the item it
hands over: the item's `id`, or what it holds when it has none. Two that
still read the same are told apart by what they hold and then by their count,
so neither answers for the other once there are more or fewer. Its position
is never part of it: focus follows an item that moves and ends with one that
goes, and never slides to a neighbour.

A `Field` is known by where its text is kept instead: its state key, the
`id`s of the rows it stands in and the form that sends it, with what it runs
and the item it runs it on. Two rows that hold one field show one text, so
the rest of a row may change under it; the form's item may not, since what
was typed about one would be sent for another. A form's button is known the
same way, so Enter in the field and Enter on the button stop meaning that
form at once. Each item is read through at most once a build, and only when it
has no `id` or two controls share a name.

Focus stops only where the last frame drew a target. The painter notes a
control and registers its hit in one place, so a control its row has no room
for is in neither.

### D2 — Focus starts at the chosen row

With none focused, → goes to the first control at or after the chosen row
and ← to the last before it. A list of sixty rows with a button each is then
an arrow and a step, not a walk. Turning the buttons of a row into a second
axis was rejected: it needs a mode, and the hint bar cannot say it in one
line.

### D3 — Space, and Tab where there are no tabs

Space is an action of its own (`ToggleChoice`), not a second chord of
`Activate`, because a drawer borrows `Activate` and must never borrow the
space bar. Tab keeps switching `Tabs`; only a view with none gives it to
focus.

### D4 — A click focuses what it leaves different, not a button

A toggle, a select and a field keep the keys after a click. A button, a
form's included, has run: focus is on nothing after it, so an Enter neither
runs it again nor runs the control that had focus before the click.

### D5 — Previous for the built-in surfaces

Code and Review have two parts, so the one before is the other one, and
rebinding either key keeps working. Spec steps back through its subjects.
Architect has no parts and ignores both.

### D6 — A header is not in the ring

A header's button always has a key a drawer may answer, and stands in the
action index, so the ring adds no way to it that is not there. Its tabs are
the `Tabs` of D3: in the header or in the body, Tab is theirs, and the other
controls of that drawer are then a click's. The row draws the same whatever
has focus.

### D7 — Focus and typing are true of the frame, never remembered

A surface is typed into while the field the person opened is in the build,
drawn in sight with its caret, and the surface holds the keys. Focus is on a
control only while the frame has a target for it. Both are kept apart from
the state a view resumes, and every build, every frame and every event say
what still holds: what does not ends there and is erased. So a row, a
refresh, a surface opened again or keys lent again resume nothing.

- A drawer's field out of sight ends the typing and the keys go back to the
  agent. In a view and an overlay no pane is waiting, so typing there stays
  and what is typed brings the field into sight first.
- A letter and a paste ask one question, which surface takes text now
  (`WorkspaceModel::takes_text`), and the scopes a key is read in come from
  the same answer. What stands over a surface takes both or neither.
- A key that arrives after the keys moved waits for the frame that shows
  where, so Enter runs only what was drawn focused. Enter in a form's field
  is held to the same: the form in sight, as drawn, and not a tree that just
  landed.

### D8 — What was meant for something that went is for nothing else

A control that had focus and went leaves the Enter on its way with nothing
to press: it was meant for what the person saw. It does nothing, and any
other key pressed first says the person has seen it go.

Typing is longer than one key. When it ends and the person did not end it,
what they type on is for the field they were in: text, what edits it, and
Enter go nowhere until a gesture that is not text, or a second with no key.
The host holds this (`orchestrator/cut_short.rs`), not the engine, since the
surface itself may be what went and the keys would be the agent's: it
compares what took the last thing typed with what takes text now, before each
event and after event and after each frame. What is typed into is read from the surface after
every event, never guessed from the key: a chord of nothing, a function key
or a toast put away leaves the field as it was, and so the wait. Esc and does nothing else, since it
was to stop the typing, and would otherwise close the surface or interrupt
the agent. The second is counted on the clock every engine is told.

The person ended it themselves with Esc, a press elsewhere, another tab, a
key that closes what they type into, or by scrolling a drawer's field away, which the engine tells from
rows an answer put above it. What comes in front of the surface takes its own
keys.

Rejected: sending the text to the agent once the field is gone, which is
where a drawer's keys go back to. A half-typed filter would be half a prompt,
and its Enter would send it.

### D9 — A drawer shows that it is typed into on its edge

A drawer has no hint bar to name Esc on, and putting one there would take a
row from a narrow surface for as long as it is open. Its hairline is the
accent while it holds the keys, and heavy while a field of it is typed into:
a change of weight, which reads in any theme and moves no cell.

### D10 — What is drawn on top is what answers

The client's layers are one list (`front::Layer`, declared once): a frame
draws them in it and the last one standing is the front, so there is no
second order to keep. Everything follows from the front: the scopes a key is
read in and who performs it, where text goes, whether the sidebar, a drawer
or the pane answers, and the pointer.

- The pointer is resolved only among the front layer's targets, and a
  toast's. A press that misses them is that layer's own: it puts the layer
  away or does nothing, and never reaches what is under. What the button held
  when something came over it is let go of.
- Questions are ranked among themselves the same way. One under another
  waits, and is answered once it is on top.
- While a question of uze's stands nothing else opens: the index, the
  management screen, a menu, an overlay, what a toast offers. The toast stays
  for afterwards, and the refusal says nothing, as any key with no use there.
  A question that arrives over an open popup is drawn over it, and the popup
  stands as it was once the question is answered.
- A question that has just come to the front answers neither a key nor a press
  until a frame has shown it for 300 ms, the guard a composed answer already
  has over its clicks. So does what a question leaves in front as it goes: two
  keys in one burst answer one question, and a press aimed at what was there
  before answers none. What the person opened answers at once, and so does the
  workspace, where letters typed on into the agent would otherwise be lost.
- What stands in the pane, a view or the overview, covers the pane for the
  pointer as for the keys.

The action index is over the popups, since it lists the actions of the one
it was opened from. A view's own question is a layer, over the chrome beside
it and under uze's popups.

## Risks / Trade-offs

- Somebody who types on without looking up loses what they typed after the
  field went. It is the cost of it reaching nothing.

- An item with no `id` is known by all it holds, so focus ends when any of
  it changes, and the typing in a form about it. An `id` in the data keeps
  them, and the check warns of a form whose item has none.
- The row chosen in a list is still kept by its position, so Enter on it
  presses whatever row the data put there. Out of this change.
