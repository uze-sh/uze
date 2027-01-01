## Context

See proposal.md for why, and ADR-063. ADR-058 made a space a group of agents bound to no
directory. `add-dots` has the service that makes and brings a solution and clones its
projects, and `state/clones.json` says where each clone is. Closing a space sends
`CloseSpace` straight from `dispatch_menu_action` (`src/ui/orchestrator/tabs.rs`), with no
question.

## Goals / Non-Goals

**Goals:** several repositories worked in from one space; a way there from the space a person
already has, at no cost to it; no work interrupted by one press.

**Non-Goals:** the maestro (`add-maestro`); a list of changes across repositories (D4); an
atomic delivery across repositories; a space bound to a directory; a folder that is no
repository as context for a solution.

## Settled decisions

All decided by the operator, over a prototype of the workspace.

### D1. A solution is opened as a space, and the free space stays

A space stays what ADR-058 made it. One opened on a solution remembers which, by name: an
optional field, and a space created by its name behaves as today. So there are two modes, and
neither is the old one: a person who works in one project, or opens each agent by hand, loses
nothing.

Opening calls the same dots service as `uze dots add` and `uze install`, on a thread, and
shows each step, because cloning several repositories takes minutes and one failing must not
hide the rest. For a solution brought by URL, the step that clones its projects asks the folder,
filled in with one of the solution's name, once it is known which projects there are. A clone that is no longer where it was is a step that asks where it went.

`+ space` is where it starts, in a picker that takes the sidebar's column while it is open and
gives it back when it closes: a field that filters, a free space with the name typed first, the
solutions of this machine after it, and one row, `clone from URL…`. One already open says so, and
choosing it goes there. Enter does exactly what the lit row says: the
free space, unless the text is exactly the name of a solution. Typing part of a name never
opens one by surprise. With no solution on the machine, typing a name and Enter makes a free space, as today;
with nothing typed it has the name it would have today.

**Cloning is a dialog, decided by the operator.** The picker lists names, and an address is not
one. The row, or a URL pasted in the picker, opens a dialog with the URL, the name filled in from it
and editable, and where it will be saved. Cancelling goes back to the picker with nothing on disk.

**Adding a repository is a dialog with a folder picker in it, decided by the operator.** Names of
solutions are short and few, and fit the sidebar's column. Paths are long, and do not. The picker
filters folders as the one of a new agent does. A folder that is no repository is only walked
through. A repository already in this solution, or in another, says so and cannot be added, and so
does one with no remote. A URL is cloned from there, in the dialog above with the folder to clone
into in it, and cancelling goes back to the picker. `add` and Settings open the same one.

For the picker itself the operator chose the column over a dialog. The choosing of a directory already took it once
(`27fe9218`, `10623f48`), for a reason that holds here: two lists in one column leave no telling
which one is being filtered. Its column, selection, window and keys are
reused. Its list is new, since the one of `root_picker.rs` filters paths. The picker of folders in the
dialog of `add` is that component whole.

Every word a person reads says `dots`. *Solution* is a word of these documents (ADR-063).

### D2. A free space makes a solution, and stays

Nobody starts from nothing: the person has a space with agents in several projects. The row
`New dots from space…` opens a short centred dialog with the name, filled in with the space's,
and the repositories its agents work in. One that cannot enter is listed with the reason: no
remote, or already in another solution (`add-dots`, D4).

The solution is born as a new space above the old one. Agents already running were launched
under other settings and instructions, so moving them would change what they are in the middle
of their work. They stay, editable, with their checkouts and shells, and the person closes that
space when they like. A space with no agents has nothing to keep apart, and becomes the
solution's.

The projects' current settings are copied as `retire-agents-yaml` R4 carries them, shown
before they are written. No clone moves and nothing is committed.

**One thing does change for the old space.** A project's rules and settings follow the project
and not the space, so an agent started there *afterwards*, in a project that entered the
solution, is given the solution's. The dialog says so, and D3 shows it.

### D3. What a space or an agent belongs to is written beside its name

Two spaces may have the same name after D2, and a space's mode decides what its `new` does. So
the word `dots` stands beside the name everywhere one is named: the sidebar, the focused
layout's control and its menu, a dialog's subtitle. In a free space, the Settings of a project a
solution declares name that solution in full. The agent's row says `dots` beside the project
where it fits, and nothing relies on it: the row is narrow, and the project's name comes first.

*Alternative:* a symbol. It was drawn first, and has to be learned.

### D4. Changes are read from the row that is selected

Each agent has its checkout, its status and its diff on the strip, and the review opens on it.
The same holds in a solution. A list of the changes of every repository was specified here and
is not built: it repeats the sidebar, where each agent already shows its project and its mark,
and it needs rules of its own for changes nobody is named for.

What an agent changes outside its checkout is not shown, which includes a repository no
solution declares. *Rejected:* observing what each agent touches. It needs a hook per harness,
each with its own gaps, a trust answer given on the person's behalf in Codex, and contents
copied before each write, and no mechanism of the kernel does it on every platform. It was
measured on 2026-10-10: a hook could be added to one launch on all four harnesses, and on none
did it see a file written by a shell command.

### D5. Closing a space asks when it would interrupt something

It asks when an agent there is working or has changes not committed, and for nothing else. The
sidebar's own reading is used, so nothing waits on Git. Otherwise it closes at once, as today. The question names those agents and says what is kept:

- commits and branches, where they are;
- uncommitted changes of an isolated agent, shelved as when any agent ends (ADR-062), and those
  made in the clone, untouched in the clone;
- each conversation, to be resumed from recent;
- a solution, with its directory, its clones and its record: closing its space closes nothing of
  it, and it is opened again from `+ space`. What its maestro and workers do then is
  `add-maestro`'s.

Shells and what runs in them end, and the question says that too. Every way of closing a space
goes through it, and the last one closed is replaced as today.

The item in a space's menu reads `Close space`, in a free space and in a solution's. Today it reads
`Close tab`, because both menus share one action. A tab keeps `Close tab`.

### D6. Specs are a pointer

A team writes its product's specs in the solution or in one of its projects, and both are
directories. `specs:` names them. Nothing is copied and nothing is merged.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

### R1. Opening a solution already open goes to its space

One solution does not become two lists of the same work.

### R2. Making a solution leaves its name to the person when it is taken

The name filled in may belong to another solution. The dialog says so beside the field and does
not choose another by itself.

## Order

After `retire-agents-yaml`, whose settings are copied, and `add-dots`, whose record says where
each clone is. **No release is cut from this delivery until `ask-finished-workers` lands.**
`add-maestro` gives a solution's space its maestro and puts `add` in the place of `new`, and
`ask-finished-workers` lets a worker that finished or was interrupted go on. Until `add-maestro`, in `main` only, such a
space has `new` as a free one has, and nothing is built for it. `sign-delivered-commits` may land in
the same stretch.

## Diagrams

`workspace-components.mmd` gains the opening and the making of a solution.

## Candidate ADRs

None: ADR-058 and ADR-063 decide it.

## Risks / Trade-offs

- [A person expects the old space to become the solution] → the dialog says its agents stay as
  they are, and the new space stands right above it.
- [An agent started in the old space follows the solution] → D2 and D3.
- [Two spaces show agents in one project] → ADR-058 allows it, and each agent has its checkout.
- [A question on closing is answered without reading] → it is asked only when something would be
  interrupted.

## Migration Plan

The solution a space was opened on is an additive field of the persisted workspace, read by
its ladder. An older build ignores it.

## Open Questions

None that block the work.
