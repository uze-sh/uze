## Purpose
Reads what the operator typed in the sessions their harnesses already
record, and turns what repeats into findings the operator accepts, so that
agents on every harness come to know how this person works and what keeps
stopping them.

## ADDED Requirements

### Requirement: Only what the operator typed is read
The system SHALL read, from each harness's own session records, only the
text a person typed. Tool results, subagent turns, text the harness or uze
injected, and every launch no person typed SHALL be left out, and the
outcome SHALL count what was left out by reason.

#### Scenario: A subagent's turn
- **WHEN** a session record holds a turn written to a subagent by its parent
- **THEN** that turn is not read as the operator's

#### Scenario: A launch no person typed
- **WHEN** a session was started by a script or a test with a prompt no person typed
- **THEN** nothing in it is read, and the outcome counts it as left out

### Requirement: Session records stay where the harness keeps them
The system SHALL NOT copy a session record or any message from one. It
SHALL keep only findings, their counts, and the point each record was read
up to. A record already read SHALL NOT be read again.

#### Scenario: A second run
- **WHEN** learning runs twice with no new session in between
- **THEN** the second run reads no record and changes no finding

#### Scenario: What is kept
- **WHEN** learning has run over a session
- **THEN** no file uze keeps holds a message from that session

### Requirement: What repeats is a finding of one of three kinds
A finding SHALL be a preference, when the operator corrects how an agent
answers; a procedure, when the operator gives the same order after the
work; or a friction, when the operator reports having done what the agent
could not. A finding SHALL have exactly one kind.

#### Scenario: A preference
- **WHEN** the operator asks for shorter answers in several sessions
- **THEN** one preference is found

#### Scenario: A friction
- **WHEN** the operator tells agents in several sessions that a credential is unlocked and to go on
- **THEN** one friction is found, and no preference or procedure

### Requirement: A finding carries its evidence
Every finding SHALL state how many messages and how many sessions it was
found in, on which harnesses, and the dates of the first and the last.
Evidence SHALL be presented to the operator and SHALL grant a finding
nothing.

#### Scenario: Evidence is shown
- **WHEN** a finding is presented to the operator
- **THEN** it names its count of messages, of sessions, its harnesses and its date range

### Requirement: Nothing is applied until the operator accepts it
A preference or a procedure SHALL reach agents only as a machine-scope
memory fact, and only once the operator accepts it as such a fact is
accepted. A finding the operator discards SHALL NOT be proposed again.

#### Scenario: Accepting a preference
- **WHEN** the operator accepts a proposed preference
- **THEN** it is a machine-scope fact, and every agent launched afterwards is given its index entry

#### Scenario: Discarding
- **WHEN** the operator discards a finding and learning runs again over new sessions that repeat it
- **THEN** it is not proposed again

### Requirement: A friction is an item to fix, never an instruction
A friction SHALL NOT be given to any agent as a fact. It SHALL be kept as
an open item with its evidence until the operator marks it fixed or
discards it.

#### Scenario: A friction is found
- **WHEN** a friction is found
- **THEN** no agent's context names it, and the operator is shown it as an open item

### Requirement: A fixed friction keeps being counted
Once the operator marks a friction fixed, the system SHALL keep counting
it in the sessions read afterwards, and SHALL report either that it was
not seen again or that it came back, with the count since.

#### Scenario: It stays fixed
- **WHEN** a friction is marked fixed and the sessions read afterwards do not repeat it
- **THEN** it is reported as not seen since the day it was marked

#### Scenario: It comes back
- **WHEN** a friction is marked fixed and a later session repeats it
- **THEN** it is reported as open again, with the count since it was marked

### Requirement: A finding holds no secret
A finding SHALL pass the refusal machine memory applies to a fact before
it is kept or shown: one holding a provider credential shape SHALL be
dropped, naming the shape and never the value.

#### Scenario: A token the operator pasted
- **WHEN** a repeated message holds a provider token
- **THEN** no finding holds the token, and the outcome names the shape

### Requirement: The operator reads and erases what was learned
The system SHALL list every finding with its kind, its state and its
evidence, and SHALL erase one, or all, when the operator asks. Erasing all
SHALL also forget the point each record was read up to.

#### Scenario: Erasing everything
- **WHEN** the operator erases all findings
- **THEN** no finding, count or reading point remains, and accepted machine facts are left as they are

### Requirement: The first reading names what is read and by whom
Before the first reading, the system SHALL name each harness whose records
will be read and the harness whose agent reads them, and SHALL read nothing
until the operator agrees. The operator SHALL be able to leave any harness
out, and the choice SHALL be kept and changeable.

#### Scenario: The first reading
- **WHEN** learning is started for the first time on a machine with four harnesses
- **THEN** the four are named with the harness that will read them, and no record is read before the operator agrees

#### Scenario: A harness left out
- **WHEN** the operator leaves one harness out
- **THEN** its records are never read, and every outcome names it as left out by choice

### Requirement: A harness that cannot answer degrades alone
Learning SHALL read every detected harness the same way. A harness whose
records cannot be read SHALL be reported as not read, and SHALL NOT stop
the others.

#### Scenario: One harness unreadable
- **WHEN** one harness's records cannot be read
- **THEN** the findings come from the others, and the outcome names the harness that was not read
