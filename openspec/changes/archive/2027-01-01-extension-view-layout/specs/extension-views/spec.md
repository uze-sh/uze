## ADDED Requirements

### Requirement: The head of a view stays while the rest scrolls
The nodes that open a view and carry `sticky=#true` SHALL stay at the top
of a surface that scrolls while what follows them scrolls under them. The
gap after them SHALL stay with them. Where everything fits, and in a slot
that never scrolls, `sticky` SHALL change nothing that is drawn.

#### Scenario: Tabs over a long list
- **WHEN** a drawer's view opens with `Tabs sticky=#true` over a `List` of 200 rows and the operator scrolls to its end
- **THEN** the tabs are on the drawer's first row, the last item is on its last row, and a click on a tab switches it

#### Scenario: Everything fits
- **WHEN** the same view has three rows in a drawer of thirty
- **THEN** its cells are those it has without `sticky`, and there is no scrollbar

#### Scenario: A sidebar section
- **WHEN** a `section` draws a view with a sticky head taller than its room
- **THEN** it folds with the count of what is left out, as it does without `sticky`

### Requirement: One scroll moves what is under the head
A surface SHALL have one scroll. With a head kept, the wheel anywhere over
the surface, the page keys and the scrollbar SHALL move only what is under
it; a page SHALL be the rows shown under the head less one, and the
scrollbar SHALL stand beside those rows alone. A row chosen with the arrows
SHALL be brought into sight under the head, never behind it.

#### Scenario: A page is what the operator could read
- **WHEN** a drawer shows a head of 2 rows and 10 rows under it, and the operator presses PageDown
- **THEN** what is under the head moves by 9 rows

#### Scenario: An arrow back up
- **WHEN** the chosen row is the first shown under the head and the operator presses Up
- **THEN** the row before it is chosen and drawn whole right under the head

#### Scenario: The wheel over the head
- **WHEN** the pointer is on the head and the wheel turns down one notch
- **THEN** what is under the head moves by one row

### Requirement: A head never takes the surface
The head SHALL be kept only while it takes no more than half of the rows a
surface has for its content and leaves at least three. Otherwise the whole
view SHALL scroll as one block, so every row stays reachable at any height.
A surface resized past that limit SHALL keep the last row shown where it
is; a head that outgrows it SHALL leave the view at its top.

#### Scenario: A short bottom drawer
- **WHEN** a drawer has 4 rows for a view with a head of 2 rows and a list of 20
- **THEN** the head scrolls away with the rest and the list's last row can be reached

#### Scenario: Room for both
- **WHEN** the same drawer is dragged to 6 rows while its last row is shown
- **THEN** the head is kept, 4 rows of the list are shown under it and the last row is still the last shown

#### Scenario: A head that outgrows its half while scrolled
- **WHEN** a drawer of 10 rows is scrolled under a head of 2 and pressing a tab of that head makes it 6 rows tall
- **THEN** the view is shown from its top, with the pressed tab in sight, and scrolls as one block

#### Scenario: An author's test at a size that keeps no head
- **WHEN** `uze agent plugin check` draws a test whose head takes more than half of its rows
- **THEN** it notes the head's rows, the test's size and the rule, and the check still passes

#### Scenario: A drawer that fits what it holds
- **WHEN** a drawer declares `size="fit"` and its view has a sticky head
- **THEN** the card is as tall as it is without `sticky`, and the head is kept once the frame cuts the card short

### Requirement: The check says where a head may stand
`sticky` SHALL be written as `#true` or `#false`, on a node at the top of a
view, or directly inside the one `Stack` that is the whole view, ahead of
every sibling that scrolls. Anywhere else, in a `template`, on a node other
than a `List` or a `Table` that `each` repeats, or with nothing after it to
scroll, the check SHALL refuse it, naming the place and what to write. A
composed answer breaking the rule SHALL be refused whole.

#### Scenario: A sticky node after what scrolls
- **WHEN** a view writes a `List` and then `Row sticky=#true`
- **THEN** the check fails at that `Row`, saying a sticky node goes before everything that scrolls

#### Scenario: A sticky node deep in a list
- **WHEN** a `Row` inside a `List` item carries `sticky=#true`
- **THEN** the check fails at its line saying only what opens the view can stay in sight

#### Scenario: A sticky node the data repeats
- **WHEN** a view opens with `Badge "{name}" each="filters" sticky=#true`
- **THEN** the check fails at that `Badge`, saying to wrap them in one `Row sticky=#true`

### Requirement: A list's items may stand apart
A `List` SHALL take `gap`, the blank rows drawn between one item and the
next and never before the first or after the last. A gap SHALL belong to no
item: it takes no hover or selection ground and answers no click, and the
arrows SHALL pass from item to item over it. Scrolling SHALL count its rows
as drawn.

#### Scenario: Items of two lines, one apart
- **WHEN** a `List gap=1` holds three items of two rows each
- **THEN** it takes eight rows, and a click on the third or the sixth does nothing

#### Scenario: A gap at the edge
- **WHEN** the arrows choose an item just below the last row shown
- **THEN** the surface scrolls until the item is shown whole, and no further to show the gap after it

### Requirement: A pointed or chosen item reads as one block
In a surface that is not a section, the ground of a pointed or chosen item
SHALL cover every row the item takes and every column of its list, blank
rows and the end of short lines included, whatever in the item the pointer
is on. A `Badge`, a `Button` and a `Box` with a ground keep their own
colour, and the item's SHALL still be seen at both edges beside them.

#### Scenario: Three lines of different lengths
- **WHEN** the pointer is on the second line of an item whose `Stack gap=1` holds two lines, the second shorter
- **THEN** all three rows are on the hover ground from the list's first column to its last, and the rows around the item are not

#### Scenario: An item cut by the surface's edge
- **WHEN** only the last row of a chosen item is on screen
- **THEN** that row alone is on the selection's ground, edge to edge

### Requirement: A table's rows may be chosen and run an action
A `Table` naming an `action` or an `id` SHALL have its rows chosen as a
`List` has: by a click anywhere on a row, or with the arrows, with Enter
doing what a click does and the action handed that row's item. Its headings
SHALL answer nothing. The arrows SHALL never leave the `List` or `Table`
they act on; a click on a row moves them there. A `Table` naming neither
SHALL take no hover, no click and no key.

#### Scenario: A click on a cell
- **WHEN** a `Table each="runs" action="open"` is drawn and the operator clicks the third row between two columns
- **THEN** `open` runs once with the third item of `runs`, and that row is chosen

#### Scenario: An action that asks first
- **WHEN** in a `view`, or in a drawer with no view of the extension open, the action declares `confirm=` and the operator presses Enter on the chosen row
- **THEN** the question is asked with that row's fields, and nothing runs until it is answered

#### Scenario: A button in a cell
- **WHEN** a cell of that table holds a `Button` with its own action and the operator presses it
- **THEN** only the button's action runs

#### Scenario: A table beside a list
- **WHEN** a view draws a `Table` naming neither property above a `List`
- **THEN** the arrows and Enter act on the `List`, as they did

### Requirement: A view that asks for nothing new is drawn as it was
A view naming no `sticky`, no `gap` on a `List`, and no `id` or `action` on
a `Table` SHALL be drawn cell for cell as before these existed, with the
same targets and the same keys.

#### Scenario: The extensions UZE ships
- **WHEN** the tests of every extension in this repository run after the change
- **THEN** every snapshot passes without being written again
