## ADDED Requirements

### Requirement: A solution is opened as a space
The operator SHALL be able to open a solution as a space: one this machine
has, or one at a Git URL, brought as
`uze dots add` brings it. The space SHALL be named after the solution. Opening
one that is already open SHALL go to its space.

#### Scenario: A solution somebody shared
- **WHEN** the operator clones one from its URL and gives the folder its projects' step asks for
- **THEN** the solution is brought, its projects are cloned in the folder, and a space named after the solution opens on it

#### Scenario: Already open
- **WHEN** the operator opens the solution `acme` while a space is open on it
- **THEN** that space comes to the front, and no second one is made

### Requirement: Opening a solution shows each step and survives a failure
Opening SHALL list its steps (the solution, its plugins, each project's clone
and the commands to approve), each with its state, and SHALL keep answering
input meanwhile. A failed step SHALL show its reason and be retried alone,
without stopping the steps that do not need it.

#### Scenario: One clone fails
- **WHEN** `front` cannot be cloned and `back` can
- **THEN** `back` shows as done and can be worked in, and `front` shows its reason and a retry

#### Scenario: Commands wait to be read
- **WHEN** the solution declares `setup: pnpm install`
- **THEN** the approval step shows that line, and nothing has run

#### Scenario: A clone that is gone
- **WHEN** the recorded clone of `front` is no longer in its folder
- **THEN** its step asks where it went or whether to clone it again, and the others go on


### Requirement: A free space makes a solution of its repositories
The menu of a space opened on no solution SHALL offer `New dots from space…`. It SHALL ask
for a name, filled in with the space's, and SHALL list the repositories its agents work in,
and those left out with the reason. It SHALL show the settings it would copy. Confirming
SHALL make the solution as `uze dots init` does, moving no clone and committing nothing.

#### Scenario: Two repositories and a folder
- **WHEN** agents of the space `shop` work in `back`, in `front` and in `notes`, which has no remote
- **THEN** the dialog lists `back` and `front`, and `notes` as left out for having no remote

#### Scenario: In another solution
- **WHEN** the clone of `front` belongs to the solution `acme`
- **THEN** it is left out, naming `acme`

#### Scenario: Nothing to bring
- **WHEN** no agent of the space works in a repository that can enter
- **THEN** the dialog says so, and a solution can still be made with no project

### Requirement: Making a solution leaves the space it came from
The new solution SHALL open as a space above the one it was made from, which SHALL keep its
agents, checkouts and shells as they are. A space with no agents SHALL become the
solution's instead. The dialog SHALL say both what stays and that agents started later in
those projects follow the solution, whatever space they are in.

#### Scenario: Agents are working
- **WHEN** a solution is made from a space with three agents, one of them mid-turn
- **THEN** the three go on in that space, and the solution's space stands above it

#### Scenario: A space with only a shell
- **WHEN** it is made from a space with no agent
- **THEN** that space becomes the solution's, with its shell, and no second one is made

### Requirement: A space opened on a solution says so beside its name
Wherever the workspace names a space opened on a solution, the word `dots` SHALL stand
beside the name. In any other space, the Settings of a project a solution declares SHALL
name that solution in full. No word the operator reads SHALL call it a solution.

#### Scenario: Two spaces of one name
- **WHEN** the solution `shop` was made from the space `shop`
- **THEN** one of the two names reads with `dots` beside it, in the sidebar and in the focused layout's menu

#### Scenario: An agent in the old space
- **WHEN** the operator opens the Settings of an agent of a free space that works in `back`, which `shop` declares
- **THEN** they name `shop` as the dots `back` is in

### Requirement: One picker opens every kind of space
`+ space` SHALL open a picker that takes the sidebar's column and gives it back when closed.
Its field SHALL filter what it lists: first a free space with the name typed, then each
solution of this machine, one already open said to be so. One row SHALL
lead to cloning from a URL. The free space SHALL be lit, unless the text is exactly a
solution's name. Enter SHALL do exactly what the lit row says.

#### Scenario: No solution on the machine
- **WHEN** the machine has none and the operator types a name and presses Enter
- **THEN** a free space with that name is made, as today

#### Scenario: One already open
- **WHEN** the operator chooses `acme`, which a space is open on
- **THEN** that space comes to the front

#### Scenario: Part of a name
- **WHEN** the operator types `acm` and the machine has `acme`
- **THEN** both are listed, and Enter makes the free space `acm`

#### Scenario: The whole name
- **WHEN** the operator types `acme`
- **THEN** the row of `acme` is lit, and Enter opens it

#### Scenario: Put away
- **WHEN** the operator presses Esc in the picker
- **THEN** the sidebar is as it was, and nothing was made or cloned

### Requirement: Cloning from a URL is asked in a dialog
Cloning a solution from a URL SHALL be asked in a dialog with the URL and a name, filled in
from it and editable, saying where it will be saved. A URL pasted in the picker SHALL open
the same dialog with it filled in. Nothing SHALL be cloned before it is confirmed, and
cancelling SHALL go back to the picker with nothing on disk.

#### Scenario: From the picker's row
- **WHEN** the operator chooses `clone from URL…` and gives the URL of `acme`
- **THEN** the name reads `acme` and can be changed, and the dialog says where it will be saved

#### Scenario: A pasted URL
- **WHEN** the operator pastes a Git URL in the picker
- **THEN** the dialog opens with that URL and its name filled in, and nothing is cloned yet

#### Scenario: Cancelled
- **WHEN** the operator cancels it
- **THEN** the picker is there again, and nothing was written

#### Scenario: A name already taken
- **WHEN** the name is one of a solution on this machine
- **THEN** the dialog says so, and does not clone until it is changed

### Requirement: A repository is added to a solution from the workspace
Adding a repository to a solution SHALL open a dialog that picks a folder on this disk,
filtering as it is typed, or leads to cloning from a URL with the folder to clone into asked.
It SHALL add as `uze dots project add` does. A repository of this solution, of another, or
with no remote SHALL say so and not be added. Every `add` SHALL open the same dialog.
Cloning SHALL be shown as a step.

#### Scenario: A clone on disk
- **WHEN** the operator adds `~/work/landing`
- **THEN** `dots.yaml` declares `landing` by its remote, and its clone stays where it is

#### Scenario: By URL
- **WHEN** the operator gives a URL and the folder `~/work`
- **THEN** it is cloned in that folder and declared, and cancelling instead leaves neither a clone nor a declaration

#### Scenario: A folder that is no repository
- **WHEN** the operator chooses a folder that is no repository
- **THEN** its folders are listed, and nothing is added

#### Scenario: One that cannot be added
- **WHEN** the picker lists `back`, which `acme` has, and `notes`, which has no remote
- **THEN** each says why, and choosing it adds nothing

#### Scenario: The clone is cancelled
- **WHEN** the operator leads from the picker to cloning a URL and cancels
- **THEN** the picker is there as it was, and nothing was written

### Requirement: A space's menu says `Close space`
The item that closes a space SHALL read `Close space` in the menu of every space. A tab's SHALL
read `Close tab`.

#### Scenario: What the menu says
- **WHEN** the operator opens the menu of a free space, and then the one of a tab in it
- **THEN** the first has `Close space` and no `Close tab`, and the second has `Close tab`

### Requirement: Closing a space asks only when it would interrupt something
Closing a space SHALL ask first when an agent of it is working or has uncommitted
changes, naming those agents, what ends and what is kept. Otherwise it SHALL close at once.
It SHALL decide from what the sidebar has read, and wait on no repository. Every way of closing a space
SHALL ask alike.

#### Scenario: Nothing to lose
- **WHEN** the operator closes a space whose agents are idle with everything committed
- **THEN** it closes with no question

#### Scenario: Uncommitted work
- **WHEN** an agent there has uncommitted changes in a checkout of its own
- **THEN** the question names it and says the changes are shelved and the agent can be resumed from recent

#### Scenario: Declined
- **WHEN** the operator declines
- **THEN** nothing is closed and nothing ends

#### Scenario: A solution's space
- **WHEN** the space of the solution `acme` is closed
- **THEN** its directory, clones and record are as they were, and opening `acme` again makes its space

## MODIFIED Requirements

### Requirement: A space is a named group of agents
A space SHALL be a label and the agents and shells it holds, bound to no
directory. One opened on a solution SHALL remember which. Two
spaces MAY hold agents of one project, and one space MAY hold agents of several.
The projects a space works in SHALL be those its agent tabs, tabs launched with
a program rather than a shell, stand in; a shell's directory SHALL NOT count,
wherever it moved.

#### Scenario: One space, three projects
- **WHEN** the operator starts agents in `front`, `back` and `landing` from one space
- **THEN** the three agents are listed under that space, each running in its own directory

#### Scenario: Two spaces on one project
- **WHEN** two spaces each start an agent in the same project
- **THEN** both spaces keep their agent, and neither is merged into the other

#### Scenario: A shell does not make a project the space's
- **WHEN** a shell of a space with no agent `cd`s into `back`
- **THEN** the space works in no project, and resuming work of `back` does not land in it

#### Scenario: A space opened on a solution
- **WHEN** a space was opened on the solution `acme`
- **THEN** it is known as `acme`'s, and the projects it works in are still those its agents stand in
