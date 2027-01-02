# extension-views Specification

## Purpose

Lets a plugin declare an extension's surfaces and views in KDL and see them
drawn by the workspace from fixture data, with UI state the host holds,
reload on save for authors, and a clear account of why a surface looks as
it does, while running no code the plugin ships.

## Requirements

### Requirement: An extension is declared in a KDL manifest inside its plugin
A plugin MAY carry extensions under `extensions/<id>/`, each with an
`extension.kdl` declaring `protocol`, `id`, `name`, `description`, its
`surface`s and its `source`s. The manifest SHALL carry no logic, SHALL be
KDL v2, and SHALL be refused, with the rest of the plugin installed, when
its protocol is unknown or its id is reserved.

#### Scenario: A newer protocol is named, not guessed
- **WHEN** a manifest declares `protocol 2` to a build that knows only `1`
- **THEN** the extension is refused with a message naming both versions, and the rest of the plugin installs

#### Scenario: A built-in id is reserved
- **WHEN** a manifest declares `id "code"`
- **THEN** the check fails saying `code` is reserved by a built-in extension

### Requirement: A view is a KDL v2 file of catalog nodes
A surface's view SHALL be a KDL v2 file whose nodes are catalog nodes in
PascalCase with only the properties each accepts. Unknown nodes,
properties and arguments, repeated properties, type annotations and the
wrong case SHALL be refused with file, line, column and a suggestion, and a
KDL v1 spelling SHALL get its v2 form.

#### Scenario: A catalog node in the wrong case is named
- **WHEN** a view writes `stack { … }`
- **THEN** the check fails at that line saying catalog nodes are PascalCase and suggests `Stack`

#### Scenario: A brace pasted from JSX is caught
- **WHEN** a view writes `Text {id}`
- **THEN** the check fails at that line and column saying `Text` takes a string, and suggests `Text "{id}"`

#### Scenario: A repeated property is refused
- **WHEN** a view writes `Button "Go" action="a" action="b"`
- **THEN** the check fails naming the repeated property, rather than keeping either value

#### Scenario: A v1 spelling gets a v2 hint
- **WHEN** a view writes `Toggle id="x" on=true`
- **THEN** the check fails saying KDL v2 writes booleans as `#true`

### Requirement: Parsing is bounded and outside the drawing path
A manifest or view SHALL be parsed only at check, install, enable and a
linked extension's reload, after a size cap and a nesting scan, under a time
limit, never on the thread that draws. The workspace client SHALL draw from
compiled, validated views and SHALL NOT parse KDL.

#### Scenario: A nesting bomb is refused before parsing
- **WHEN** a view nests 400 blocks in 2 KB
- **THEN** it is refused for exceeding the nesting limit, and no parser runs on it

#### Scenario: A slow document is cut off
- **WHEN** a malformed view would take the parser longer than its time limit
- **THEN** the view is refused naming the limit, and the workspace keeps working

### Requirement: Surfaces occupy a view, a sidebar section or a drawer
A surface SHALL declare the slot `view` (full frame), `section` (collapsible
sidebar block) or `drawer` (docked right of the agent area, opened by a
gesture, covering no pane cell). The host SHALL own the geometry, fold a
section that does not fit, and head a `view` and a `drawer` by a header row
no body can cover, holding the surface's title unless its view's `header`
replaces or hides it (see `extension-surface-regions`). Other slots SHALL be
refused as not supported by this version.

#### Scenario: A section joins the sidebar
- **WHEN** an enabled extension declares a `section` surface
- **THEN** the sidebar shows it as a collapsible block titled by the extension, drawn from its view

#### Scenario: A full-frame surface is attributed
- **WHEN** an extension's `view` is open
- **THEN** a row holding the title its manifest gives it is drawn by the host and no part of the view covers it

#### Scenario: The pane narrows while a drawer is open
- **WHEN** the operator opens an extension's `drawer` from its button or key
- **THEN** the agent's pane, and its terminal, narrow by the drawer's column, and return to their width when it closes

#### Scenario: A drawer stays open while the operator types
- **WHEN** a `drawer` is open and the operator types into the agent's pane
- **THEN** the keystrokes reach the agent and the drawer stays open beside it

### Requirement: Views are drawn from the catalog in the active theme
A view SHALL be built only from catalog nodes: `Stack`, `Row`, `Text`,
`Badge`, `Marks`/`Mark`, `Pips`, `Progress`/`Segment`, `List`, `Table`,
`Tabs`/`Tab`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`. Colour SHALL
be named only as a semantic role, and the host SHALL animate `Activity` and
tick `Elapsed` without rebuilding the view.

#### Scenario: A progress bar is segmented
- **WHEN** a `Progress` holds six `Segment`s, each with a weight, a ratio and a role
- **THEN** the bar has one segment per entry, widths proportional to the weights, each filled to its ratio in its role's colour

#### Scenario: A colour value is refused
- **WHEN** a view writes `role="#ff0000"`
- **THEN** the check fails listing the roles a value may name

### Requirement: Views bind data by fixed rules, with no expressions
A view SHALL reference data only as `{field}`, `{a.b}`, `{.}`, `{^.field}`
and the scopes `ui.` and `context.`; repeat with `each` over one list field,
nested at most twice; include with `when`/`unless` (presence) or
`show`/`show-any` (a UI value equal to a declared literal). A lone reference
SHALL keep its JSON type; identity properties SHALL be literals.

#### Scenario: A lone reference keeps its type
- **WHEN** a `Segment` writes `weight="{plans}"` and `plans` is the number 19
- **THEN** the weight is the number 19, while `"{plans} planos"` is the string `19 planos`

#### Scenario: Presence is the only test
- **WHEN** a node has `when="next"` and the data's `next` is absent, null, false, empty or zero
- **THEN** the node is not drawn

#### Scenario: Identity is never interpolated
- **WHEN** a view writes `Button "Go" action="{kind}"`
- **THEN** the check fails saying `action` must be a literal

#### Scenario: Expansion is bounded
- **WHEN** nested `each` over a fixture would produce more nodes than the node cap
- **THEN** the view is drawn up to the cap with a notice saying it was folded

### Requirement: Templates and lookup tables are declared in the view
A view MAY declare `template`s used with `use`, resolved against the current
item, with no parameters and no cycle; and `lookup` tables mapping a value
to a role or a label, optionally per locale, used as `{table:field}` or, for
a literal key, `{table::key}`. A value
missing from a table SHALL draw the table's default.

#### Scenario: A template cannot use itself
- **WHEN** template `a` uses `b` and `b` uses `a`
- **THEN** the check fails naming the cycle

#### Scenario: A state becomes a role without code
- **WHEN** a view declares `lookup "tone" { partial "warning"; }` and binds `role="{tone:e}"` to an item whose `e` is `partial`
- **THEN** the item is drawn in the `warning` role

#### Scenario: Labels follow the operator's locale
- **WHEN** a view declares the table `t` for locales `pt` and `en` and the operator's locale is `pt`
- **THEN** `"{t::next}"` draws the `pt` label

### Requirement: UI state declared in a view is held by the host
A `Tabs`, `Toggle` or `List` selection with an `id` SHALL keep its value in
the host as `ui.<id>`, change what `show` draws without running anything,
and be kept with the view's place for as long as the client runs.

#### Scenario: Switching tabs runs nothing
- **WHEN** the operator switches `Tabs id="tab"` from `phases` to `log`
- **THEN** the nodes with `show="ui.tab=log"` are drawn and nothing else happens

### Requirement: Data comes from fixtures, and actions are recorded
A source SHALL be fed by the fixture it declares (`fixture "…"`), a JSON
file in the extension's directory, bounded in size. A `Button`'s action
SHALL run nothing in this version: the inspector SHALL record the action
and the arguments it would receive.

#### Scenario: A board drawn from a fixture
- **WHEN** a source declares `fixture "fixtures/board.json"`
- **THEN** the surface is drawn from that file's data

#### Scenario: A button is recorded, not run
- **WHEN** the operator presses a `Button` with `action="next"` and `item="{next}"`
- **THEN** nothing runs and the inspector lists `next` with the item it would have received

### Requirement: A linked extension reloads on save
An extension installed from a linked marketplace SHALL reload when its
files change: a changed view, manifest or fixture SHALL redraw its surfaces
within a second, keeping their place. Extensions from other marketplaces
SHALL NOT be watched.

#### Scenario: Editing a view redraws at once
- **WHEN** an author changes a `gap` in a view of a linked extension and saves
- **THEN** the surface redraws with the new gap within a second, keeping the selected tab

#### Scenario: Only linked extensions are watched
- **WHEN** an extension is installed from a marketplace that is not linked
- **THEN** the workspace does not watch its files

### Requirement: An error never blanks a surface
For every extension, a manifest, view or fixture that fails SHALL leave its
surfaces on their last good draw with the error shown over them, naming the
file, line and column where there is one; a surface with no good draw yet
SHALL show the error alone.

#### Scenario: A broken save keeps the surface
- **WHEN** an author saves a view with an unknown node
- **THEN** the surface keeps its last good draw and shows the error with file, line and column over it

### Requirement: The inspector explains any extension
The workspace SHALL offer, for every extension's surface, an inspector
showing the compiled view with why each absent node is absent, the data it
was bound to, the UI state, the recorded actions and the last errors.

#### Scenario: An author finds out why a node is missing
- **WHEN** a `Button` with `when="next"` is not drawn and the author opens the inspector
- **THEN** the tree marks the button as absent because `next` is missing from the data

### Requirement: Nothing an extension supplies reaches the terminal unsanitized
Every string from a manifest, view or fixture SHALL be stripped of control,
format, zero-width, tag and bidirectional override characters after escapes
are decoded, and bounded in display width, before it is drawn.

#### Scenario: An escape sequence is drawn inert
- **WHEN** a fixture holds a name `"\u001b]52;c;ZXZpbA==\u0007build"`
- **THEN** the surface shows `build` and the clipboard is unchanged

### Requirement: An extension can be scaffolded into a linked marketplace
`uze agent plugin create --extension <id>` SHALL scaffold, inside a linked
marketplace, a manifest, a view and a fixture that pass the check, and
`uze agent plugin check` SHALL validate a plugin's extensions with the same
rules the install applies.

#### Scenario: The scaffold passes its own check
- **WHEN** `uze agent plugin create --extension board` runs in a linked marketplace
- **THEN** `uze agent plugin check` on the new plugin passes and its `section` draws from the scaffolded fixture

### Requirement: KDL is highlighted in UZE's own editor
The code surface's editor and preview, and fenced `kdl` blocks in Markdown,
SHALL highlight KDL v2 with the same syntax theme as every other language.

#### Scenario: A view is coloured while it is edited
- **WHEN** the operator opens an extension's `board.kdl` in the code surface
- **THEN** node names, strings, `#true` and slashdash comments are coloured, as a `.rs` file would be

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
