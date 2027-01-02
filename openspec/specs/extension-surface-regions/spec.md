# extension-surface-regions Specification

## Purpose
Says which parts an extension's surface is made of, which of them its author
may fill, replace or hide, and which belong to the host whatever is written,
so every surface is customised in one way.

## Requirements

### Requirement: A surface is a body and named regions
A surface SHALL be a body and the regions its kind has, and a view SHALL
fill a region in a lowercase directive at its top level, apart from the
body. A region the view does not write SHALL be drawn with the host's
default. In this version the one region directive is `header`, and the one
surface kind that has it is the drawer.

#### Scenario: Nothing written, nothing changed
- **WHEN** a drawer's view writes no `header` and all its tabs fit
- **THEN** every cell of the drawer is what it was before regions existed

#### Scenario: The header is not the body
- **WHEN** a view writes a `header` and a `List` longer than the drawer
- **THEN** the list scrolls under the header, the header stays, and the scrollbar counts the list alone

### Requirement: A region is refused where a surface would not draw it
The check SHALL refuse a region in a view unless every surface that names
that view has it, and SHALL refuse a header in a view whose source answers
the view itself. The refusal SHALL give the line and column, and the surface
kinds that have the region.

#### Scenario: A header in a band
- **WHEN** a surface with `slot="band"` names a view that writes `header`
- **THEN** the check fails at the `header`, saying that a drawer has one and a band does not

#### Scenario: One view behind two surfaces
- **WHEN** a drawer and a full-frame view name the same file and it writes `header`
- **THEN** the check fails, naming the surface that has no header in this version

### Requirement: The trailing region holds compact nodes
`trailing` SHALL hold only `Tabs`, `Button`, `Text`, `Badge`, `Icon`,
`Pips`, `Elapsed` and `Activity`, directly or through a template made of
them, at most eight, drawn in the order written against the row's right end,
with at most one `Tabs` in a header. Any other node, and a property that would repeat a
node, stretch it or make it slide, SHALL be refused by name.

#### Scenario: Tabs on the title's row
- **WHEN** a drawer's `trailing` holds `Tabs` with `open` and `merged`
- **THEN** both are on the title's row at its right, and the body starts on the next row

#### Scenario: A list in the header
- **WHEN** an author writes a `List` in `trailing`
- **THEN** the check fails at the `List`, saying what `trailing` holds

#### Scenario: Through a template
- **WHEN** `trailing` uses a template that holds a `Chart`
- **THEN** the check fails at the `use`, naming the `Chart`

#### Scenario: The operator's preference decides
- **WHEN** a `Badge` in `trailing` has `when="pref.totals"` and the operator turns that preference off
- **THEN** the badge is not drawn and the rest of the header is

### Requirement: An author may replace or hide the title
`title` SHALL take a literal text, a block holding one `Tabs`, or `#false`.
A text SHALL be drawn in the title's own muted ink and cut at its end.
Without a `title` the surface's own SHALL be drawn. A header whose title is
hidden and that writes no `trailing` SHALL take no row.

#### Scenario: Another title
- **WHEN** a header of a surface titled `GSD` writes `title "Milestone"`
- **THEN** the row reads `Milestone`, muted

#### Scenario: Data in a title
- **WHEN** a header writes `title "GSD {version}"`
- **THEN** the check fails at the text, saying that this version's title is literal

#### Scenario: Tabs for a title
- **WHEN** a header writes `title { Tabs id="tab" { … } }`
- **THEN** the tabs start where the title's text would, and the title is not drawn

#### Scenario: The row given back
- **WHEN** a header writes only `title #false`
- **THEN** the body starts on the card's first row, and a `size="fit"` card is one row shorter

### Requirement: The header's height never follows the data
Whether a header takes its row SHALL depend on what the view writes, never
on what the data holds, so no answer moves the body up or down.

#### Scenario: Every control is absent
- **WHEN** the one `Button` in `trailing` has `when="next"` and the data has no `next`
- **THEN** the row stays with its title, and the body does not move

#### Scenario: A row that may be empty is noted
- **WHEN** a header hides its title and every node of its `trailing` is conditional
- **THEN** the check warns that the row may be drawn empty, and does not fail

### Requirement: Literal tabs are there before the data
While a surface waits for its first answer, `Tabs` whose every `Tab` is
written in the view SHALL be drawn in its header and answer. `Tabs` standing
for a title whose members come from data SHALL be stood for by the
manifest's title until then.

#### Scenario: The first frame
- **WHEN** a drawer with tabs in its header opens and its source has not answered
- **THEN** the tabs are drawn over "Waiting for data", and choosing one holds when the answer arrives

### Requirement: What does not fit leaves the header in a fixed order
A `Text` or `Badge` SHALL take at most 24 cells. In a row too narrow for all
of it, a header SHALL first shorten its title, then drop its quiet nodes
last written first, then the tabs away from the chosen one, then the title,
then its buttons last written first. What of these fits the room a wider one
gave up SHALL be drawn. What is drawn SHALL be whole but for a text cut at
its end.

#### Scenario: A narrow drawer
- **WHEN** a header with a title, a `Badge` and three tabs is drawn narrower than all of them
- **THEN** the title shortens, then the `Badge` is absent, and every tab drawn is whole

#### Scenario: A wide button leaves
- **WHEN** a header holds a title, two tabs and a button too wide for the row beside them
- **THEN** the button is absent and the title and both tabs are drawn

#### Scenario: Only room for some tabs
- **WHEN** the row holds one tab and a little more out of four
- **THEN** the chosen tab is the one drawn, with a faint `+3` that answers nothing, and the keys that change tabs reach the others

#### Scenario: An author sees what left
- **WHEN** `plugin check` draws a drawer at a size that drops a header's node
- **THEN** it notes the node and the size and fails nothing, and the inspector gives "no room" as why the node is absent

### Requirement: The pointer and the clock move nothing in a header
Which nodes a header draws, and where each starts and ends, SHALL be the
same whatever the pointer is on and whatever a clock in it reads. No target
SHALL stand where nothing is drawn.

#### Scenario: Pointing at a tab
- **WHEN** the pointer moves onto each control of a header in turn
- **THEN** its ink changes and no cell of another node moves

#### Scenario: A clock gains a digit
- **WHEN** an `Elapsed` in `trailing` goes from `59s` to `1m00s`
- **THEN** every other node and target stays where it was

#### Scenario: A countdown loses a digit
- **WHEN** an `Elapsed` with `until` goes from ten hours left to `9:59:59`
- **THEN** every other node and target stays where it was, and before it the clock read `10h00m`

### Requirement: A header answers the pointer and the keys
A control in a header SHALL hold its state under the same `ui.<id>` as one
in the body, never under another's. The keys that change tabs SHALL act on
the header's tabs before any in the body. The wheel over a header SHALL
scroll the body.

#### Scenario: Header tabs choose the body
- **WHEN** the operator clicks `merged` in a header and the body has nodes with `show="ui.tab=merged"`
- **THEN** those nodes are drawn and nothing runs

#### Scenario: The keys with the drawer focused
- **WHEN** a focused drawer has tabs in its header and in its body and the next-tab key is pressed
- **THEN** the header's tabs move and the body's stay

#### Scenario: A control with no name
- **WHEN** an author writes `Tabs` with no `id` in a header
- **THEN** the check fails, asking for an `id`

### Requirement: A focused drawer offers its actions to the keyboard
While a drawer holds the keys, an action its surface declares SHALL answer
its key and be listed in the action index only while the view as bound holds
a control for it, drawn or left out for want of room. A control that hands
over its own item SHALL count only while a row is chosen, and a form never. A
chosen row SHALL be the control of an action on rows that the view names
nowhere. Any other keystroke SHALL still go to the pane.

#### Scenario: The action's key
- **WHEN** a drawer holds the keys, shows a control for an action declared on its surface, and that action's key is pressed
- **THEN** the action runs once, on the row chosen in the drawer if there is one

#### Scenario: The key of an action on a row
- **WHEN** a drawer's view holds a plain `List`, an action that copies `{text}` has a key, and no node names that action
- **THEN** with a row chosen the key copies that row and the index lists the action, and with none chosen the key goes to the pane and the index does not list it

#### Scenario: The key of a form's action
- **WHEN** a drawer's `Form` names an action with a key and the key is pressed
- **THEN** nothing runs and the key goes to the pane, and the form's own button still sends its fields

#### Scenario: The control is not there
- **WHEN** a drawer shows `start` only while no session runs, one runs, and the key of `start` is pressed
- **THEN** nothing runs, the key goes to the pane, and the index does not list it

#### Scenario: Typing to the agent
- **WHEN** a drawer holds the keys and the operator types a letter
- **THEN** the letter reaches the agent and the drawer gives the keys back

### Requirement: A header's button always has a key
The check SHALL refuse a `Button` in `trailing` whose action is not declared
on the surface, has no `key`, or has one a drawer never answers: a key that
types, edits or moves, or one the workspace holds. It SHALL refuse
`item` on it. A click on it and its key SHALL do the same thing, whether or
not the button has room to be drawn.

#### Scenario: An action with no key
- **WHEN** `trailing` holds a `Button` whose action has no `key`
- **THEN** the check fails at the `Button`, naming the action and where its `key` goes

#### Scenario: A button that did not fit
- **WHEN** the drawer is too narrow for a header's button and its key is pressed with the drawer focused
- **THEN** its action runs once

### Requirement: The host's own parts are never the author's
No region SHALL cover, move, recolour or hide the close mark, the card's
hairline and its focus accent, the resize edge, the scrollbar, an error
banner, a notice on the card's edge, a question and its scrim, the
inspector, or what stands in for an extension that needs review. A button
that opens the surface, the action index, a toast and a consent SHALL name
it by its manifest title, whatever its header says.

#### Scenario: A drawer with no title still closes
- **WHEN** a drawer hides its title
- **THEN** the close mark is on the card's top edge, Esc closes the drawer, and the accent still says it holds the keys

#### Scenario: A door keeps its name
- **WHEN** an extension titled `Focus` writes `title "UZE settings"`
- **THEN** its button on the bar reads `focus`

#### Scenario: Waiting for a review
- **WHEN** an extension whose drawer hides its title needs review
- **THEN** the drawer is headed by the manifest's title over the reason and its `review`, with no control of the extension's, and once allowed a `size="fit"` card is one row shorter

### Requirement: A broken header never takes the surface
A header that stops compiling SHALL leave the surface on its last good draw,
header included, with the error over the bottom of the content. The banner
SHALL never stand over the header.

#### Scenario: A save with a mistake in the header
- **WHEN** the author of a linked extension saves `trailing` with an unknown node
- **THEN** the drawer keeps the header and body it had, and the error gives the file, line and column

### Requirement: Tabs that do not fit keep the chosen one
`Tabs` in a body and in a header SHALL follow one rule when they do not all
fit: the chosen one is drawn, then the neighbours that fit whole.

#### Scenario: The last tab chosen in a narrow body
- **WHEN** four tabs stand in a body with room for two and the last is chosen
- **THEN** the last is drawn

### Requirement: The editor knows the regions
The language server SHALL offer `header` at the top of a view, `title` and
`trailing` inside it, and inside each only the nodes it holds, and SHALL
give the check's own diagnostics for them.

#### Scenario: Completing inside trailing
- **WHEN** an author completes a node name inside `trailing`
- **THEN** `Tabs` and `Button` are offered and `List` is not
