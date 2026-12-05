## Purpose

Roles let a team say, once, what an agent started for a purpose is given
and allowed, and let one maestro start such agents on demand instead of the
operator forming a team by hand.

## ADDED Requirements

### Requirement: A role is a file
A role SHALL be `.agents/roles/<name>.md`: prose for the agent, and
frontmatter that may hold `harness`, `access` and `context`. A key the
schema does not know SHALL be refused, naming the file and the key. A role
the dots does not hold SHALL NOT exist.

#### Scenario: A role is read
- **WHEN** `.agents/roles/qa.md` sets `access: review`
- **THEN** an agent spawned as `qa` has the review profile

#### Scenario: A mistyped key is an error
- **WHEN** a role writes `acess: write`
- **THEN** the role is refused and the message names the file and `acess`

### Requirement: The access profile decides where an agent stands
A role's access SHALL decide placement. `write` SHALL give the agent a
checkout of its own on a branch of its own, with delivery. `review` SHALL
give it a checkout at a named ref, with no branch and no delivery. `read`
SHALL start it in the dots' clone with no checkout. The default SHALL be
`read`.

#### Scenario: A writer is isolated
- **WHEN** a `write` agent is spawned for `back`
- **THEN** it works in a checkout of `back` on a new branch, and the clone is untouched

#### Scenario: A reviewer stands at the author's branch
- **WHEN** a `review` agent is spawned at the branch a `write` agent produced
- **THEN** it works in a checkout of that branch and can commit nothing to it

#### Scenario: A reader creates nothing
- **WHEN** a `read` agent is spawned
- **THEN** no checkout and no branch are created

### Requirement: A spawned writer is never placed without isolation
An agent spawned with `write` access SHALL NOT start where it cannot be
isolated: when no checkout can be made the spawn SHALL be refused with the
reason, and no setting SHALL turn isolation off for it. An agent the
operator starts by hand keeps its existing choice.

#### Scenario: No checkout can be made
- **WHEN** `back` is not a Git repository and a `write` agent is spawned for it
- **THEN** nothing starts and the reason says `back` cannot be isolated

### Requirement: A role's context scope bounds what the agent is told
A role's `context` SHALL be `project` or `workspace`, defaulting to
`project`. A `project` agent SHALL be given the context of the one
repository it acts in; a `workspace` agent SHALL also be given the map of
the declared repositories.

#### Scenario: A developer knows one project
- **WHEN** a `dev` role with the default context is spawned for `back`
- **THEN** it is not told what `front` or `landing` hold

### Requirement: A repository entry may limit its roles
When a repository entry lists `roles`, only those roles SHALL be spawned
there.

#### Scenario: A role outside the list
- **WHEN** `repos.infra` lists `roles: [dev]` and a `po` is spawned for `infra`
- **THEN** the spawn is refused and the message names the roles `infra` allows

### Requirement: A maestro runs in the dots root and is not isolated
A maestro SHALL be an agent started in the dots root with no checkout, no
branch and no delivery of its own. It SHALL be told the dots' declared
repositories and roles. It SHALL NOT edit a clone.

#### Scenario: The maestro starts in the root
- **WHEN** a maestro is started in a dots
- **THEN** it runs in the dots root and no checkout is created for it

### Requirement: A maestro spawns agents through one verb, bounded
A maestro SHALL start an agent with `uze agent spawn`, naming a repository,
a role and a task. The first spawn of a maestro SHALL need the operator's
grant. A spawn that would pass the cap on live spawned agents SHALL be
refused with the cap and the count.

#### Scenario: The first spawn asks
- **WHEN** a maestro runs `uze agent spawn` for the first time
- **THEN** the operator is asked, and nothing starts until they grant it

#### Scenario: The cap holds
- **WHEN** the cap is three, three spawned agents are live and the maestro spawns another
- **THEN** it is refused, naming the cap and the three
