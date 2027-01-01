## Purpose

Says which parts an extension's surface is made of, which of them its author
may fill, replace or hide, and which belong to the host whatever is written,
so every surface is customised in one way.

## ADDED Requirements

### Requirement: A surface is a body and named regions
A surface SHALL be a body and the regions its kind has, and a view SHALL
fill a region in a lowercase directive at its top level, apart from the
body. A region the view does not write SHALL be drawn with the host's
default. In this version the one region directive is `header`, and the one
surface kind that has it is the drawer.

#### Scenario: Nothing written, nothing changed
- **WHEN** a drawer's view writes no `header`
- **THEN** every cell of the drawer is what it was before regions existed

#### Scenario: The header is not the body
- **WHEN** a view writes a `header` and a `List` longer than the drawer
- **THEN** the list scrolls under the header, the header stays, and the scrollbar counts the list alone

### Requirement: A region is refused where no surface would draw it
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

### Requirement: The header's trailing region holds compact nodes
`trailing` SHALL hold only `Tabs`, `Button`, `Toggle`, `Text`, `Badge`,
`Icon`, `Pips`, `Kbd`, `Elapsed` and `Activity`, directly or through a
template made of them, drawn in the order written against the row's right
end. Any other node, and `each`, `grow`, `min-width`, `sticky` or `primary`
on one of these, SHALL be refused by name.

#### Scenario: Tabs on the title's row
- **WHEN** a drawer's `trailing` holds `Tabs` with `open` and `merged`
- **THEN** both are on the title's row at its right, and the body starts on the next row

#### Scenario: A list in the header
- **WHEN** an author writes a `List` in `trailing`
- **THEN** the check fails at the `List`, saying what `trailing` holds

#### Scenario: Through a template
- **WHEN** `trailing` uses a template that holds a `Chart`
- **THEN** the check fails at the `use`, naming the `Chart`

### Requirement: An author may replace or hide the title
`title` in a `header` SHALL take a text, which may read data, or a block
holding one `Tabs`, or `#false`. A text SHALL be drawn in the title's own
muted ink and cut at its end. Without a `title` the surface's own SHALL be
drawn. A header whose title is hidden and that writes no `trailing` SHALL
take no row.

#### Scenario: A title that reads data
- **WHEN** a header writes `title "GSD {version}"` and the data holds `version` as `v1.2`
- **THEN** the row reads `GSD v1.2`, muted

#### Scenario: The field is not there
- **WHEN** the same header is drawn from data with no `version`
- **THEN** the row reads the title the manifest gives the surface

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

### Requirement: What does not fit leaves the header in a fixed order
In a row too narrow for all of it, a header SHALL first shorten its title,
then drop its quiet nodes last written first, then the tabs away from the
chosen one, then the title, then its buttons and toggles last written first.
Nothing but a title or the chosen tab SHALL be drawn cut, and no target
SHALL stand where nothing is drawn.

#### Scenario: A narrow drawer
- **WHEN** a header with a title, a `Badge` and three tabs is drawn narrower than all of them
- **THEN** the title shortens, then the `Badge` is absent, and every tab drawn is whole

#### Scenario: Only room for one tab
- **WHEN** the row holds no more than one tab
- **THEN** the chosen tab is the one drawn, and the keys that change tabs still reach the others

#### Scenario: An author sees what left
- **WHEN** `plugin check` or `plugin test` draws a drawer at a size that drops a header's node
- **THEN** it notes the node and the size, and fails nothing

### Requirement: A header answers the pointer and the keys as the body does
A control in a header SHALL do on a click, and show under the pointer, what
it does in a body, and SHALL hold its state under the same `ui.<id>`. The
keys that change tabs SHALL act on the header's tabs before any in the
body. The wheel over a header SHALL scroll the body.

#### Scenario: Header tabs choose the body
- **WHEN** the operator clicks `merged` in a header and the body has nodes with `show="ui.tab=merged"`
- **THEN** those nodes are drawn and nothing runs

#### Scenario: The keys with the drawer focused
- **WHEN** a focused drawer has tabs in its header and in its body and the next-tab key is pressed
- **THEN** the header's tabs move and the body's stay

### Requirement: The host's own parts are never the author's
No region SHALL cover, move, recolour or hide the close mark, the card's
hairline and its focus accent, the resize edge, the scrollbar, an error
banner, a notice on the card's edge, a question and whose it is, or what
stands in for an extension that needs review. A button that opens the
surface, the action index and a consent SHALL name it by its manifest title,
whatever its header says.

#### Scenario: A drawer with no title still closes
- **WHEN** a drawer hides its title
- **THEN** the close mark is on the card's top edge, Esc closes the drawer, and the accent still says it holds the keys

#### Scenario: A door keeps its name
- **WHEN** an extension titled `Focus` writes `title "UZE settings"`
- **THEN** its button on the bar and its entry in the action index read `focus`

#### Scenario: Waiting for a review
- **WHEN** an extension whose drawer hides its title needs review
- **THEN** the drawer is headed by the manifest's title over the reason and its `review`, with no control of the extension's

### Requirement: A broken header never takes the surface
A header that stops compiling SHALL leave the surface on its last good draw,
header included, with the error over the bottom of the content. The banner
SHALL never stand over the header.

#### Scenario: A save with a mistake in the header
- **WHEN** the author of a linked extension saves `trailing` with an unknown node
- **THEN** the drawer keeps the header and body it had, and the error gives the file, line and column

### Requirement: The editor knows the regions
The language server SHALL offer `header` at the top of a view, `title` and
`trailing` inside it, and inside each only the nodes it holds, and SHALL
give the check's own diagnostics for them.

#### Scenario: Completing inside trailing
- **WHEN** an author completes a node name inside `trailing`
- **THEN** `Tabs` and `Button` are offered and `List` is not
