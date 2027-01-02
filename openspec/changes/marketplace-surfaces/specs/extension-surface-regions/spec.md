## MODIFIED Requirements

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
- **WHEN** `extension check` draws a drawer at a size that drops a header's node
- **THEN** it notes the node and the size and fails nothing, and the inspector gives "no room" as why the node is absent
