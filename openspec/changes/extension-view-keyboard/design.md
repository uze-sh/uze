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
where its button is drawn. A control is remembered by its state key and,
from the second the same place draws, by which one it is, as a list's row is
remembered by its index.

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

A toggle, a select and a field keep the keys after a click. A button has
run: an Enter typed for the agent after a click in a drawer would run it
again.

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

### D7 — A drawer's field takes letters only while it is typed into

Beside a live pane a letter is the agent's, so a field takes one only when
three things hold: the drawer holds the keys, the field was opened by a click
on it or by Enter, and it is drawn with its caret. Whatever gives the keys
back (a press outside, a ctrl or alt chord, another agent or surface in
front) ends the typing too, so no caret stands while letters go to the agent,
and keys lent again never resume it. A paste follows the letters.

## Risks / Trade-offs

- A control repeated by `each` is remembered by position: when the data
  changes order, focus stays at the position, as a chosen row does.
