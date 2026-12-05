## Purpose

An agent that starts other agents needs one grammar for it: `work` is about
the agent's own work and speaks upward, to whoever started it; `team` is
about the agents it started and speaks downward. A maestro uses it to start
agents across projects and read what they report.

## ADDED Requirements

### Requirement: A maestro runs in the preset's root and is not isolated
The agent a preset space starts SHALL be a maestro: it runs in the preset's
root with no checkout, no branch and no delivery of its own, and SHALL be
given the map of the declared projects. It SHALL NOT edit a clone.

#### Scenario: The maestro starts in the root
- **WHEN** an agent is started in a space created from a dots
- **THEN** it runs in the dots' root and no checkout is created for it

#### Scenario: A single project is a preset
- **WHEN** a space is created from a project root that declares no `projects:`
- **THEN** the maestro runs there and that project is the only one it can add an agent to, named by its directory

### Requirement: `uze agent team add` starts an agent in one of two relations
`uze agent team add --task <text>` SHALL take exactly one of `--project
<name>`, which starts an independent agent in that project, or `--here`,
which starts a child in the caller's own checkout, cut from its commit. The
first SHALL be refused outside a maestro and from an agent a maestro
started; the second SHALL be refused for an agent without a checkout of its
own. The task SHALL be given with the launch.

#### Scenario: An independent agent
- **WHEN** a maestro runs `uze agent team add --project back --task "bump the client"`
- **THEN** an agent starts in `back` with that task, on a branch of its own

#### Scenario: A child in my checkout
- **WHEN** an isolated agent runs `uze agent team add --here --task "write the parser"`
- **THEN** a child starts in a checkout cut from the caller's commit, recorded as the caller's child

#### Scenario: Neither or both relations
- **WHEN** `uze agent team add` is run with no relation, or with both
- **THEN** it exits with a usage error naming `--project` and `--here`

#### Scenario: An agent a maestro started cannot add a project agent
- **WHEN** an agent a maestro started runs `uze agent team add --project back`
- **THEN** it is refused, saying only a maestro may

### Requirement: An agent added to a project is isolated like any agent UZE isolates
An agent added with `--project` SHALL be placed in a checkout of its own on
a branch of its own, cut from the project's target unless `--from <ref>`
names another start. Where no checkout can be made, it SHALL be refused with
the reason, unless `--no-checkout` was given, which SHALL start it in the
clone with no branch and no delivery.

#### Scenario: A writer is isolated
- **WHEN** an agent is added for `back` with no other option
- **THEN** it works in a checkout of `back` on a new branch, and the clone is untouched

#### Scenario: A tester starts from another agent's branch
- **WHEN** an agent is added with `--from` naming a developer's branch
- **THEN** it works in a checkout cut from that branch, on a branch of its own

#### Scenario: A directory that is not a repository
- **WHEN** a project that is not a Git working tree is named and `--no-checkout` was not given
- **THEN** nothing starts and the reason says it cannot be isolated

### Requirement: An independent agent opens beside its maestro and is not its child
An agent added with `--project` SHALL open in the space its maestro is in,
SHALL run with the maestro's harness unless `--harness` names another, and
SHALL NOT be the maestro's child: ending the maestro SHALL leave it running,
and its work SHALL be delivered by the operator.

#### Scenario: The maestro ends
- **WHEN** a maestro ends while two agents it added run
- **THEN** both keep running in the same space

### Requirement: Adding project agents is bounded by a cap per dots
The system SHALL refuse an `add --project` that would pass `max_spawned`,
counting the agents added in that dots that have a live pane, and the refusal
SHALL name the cap and the count. The cap SHALL be checked before a slot is
asked for.

#### Scenario: The cap holds
- **WHEN** `max_spawned` is three, three such agents are live and another is added
- **THEN** it is refused, naming the cap and the three

### Requirement: A maestro's first addition needs the operator's grant
A maestro's first `add --project` in a dots SHALL need the operator's grant,
asked in the client and kept for that dots. An agent SHALL NOT be able to
grant it, and with no client running it SHALL be refused saying where to
grant.

#### Scenario: The first addition asks
- **WHEN** a maestro adds an agent for the first time in a dots
- **THEN** the client asks the operator, and nothing starts until they grant

#### Scenario: No client
- **WHEN** an addition is made with no workspace client running and no grant
- **THEN** it is refused, saying the grant is given in the workspace

### Requirement: `uze agent work done` leaves the result for whoever started the agent
`uze agent work done "<summary>"` SHALL record the summary on the calling
agent's work, bounded in bytes, and mark the work done for the agent that
started it. A later call SHALL replace the earlier one. It SHALL type nothing
into any pane.

#### Scenario: An agent reports its result
- **WHEN** an agent a maestro started runs `uze agent work done "bumped the client, tests green"`
- **THEN** the summary is recorded on its work and shown as done to the maestro

#### Scenario: A summary over the bound
- **WHEN** the summary exceeds the byte bound
- **THEN** it is refused, naming the bound, and nothing is recorded

### Requirement: `uze agent team list` and `show` read only what the caller started
`uze agent team list` SHALL list the agents the caller started, of either
relation, with their project, branch, state and, for a child, the commits the
caller's branch lacks. `uze agent team show <id>` SHALL add the summary the
agent left. An agent SHALL NOT read one it did not start.

#### Scenario: A maestro reads its team
- **WHEN** a maestro with two agents runs `uze agent team list`
- **THEN** both are listed with project, branch and state

#### Scenario: Reading another agent's
- **WHEN** an agent runs `uze agent team show` with the identifier of an agent it did not start
- **THEN** it is refused and nothing is shown

### Requirement: `uze agent team merge` brings a child's work back
`uze agent team merge <id>` SHALL bring a child's commits onto the caller's
branch as the join of a subagent checkout does, and SHALL be refused for an
independent agent, saying the operator delivers it.

#### Scenario: A child is merged
- **WHEN** an agent merges a child whose branch has commits its own branch lacks
- **THEN** its branch gains them and the child's checkout is given back

#### Scenario: An independent agent is not merged
- **WHEN** a maestro runs `uze agent team merge` for an agent added with `--project`
- **THEN** it is refused, saying the operator delivers that agent's work

### Requirement: A running agent is not messaged
No verb of the agent grammar SHALL type into another agent's pane. What one
agent leaves another SHALL be read by the reader when it asks, through
`team list` and `team show`.

#### Scenario: No follow-up is typed
- **WHEN** a maestro wants an agent it added to change course
- **THEN** no verb sends it text, and the maestro adds another agent or waits for `work done`
