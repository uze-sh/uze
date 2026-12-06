## Purpose

A team shapes what an agent may do, and what it is called, in one neutral
declaration that UZE carries to each harness in that harness's own terms,
and says plainly where a harness cannot carry it.

## ADDED Requirements

### Requirement: A portable agent may declare a nickname and permissions in its frontmatter
A portable agent's frontmatter SHALL accept `name`, an id that does not
change, `nickname`, what the operator calls it, and `permissions` with
`allow`, `deny` and `otherwise`. An unknown field SHALL be refused, naming
the file and the field, and the agent SHALL NOT start.

#### Scenario: A misspelled key
- **WHEN** the frontmatter has `permisions:`
- **THEN** the agent is refused, naming the file and the key

### Requirement: A nickname is what the operator sees, and is bounded
Wherever the client shows an agent it SHALL show the nickname when there is
one, else the `name`; references and audit SHALL use the `name`. A nickname
SHALL be one to forty printable characters with no control character.

#### Scenario: A nickname with an escape
- **WHEN** a nickname holds a terminal escape sequence
- **THEN** the file is refused and nothing is drawn from it

### Requirement: Permissions use one vocabulary for every harness
`allow` and `deny` SHALL name tools in UZE's vocabulary (shell with command
patterns, file read, file edit, and writing outside the checkout). A `deny`
SHALL win over an `allow`. A name outside the vocabulary SHALL be refused.

#### Scenario: Deny wins
- **WHEN** a command matches an `allow` pattern and a `deny` pattern
- **THEN** it is denied

### Requirement: Each harness carries the policy natively, and UZE reports how well
For each harness UZE SHALL translate the policy into that harness's own
mechanism and report, per rule, whether it is carried natively or degraded.
A rule a harness cannot carry SHALL be reported degraded and SHALL NOT
become a permission that was not given.

#### Scenario: A harness with no per-launch command rules
- **WHEN** the policy denies a shell command pattern for a harness that has no such rule at launch
- **THEN** the rule is reported degraded for that harness, naming what limits it

### Requirement: What the role did not foresee goes to whoever it names
An action neither allowed nor denied SHALL end as waiting with the exact
action, and `otherwise` SHALL say who answers: `maestro`, or `operator`
(the default). A maestro SHALL NOT answer what the role sends to the
operator, and an answer SHALL NOT widen the role.

#### Scenario: The operator keeps the question
- **WHEN** an action outside the role is attempted and `otherwise` is `operator`
- **THEN** the agent waits and only the operator's answer resumes it

### Requirement: A role's permissions are approved like a command
A change to a role's `allow`, `deny` or `otherwise` that arrives with a pull
SHALL ask for the operator's approval again before the next launch that uses
it, as a changed command does.

#### Scenario: A pull widens an allow
- **WHEN** a pull adds an `allow` to a role
- **THEN** the next launch asks for approval first

### Requirement: An operating-system sandbox is optional and never assumed
The policy SHALL work with no operating-system sandbox installed. Where a
harness can add one, UZE SHALL report it as an addition and SHALL NOT treat a
command pattern as a security boundary.

#### Scenario: No sandbox installed
- **WHEN** the machine has no sandbox helper
- **THEN** agents still start under the policy and the report says no sandbox is in force
