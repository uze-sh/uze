## ADDED Requirements

### Requirement: Delivered commits are signed where the person signs
Where Git's effective `commit.gpgsign` asks for signatures, UZE SHALL deliver no commit without
one. After the gate and before the push or merge, it SHALL write again, with the person's
signature, each commit that has none and each one above it, keeping its tree, message, author,
date and parents. Every other commit SHALL stay as it is. Only a delivery SHALL sign.

#### Scenario: The branch is already on its target
- **WHEN** signing is on and an agent's two unsigned commits sit on the target's tip
- **THEN** both are signed before the push

#### Scenario: Already signed
- **WHEN** every commit of the branch carries a signature and the target did not move
- **THEN** the commits delivered are the ones the agent made

#### Scenario: Signed commits below an unsigned one
- **WHEN** a commit somebody else signed is followed by an unsigned one
- **THEN** the first keeps its signature, and only what follows is signed

#### Scenario: A merge
- **WHEN** a branch on its target holds an unsigned merge with content of its own
- **THEN** it is delivered as a signed merge with the same content

#### Scenario: Following the target
- **WHEN** a branch with an unsigned commit is brought up to its target outside a delivery
- **THEN** the key is not asked for, and its commits stay unsigned until it is delivered

#### Scenario: Signing is off
- **WHEN** Git's effective `commit.gpgsign` is off, as where the repository sets it to `false`
- **THEN** the commits are delivered as they are

### Requirement: A delivery that cannot sign delivers nothing
Where a signature cannot be made, UZE SHALL deliver nothing, leave the branch and its checkout as
they are and the work ready, and report why with a next step. Its wait for a key SHALL be bounded.
It SHALL deliver nothing, and keep what the agent did, where the branch moved meanwhile. A commit
that signing would change SHALL be named and not written again.

#### Scenario: The key does not answer
- **WHEN** the person's key cannot sign at delivery, or does not within the bound
- **THEN** nothing is pushed, no rebase is paused, and the reason names signing

#### Scenario: A passphrase on a terminal
- **WHEN** the key would ask for its passphrase on a terminal
- **THEN** the delivery ends with that reason and says to unlock the key first

#### Scenario: The agent commits while the key is waited for
- **WHEN** an agent commits on its branch before the signed commits replace it
- **THEN** its commit is kept, nothing is delivered, and the reason says to deliver again

#### Scenario: The agent commits while the gate runs
- **WHEN** an agent commits on its branch while the gate runs, with signing on or off
- **THEN** its commit is kept, nothing is delivered, and the reason says to deliver again

#### Scenario: The push fails after signing
- **WHEN** the signed commits cannot be pushed
- **THEN** the branch is back on the commits it held, and a later delivery can still land

#### Scenario: The agent edits while the key is waited for
- **WHEN** an agent stages, edits or adds files during the wait
- **THEN** they are as it left them, whether or not the signature is made

#### Scenario: A merged signed tag
- **WHEN** an unsigned commit holds the signature of a tag it merged
- **THEN** nothing is delivered, and the reason names the commit

### Requirement: A rebase paused on no file is not called a conflict
Recents SHALL NOT call a conflict a rebase paused in an agent's checkout with no file in conflict.

#### Scenario: A rebase the agent paused
- **WHEN** an agent's rebase is paused with no file in conflict
- **THEN** its entry reads `rebase paused`
