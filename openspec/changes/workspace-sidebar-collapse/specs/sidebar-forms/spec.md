## Purpose

Lets an operator take the workspace sidebar's columns back for the agent's
pane, or shrink the sidebar to a rail of initials, without losing the way
to another agent, and keeps the choice between runs.

## ADDED Requirements

### Requirement: The sidebar has three forms the operator chooses and the client remembers

The workspace sidebar SHALL be in exactly one of three forms: full, rail or
hidden. Full is what the sidebar is today. The form SHALL be remembered
between runs, on the machine, together with the form a hidden sidebar
returns to, and a layout written before forms existed SHALL open in full.

#### Scenario: A form survives a restart

- **WHEN** the operator hides the sidebar and restarts the workspace client
- **THEN** the sidebar SHALL be hidden on the next start

#### Scenario: Hidden from the rail, back to the rail

- **WHEN** the operator hides a rail, restarts, and shows the sidebar
- **THEN** the sidebar SHALL be a rail

#### Scenario: A layout from before forms

- **WHEN** the saved layout names no form
- **THEN** the sidebar SHALL open in full at the width it was left at

### Requirement: A hidden sidebar gives its columns to the pane and leaves a way back

With the sidebar hidden, the pane SHALL take its columns, and the top bar's
left edge SHALL carry one control naming the space in front. That control
SHALL be laid out before anything else on the strip, so a narrow terminal
drops other controls first, and it SHALL be present whichever surface the
pane shows.

#### Scenario: Hiding

- **WHEN** the operator presses `«` in the sidebar header
- **THEN** the sidebar SHALL disappear, the pane SHALL widen by its width,
  and the top bar SHALL begin with `▸` and the name of the space in front

#### Scenario: The name follows the agent

- **WHEN** the agent in front belongs to another space
- **THEN** the control SHALL name that space

#### Scenario: A narrow terminal

- **WHEN** the terminal is too narrow for the strip's controls
- **THEN** the sidebar's control SHALL still be drawn

### Requirement: Peeking opens the sidebar for one choice and takes no keys

Pressing the top bar's control SHALL open the sidebar at its full width.
Choosing an agent, or a press the workspace itself answers outside the
sidebar, SHALL end the peek, and that press SHALL act as it would have
without it. A press that a popup, menu, dialog, modal or drawer opened from
the peek answers SHALL NOT end it. A peek SHALL NOT take any key and SHALL
NOT be remembered.

#### Scenario: Choose and return

- **WHEN** the operator peeks and clicks an agent's row
- **THEN** that agent SHALL come to the front and the sidebar SHALL be
  hidden again

#### Scenario: Click away

- **WHEN** the operator peeks and clicks in the pane
- **THEN** the sidebar SHALL be hidden and the pane SHALL receive the click
  as it was laid out when the press was made

#### Scenario: A popup opened from the peek

- **WHEN** the operator peeks, asks for a new agent, and clicks inside the
  popup
- **THEN** the peek SHALL stay open until the popup's choice is made

#### Scenario: Pressing the control again

- **WHEN** the operator peeks and presses the top bar's control
- **THEN** the peek SHALL end

#### Scenario: Dragging the divider in a peek

- **WHEN** the operator presses the divider during a peek
- **THEN** the peek SHALL end and the drag SHALL proceed as in the full form

#### Scenario: The keys stay the agent's

- **WHEN** the operator peeks and presses `Esc`
- **THEN** the pane SHALL receive it and the peek SHALL stay open

#### Scenario: A peek is not a form

- **WHEN** the client restarts during a peek
- **THEN** the sidebar SHALL start hidden

### Requirement: Pinning keeps a peeked sidebar open

During a peek, a control labelled `pin` SHALL stand where `«` stands.
Pressing it SHALL leave the hidden form: the sidebar SHALL stay open at its
full width and show `«` again.

#### Scenario: Pinning

- **WHEN** the operator peeks and presses `pin`
- **THEN** the sidebar SHALL stay open in full and `«` SHALL replace `pin`

#### Scenario: Pinning a sidebar that was a rail

- **WHEN** the sidebar was hidden from the rail and the operator peeks and
  presses `pin`
- **THEN** it SHALL stay open in full, as the peek showed it

### Requirement: One action toggles the sidebar and has no default chord

The `toggle-sidebar` action SHALL hide an open sidebar and show a hidden
one, in the form it was hidden from. It SHALL be listed in the action index
and bindable in the operator's keymap, in a scope live over the pane and
its surfaces, and it SHALL have no default chord.

#### Scenario: From the index

- **WHEN** the operator performs `toggle-sidebar` from the action index
- **THEN** an open sidebar SHALL be hidden, and a hidden one SHALL open
  with no peek, in the form it was hidden from

#### Scenario: A bound chord

- **WHEN** the operator binds a chord to `toggle-sidebar` in a scope live
  where the operator is
- **THEN** pressing it SHALL do the same

### Requirement: Dragging the divider far enough snaps the sidebar to the rail

Dragging the divider left past the snap threshold SHALL make the sidebar a
rail without changing its remembered full width, and dragging it right past
the threshold SHALL make it full again at that width. Between the two there
SHALL be no width: a sidebar is a rail or at least its full minimum.

#### Scenario: Snapping in

- **WHEN** the operator drags the divider to a column left of the threshold
- **THEN** the sidebar SHALL become the rail while the pointer is held there

#### Scenario: Snapping out restores the width

- **WHEN** the operator drags a rail's divider right past the threshold
- **THEN** the sidebar SHALL become full at the width it last had as full

### Requirement: The rail is one row per agent

In the rail, each agent SHALL take one row: its state mark and its initial.
A rule SHALL separate one space's agents from the next, the space in front
SHALL stay lifted, and the agent in front SHALL be marked as in the full
sidebar. A space's fold SHALL NOT apply, and a space with no agent SHALL
NOT be listed. When the rows outnumber the column, the rail SHALL scroll
and keep the agent in front in view.

#### Scenario: Choosing from the rail

- **WHEN** the operator clicks an agent's row in the rail
- **THEN** that agent SHALL come to the front, as by clicking its row in the
  full sidebar

#### Scenario: Spaces stay apart

- **WHEN** the rail shows agents of two spaces
- **THEN** a rule SHALL stand between the last of one and the first of the
  other

#### Scenario: A folded space

- **WHEN** a space is folded in the full sidebar
- **THEN** the rail SHALL still list its agents

#### Scenario: More agents than rows

- **WHEN** the agent in front is below the last visible row
- **THEN** the rail SHALL scroll it into view

### Requirement: The rail names what the pointer is on

While the pointer is on a row of the rail, a label naming the agent, its
space and its harness SHALL stand beside the row, over the pane, and SHALL
go when the pointer leaves the row.

#### Scenario: Hover before click

- **WHEN** the pointer rests on an agent's row in the rail
- **THEN** a label with that agent's name, space and harness SHALL appear
  beside the row

#### Scenario: Leaving the row

- **WHEN** the pointer leaves the row
- **THEN** the label SHALL disappear

### Requirement: A hidden sidebar still shows an agent that needs the operator

While the sidebar is hidden, the top bar's control SHALL carry the
attention mark for as long as an agent tab, other than the one in front,
has finished since the operator last opened it, and SHALL clear it when
none has. A shell tab SHALL NOT count.

#### Scenario: Attention is not lost

- **WHEN** an agent not in front finishes while the sidebar is hidden
- **THEN** the top bar's control SHALL show the mark, and it SHALL clear
  once that agent is opened

#### Scenario: A shell finishing

- **WHEN** a shell tab finishes out of sight
- **THEN** the mark SHALL NOT appear

### Requirement: What the sidebar would have said is not lost when it is not full

An error the sidebar draws SHALL, while the sidebar is not full, be shown
as a toast. Renaming an agent SHALL peek the sidebar for the edit and end
the peek when the edit ends. Everything else the sidebar holds, including
the release notice after a restart, SHALL stay in the full form, reached by
a peek.

#### Scenario: An error while hidden

- **WHEN** the workspace reports an error while the sidebar is hidden
- **THEN** a toast SHALL carry its text

#### Scenario: Renaming from the rail

- **WHEN** the sidebar is a rail and the operator renames an agent
- **THEN** the sidebar SHALL peek at full width for the edit and return to
  the rail when it ends

### Requirement: Recent follows the sidebar's form

Opening Recent while the sidebar is not full SHALL peek it, showing Recent.
Leaving Recent SHALL end a peek that Recent opened and no other, and an
action that ends a peek SHALL close Recent. Hiding the sidebar while Recent
is open SHALL close Recent, so Recent is never open in a column that is not
drawn.

#### Scenario: Recent from the rail

- **WHEN** the sidebar is a rail and the operator opens Recent
- **THEN** the sidebar SHALL peek at full width showing Recent

#### Scenario: Leaving Recent

- **WHEN** the operator leaves Recent in that peek
- **THEN** the sidebar SHALL return to the rail

#### Scenario: A peek the operator opened

- **WHEN** the operator peeks, opens Recent and leaves it
- **THEN** the peek SHALL stay open

#### Scenario: Click away from Recent

- **WHEN** the operator clicks in the pane during a peek that shows Recent
- **THEN** the peek SHALL end and Recent SHALL be closed

### Requirement: The new-agent popup and the action index stay reachable

While the sidebar is not full, the new-agent popup SHALL be anchored beside
the sidebar's control, never at the screen's corner, and the action index
SHALL be offered by a hint in the bar, left of `≡ uze`, that a click
performs and that names the index's chord when it has one.

#### Scenario: New agent while hidden

- **WHEN** the sidebar is hidden and the operator asks for a new agent
- **THEN** the popup SHALL open beside the top bar's control

#### Scenario: The index from the bar

- **WHEN** the sidebar is not full and the operator clicks the bar's index
  hint
- **THEN** the action index SHALL open

#### Scenario: An unbound index

- **WHEN** the index has no chord
- **THEN** the hint SHALL name the action alone

### Requirement: The management modal opens from the bar in every form

The door to the management modal SHALL be `≡ uze` at the bar's right end,
ahead of the release notice, drawn in full, rail and hidden alike, and the
bar SHALL be drawn even when no plugin declares an item for it. The sidebar
header SHALL NOT hold it.

#### Scenario: Open with the sidebar hidden

- **WHEN** the sidebar is hidden and the operator presses `≡ uze`
- **THEN** the management modal SHALL open

#### Scenario: No plugin items

- **WHEN** no plugin declares a bar item
- **THEN** the bar SHALL still be drawn with `≡ uze`, and a bundled
  extension with nothing to say SHALL still draw nothing in it
