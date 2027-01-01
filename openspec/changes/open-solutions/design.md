## Context

See proposal.md for why, and ADR-063. ADR-058 made a space a group of agents bound to no
directory. `add-dots` has the service that brings a solution and clones its projects, and
`state/clones.json` says where each clone is. UZE already records every checkout it makes
and the agent it is for, and the overview's Worktrees section shows those of one project.

## Goals / Non-Goals

**Goals:** several repositories worked in from one space; their changes in one list;
nothing asked of an agent about another's work.

**Non-Goals:** finding changes outside the declared projects (D5); the maestro (`add-maestro`); an atomic delivery across repositories; a space
bound to a directory.

## Settled decisions

### D1. A solution is opened as a space

A space stays what ADR-058 made it: a solution's projects are wherever each person cloned
them, so there is no folder to bind it to. A space opened on a solution remembers which one,
by name. That is an optional field and not a kind, and a space created by its name behaves as
today.

Opening calls the same dots service as `uze dots add` and `uze install`, on a thread, and
shows each step, because cloning several repositories takes minutes and one failing must not
hide the rest. For a solution brought by URL it asks the folder to clone into, as the command
does.

A new agent in that space is offered the solution's projects first. Any other directory can
still be typed.

### D2. Delivery stays per repository

No atomic delivery across repositories is offered, and none is suggested by the list.

### D3. Specs are a pointer

A team writes its product's specs in the solution or in one of its projects, and both are
directories. `specs:` names them. Nothing is copied and nothing is merged.

### D4. Changes are read from the checkouts UZE knows

The question in a space over `back` and `front` is what each repository is waiting for. The
list answers it from what is already recorded: for each declared project with a clone on
this machine, UZE's checkouts of it and the clone itself. The solution's own repository is
there too, since a maestro writes its specs in it, and like a clone it names no agent. A
clone the record names and that is not there is shown as missing, with the way to say where it
went: left out, its project would look as if nothing was waiting. Git measures each. Nothing
observes an agent. Outside a solution it covers UZE's checkouts of the repositories the
space works in, as the Worktrees section does today for one.

It is grouped by repository and then by checkout. The entry is the checkout, because a
branch, a state and a delivery belong to a checkout.

A change is the checkout's agent's. In the clone itself, or in a checkout more than one
agent works in, no agent is named: Git does not say who wrote, and a guess would send a
request to the wrong agent.

### D5. What an agent changed elsewhere is not shown

Decided by the operator. Changes an agent makes in a repository no solution declares, or
outside any repository, are not listed. Three smaller cases follow from D4:

- a change written by path into another project's clone is listed there, with no agent;
- one written by path into another agent's checkout is listed as that agent's;
- a worktree a person made by hand is not listed.

It is accepted because the projects a team works on are declared, and UZE knows every
checkout it made of them. An agent working elsewhere keeps its own row and code
surface. A repository that matters often enough to be missed is added to the solution.

*Rejected:* observing what each agent touches. It needs a hook per harness, each with its
own gaps, a trust answer given on the person's behalf in Codex, and contents copied before
each write, and no mechanism of the kernel does it on every platform.

It was measured on 2026-10-10: a hook could be added to one launch on all four harnesses,
and on none did it see a file written by a shell command. Watching from the kernel failed
on WSL2, or broke `sudo` and debuggers, and asks for an entitlement or an administrator on
macOS and Windows.

## Decisions marked for review

Proposed, and never explicitly confirmed by the operator.

### R1. The checkout's agent answers for it

The agent a checkout was made for holds the reason for the change, so the commit, the
conflict and the failed check are its to answer, and it is resumed if it ended. An agent is
never asked about another's work.

Where no agent is named, UZE offers to start one in that directory and sends it nothing: in
the clone the branch is the operator's, and `status-actions` sends no instruction there. The
person says what they want done. The clone is not delivered from the list either.

*Alternatives:* a commit by UZE from the list (a message with no reason behind it); a new agent
for every commit (pays for reading the change again, which is worth it only where nobody
holds the reason).

### R2. Opening a solution already open goes to its space

One solution does not become two lists of the same work.

## Order

After `retire-agents-yaml`, whose settings say how each repository is delivered, and
`add-dots`, whose record says where each clone is.

## Diagrams

`workspace-components.mmd` gains the opening of a solution and the list by repository; `agent-lifecycle.mmd` gains the
resume that carries an instruction.

## Candidate ADRs

None: ADR-058 and ADR-063 decide it.

## Risks / Trade-offs

- [Resuming an agent to ask for a commit costs a turn of a long conversation] → it happens on
  the operator's click, never on its own.
- [An agent started in the clone leaves changes that name nobody] → in a solution that happens
  only where `worktree: manual` was declared (`retire-agents-yaml`, D5).
- [A change with no agent named looks like a fault] → the entry says it is the clone, or
  names how many agents share the checkout.
- [Every checkout of a solution measured at once] → each is measured on a thread and arrives
  on its own, as the sidebar's are.

## Migration Plan

The solution a space was opened on is an additive field of the persisted workspace, read by
its ladder. An older build ignores it.

## Open Questions

None that block the work.
