## MODIFIED Requirements

### Requirement: An extension is declared in a KDL manifest of its own
A marketplace MAY offer an extension through its `extensions[]` list, whose
source directory holds an `extension.kdl` declaring `protocol`, `id`, `name`,
`description`, its `surface`s and its `source`s. The manifest SHALL carry no
logic, SHALL be KDL v2, and SHALL be refused when its protocol is unknown or
its id is reserved.

#### Scenario: A newer protocol is named, not guessed
- **WHEN** a manifest declares `protocol 2` to a build that knows only `1`
- **THEN** the extension is refused with a message naming both versions

#### Scenario: A built-in id is reserved
- **WHEN** a manifest declares `id "code"`
- **THEN** the check fails saying `code` is reserved by a built-in extension

### Requirement: An extension can be scaffolded into a linked marketplace
`uze agent extension create <id> --market <name>` SHALL scaffold, inside a
linked marketplace, a manifest, a view and a fixture that pass the check, and
`uze agent extension check` SHALL validate an extension with the same rules
the install applies.

#### Scenario: The scaffold passes its own check
- **WHEN** `uze agent extension create board --market tools` runs in a linked marketplace
- **THEN** `uze agent extension check` on the new extension passes and its `section` draws from the scaffolded fixture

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
- **WHEN** `uze agent extension check` draws a test whose head takes more than half of its rows
- **THEN** it notes the head's rows, the test's size and the rule, and the check still passes

#### Scenario: A drawer that fits what it holds
- **WHEN** a drawer declares `size="fit"` and its view has a sticky head
- **THEN** the card is as tall as it is without `sticky`, and the head is kept once the frame cuts the card short

## RENAMED Requirements

- FROM: `### Requirement: An extension is declared in a KDL manifest inside its plugin`
- TO: `### Requirement: An extension is declared in a KDL manifest of its own`
