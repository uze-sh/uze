## Purpose

A team shapes what an agent may do, and what it is called, in one neutral
declaration that UZE carries to each harness in that harness's own terms,
and says plainly where a harness cannot carry it.

## ADDED Requirements

### Requirement: A portable agent may declare a nickname and permissions in its frontmatter
A portable agent's frontmatter MAY add `nickname` and `permissions` (`allow`,
`deny`, `otherwise`) to the fields `portable-agents` defines. UZE SHALL read
them and SHALL NOT project them into any harness file. A malformed
`permissions` or `nickname`, or `permissions` inside a `harness:` block,
SHALL refuse the agent, naming the file and the key. Other fields keep the
rules of `portable-agents`.

#### Scenario: A malformed permissions block
- **WHEN** `permissions` holds a key outside `allow`, `deny` and `otherwise`
- **THEN** the agent is refused, naming the file and the key

#### Scenario: Existing agents are unchanged
- **WHEN** a portable agent declares neither field
- **THEN** it is read, projected and started as before, with no permissions policy added

### Requirement: A nickname is what the operator sees, and is bounded
Wherever the client shows an agent it SHALL show the nickname when there is
one, else the label `portable-agents` gives it; references and audit SHALL
use that label. A nickname SHALL be one to forty printable characters with
no control character.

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
A degraded rule SHALL mean not enforced by that harness: it SHALL be listed
for the operator to accept before the launch, and SHALL NOT be presented as
a limit.

#### Scenario: A harness with no per-launch command rules
- **WHEN** the policy denies a shell command pattern for a harness that has no such rule at launch
- **THEN** the rule is listed as degraded for that harness, naming what limits it, and the launch asks the operator to accept it

### Requirement: What the role did not foresee goes to whoever it names
An action neither allowed nor denied SHALL end as waiting, and a question
the agent asks with `work waiting` SHALL be routed the same way.
`otherwise` SHALL say who answers: `maestro` or `operator` (the default). The
action SHALL be taken from the harness's denial where it reports one, and
otherwise shown as the agent's own claim. An answer is text and SHALL NOT
widen the role.

#### Scenario: The operator keeps the question
- **WHEN** an action outside the role is attempted and `otherwise` is `operator`
- **THEN** the agent waits and only the operator's answer resumes it

#### Scenario: An answer does not grant
- **WHEN** an answer says to run an action the role denies
- **THEN** the resumed turn meets the same refusal, and only a change to the role, with its approval, permits it

### Requirement: A role's permissions are approved by what they say
The operator's approval SHALL be keyed on a digest of the normalized `allow`,
`deny` and `otherwise`, so a change from any origin (a pull, a plugin update,
an edit) asks again before the next launch that uses it. A maestro SHALL NOT
write under `.agents/`. The approval SHALL list each rule a harness carries
only degraded.

#### Scenario: A change of any origin asks again
- **WHEN** an `allow` is added to a role by a pull, an update or an edit
- **THEN** the next launch asks for approval first, whatever its origin

### Requirement: An operating-system sandbox is optional and never assumed
The policy SHALL work with no operating-system sandbox installed. Where a
harness can add one, UZE SHALL report it as an addition and SHALL NOT treat a
command pattern as a security boundary.

#### Scenario: No sandbox installed
- **WHEN** the machine has no sandbox helper
- **THEN** agents still start under the policy and the report says no sandbox is in force
