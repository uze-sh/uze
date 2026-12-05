## Purpose

A maestro is one coordinating agent that starts other agents on demand, one
per repository and task, so the operator describes a problem once instead
of forming a team by hand.

## ADDED Requirements

### Requirement: A maestro runs in the preset's root and is not isolated
The agent a preset space starts SHALL be a maestro: it runs in the preset's
root with no checkout, no branch and no delivery of its own, and SHALL be
given the map of the declared repositories. It SHALL NOT edit a clone.

#### Scenario: The maestro starts in the root
- **WHEN** an agent is started in a space created from a dots
- **THEN** it runs in the dots' root and no checkout is created for it

#### Scenario: A single project is a preset
- **WHEN** a space is created from a project root that declares no `repos:`
- **THEN** the maestro runs there and that project is the only repository it can spawn into, named by its directory

### Requirement: A maestro starts an agent with one verb
`uze agent spawn --repo <name> --task <text>` SHALL start an agent in the
named repository. It SHALL be refused outside a maestro and from an agent
that was itself spawned. It takes no role: what the agent is for is its
task.

#### Scenario: A spawn
- **WHEN** a maestro runs `uze agent spawn --repo back --task "bump the client"`
- **THEN** an agent starts for `back` with that task

#### Scenario: A spawned agent cannot spawn
- **WHEN** an agent a maestro spawned runs `uze agent spawn`
- **THEN** it is refused, saying only a maestro may

### Requirement: A spawned agent is isolated like any agent UZE isolates
A spawned agent SHALL be placed in a checkout of its own on a branch of its
own, cut from the repository's target unless `--from <ref>` names another
start. Where no checkout can be made, the spawn SHALL be refused with the
reason, unless `--no-checkout` was given, which SHALL start it in the clone
with no branch and no delivery.

#### Scenario: A writer is isolated
- **WHEN** an agent is spawned for `back` with no other option
- **THEN** it works in a checkout of `back` on a new branch, and the clone is untouched

#### Scenario: A tester starts from another agent's branch
- **WHEN** an agent is spawned with `--from` naming a developer's branch
- **THEN** it works in a checkout cut from that branch, on a branch of its own

#### Scenario: A directory that is not a repository
- **WHEN** a spawn names a repository that is not a Git working tree and `--no-checkout` was not given
- **THEN** nothing starts and the reason says it cannot be isolated

### Requirement: A spawned agent opens beside its maestro and is not its child
A spawned agent SHALL open in the space its maestro is in, SHALL run with the
maestro's harness unless `--harness` names another, and SHALL NOT be the
maestro's child: ending the maestro SHALL leave it running.

#### Scenario: The maestro ends
- **WHEN** a maestro ends while two spawned agents run
- **THEN** both keep running in the same space

### Requirement: Spawning is bounded by a cap per dots
The system SHALL refuse a spawn that would pass `max_spawned`, counting the
agents spawned in that dots that have a live pane, and the refusal SHALL
name the cap and the count. The cap SHALL be checked before a slot is asked
for.

#### Scenario: The cap holds
- **WHEN** `max_spawned` is three, three spawned agents are live and another is spawned
- **THEN** it is refused, naming the cap and the three

### Requirement: The first spawn needs the operator's grant
A maestro's first spawn in a dots SHALL need the operator's grant, asked in
the client and kept for that dots. An agent SHALL NOT be able to grant it,
and with no client running the spawn SHALL be refused saying where to grant.

#### Scenario: The first spawn asks
- **WHEN** a maestro spawns for the first time in a dots
- **THEN** the client asks the operator, and nothing starts until they grant

#### Scenario: No client
- **WHEN** a spawn is made with no workspace client running and no grant
- **THEN** it is refused, saying the grant is given in the workspace
