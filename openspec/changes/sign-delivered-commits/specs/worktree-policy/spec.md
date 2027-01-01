## ADDED Requirements

### Requirement: Delivered commits are signed where the person signs
Where signed commits are asked for, by the person's configuration or the repository's, UZE
SHALL deliver no commit without a signature: a branch holding one SHALL be written again with
the person's signature before it is pushed or merged, also where nothing else would move it. A
branch whose commits all carry one SHALL NOT be written again for this, and only a delivery
SHALL do it.

#### Scenario: The branch is already on its target
- **WHEN** signing is on and an agent's two unsigned commits sit on the target's tip
- **THEN** both are signed before the push

#### Scenario: Already signed
- **WHEN** every commit of the branch carries a signature and the target did not move
- **THEN** the commits delivered are the ones the agent made

#### Scenario: Following the target
- **WHEN** a branch with an unsigned commit is brought up to its target outside a delivery
- **THEN** it is rewritten only if the target moved

#### Scenario: Signing is off
- **WHEN** neither the person nor the repository asks for signatures
- **THEN** the commits are delivered as today

### Requirement: A signature that cannot be made is not a conflict
Where a signature cannot be made, UZE SHALL deliver nothing, leave the branch as it was and no
rebase paused, and report signing as the reason. Its wait for a key SHALL be bounded. A rebase
stopped with no file in conflict SHALL NOT be reported as a conflict, and one UZE did not
just start SHALL be left as it is.

#### Scenario: The key does not answer
- **WHEN** the person's key cannot sign at delivery
- **THEN** nothing is pushed, no rebase stays paused, and the reason names signing

#### Scenario: A rebase the agent paused
- **WHEN** UZE finds a rebase paused in an agent's checkout with no file in conflict
- **THEN** it is left paused, and is not called a conflict

#### Scenario: A passphrase on a terminal
- **WHEN** the key would ask for its passphrase on a terminal
- **THEN** the delivery ends with that reason and says to unlock the key first
