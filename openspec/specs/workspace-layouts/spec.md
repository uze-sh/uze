# workspace-layouts Specification

## Purpose
Lets an operator take the workspace sidebar's columns back for the agent's
pane, reaching the agents from the top strip instead, and keeps the choice
between runs.

## Requirements

### Requirement: The workspace has two layouts the operator chooses and the client remembers

The workspace SHALL be in one of two layouts: the sidebar, which is what the workspace is today, or the focused layout, which has no sidebar. The layout SHALL be remembered between runs, on the machine, and a saved layout written before it existed SHALL open with the sidebar.

#### Scenario: A layout survives a restart

- **WHEN** the operator enters the focused layout and restarts the workspace client
- **THEN** the workspace SHALL start in the focused layout

#### Scenario: A layout from before

- **WHEN** the saved layout names no layout
- **THEN** the sidebar SHALL be shown at the width it was left at

### Requirement: The focused layout gives the sidebar's columns to the pane

In the focused layout the pane SHALL take the sidebar's columns, and the top strip SHALL begin with a control that brings the sidebar back, whichever surface the pane shows. The sidebar header SHALL end in a control that enters the focused layout.

#### Scenario: Entering

- **WHEN** the operator presses `«` in the sidebar header
- **THEN** the sidebar SHALL disappear, the pane SHALL widen by its width, and the strip SHALL begin with `»`

#### Scenario: Leaving

- **WHEN** the operator presses `»`
- **THEN** the sidebar SHALL return at the width it had

#### Scenario: A narrow terminal

- **WHEN** the terminal is too narrow for the strip's controls
- **THEN** the way back SHALL still be drawn

### Requirement: The agents are reached from one control on the top strip

In the focused layout the strip SHALL carry the space in front and the agent in front as one control. It SHALL name the space, follow the agent in front, and show the attention mark while an agent tab other than the one in front has finished since the operator last opened it. A shell tab SHALL NOT count.

#### Scenario: The space follows the agent

- **WHEN** the agent in front belongs to another space
- **THEN** the control SHALL name that space

#### Scenario: Attention is not lost

- **WHEN** an agent not in front finishes in the focused layout
- **THEN** the control SHALL show the mark, and it SHALL clear once that agent is opened

#### Scenario: A shell finishing

- **WHEN** a shell tab finishes out of sight
- **THEN** the mark SHALL NOT appear

### Requirement: Pressing the control opens a menu of the sidebar's own tree

Pressing the control SHALL open a menu under the strip that lists the spaces and their agents as the sidebar does, with a `+ space` control at its foot. The menu SHALL float over the pane and SHALL NOT move or resize it. Choosing another agent SHALL select it and close the menu. A press the workspace answers outside the menu SHALL close it and act. The menu SHALL NOT take any key and SHALL NOT be remembered.

#### Scenario: Choosing

- **WHEN** the operator opens the menu and clicks another agent
- **THEN** that agent SHALL come to the front and the menu SHALL close

#### Scenario: Click away

- **WHEN** the operator opens the menu and clicks in the pane
- **THEN** the menu SHALL close and the pane SHALL receive the click

#### Scenario: Pressing the control again

- **WHEN** the menu is open and the operator presses the control
- **THEN** the menu SHALL close

#### Scenario: The keys stay the agent's

- **WHEN** the menu is open and the operator presses `Esc`
- **THEN** the pane SHALL receive it and the menu SHALL stay open

#### Scenario: Walking with the keys

- **WHEN** the operator steps to another space or agent with its key in the focused layout
- **THEN** the menu SHALL open to follow the walk and close shortly after the last such key, unless a press made it the operator's

#### Scenario: Not a layout

- **WHEN** the client restarts with the menu open
- **THEN** it SHALL start in the focused layout with the menu closed

### Requirement: The menu does what the sidebar's tree does

Renaming an agent or a space, creating a space or an agent, and the rest of what the tree offers SHALL work in the menu as in the sidebar. A new space SHALL open its name for editing, as the sidebar's does. Renaming from the strip SHALL open the menu for the edit and close it when the edit ends.

#### Scenario: A new space

- **WHEN** the operator presses `+ space` in the menu
- **THEN** the space SHALL be created with its name open for editing, and Enter SHALL confirm it

#### Scenario: Renaming with the menu closed

- **WHEN** the operator renames the agent in front in the focused layout
- **THEN** the menu SHALL open for the edit and close when it ends

### Requirement: One action toggles the layout and has no default chord

The `toggle-focus` action SHALL enter the focused layout from the sidebar and leave it from the focused layout. It SHALL be listed in the action index and bindable in the operator's keymap, in a scope live over the pane and its surfaces, and it SHALL have no default chord.

#### Scenario: From the index

- **WHEN** the operator performs `toggle-focus` from the action index
- **THEN** the layout SHALL change to the other

#### Scenario: A bound chord

- **WHEN** the operator binds a chord to `toggle-focus` in a scope live where the operator is
- **THEN** pressing it SHALL do the same

### Requirement: What the sidebar would have said is not lost in the focused layout

An error the sidebar draws SHALL, in the focused layout, be shown as a toast. The bar SHALL draw no hint of UZE's own in either layout.

#### Scenario: An error in the focused layout

- **WHEN** the workspace reports an error in the focused layout
- **THEN** a toast SHALL carry its text

#### Scenario: The index from the bar

- **WHEN** the operator clicks the bar's index hint in the focused layout
- **THEN** the action index SHALL open

### Requirement: The management modal opens from the bar in both layouts

The door to the management modal SHALL be `≡ uze` at the bar's right end, ahead of the release notice, drawn in the accent in both layouts, and the bar SHALL be drawn even when no plugin declares an item for it. The sidebar header SHALL NOT hold it.

#### Scenario: Open from the focused layout

- **WHEN** the operator presses `≡ uze` in the focused layout
- **THEN** the management modal SHALL open

#### Scenario: No plugin items

- **WHEN** no plugin declares a bar item
- **THEN** the bar SHALL still be drawn with `≡ uze`, and a bundled extension with nothing to say SHALL still draw nothing in it
