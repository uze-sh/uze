## MODIFIED Requirements

### Requirement: Derived, ignored and uncapturable work is not shelved
Content UZE derives, as `checkout-accounting` defines it, SHALL NOT be
shelved. Files the repository ignores SHALL NOT be shelved and SHALL stay
in the checkout. Work that cannot be captured in a shelf (a submodule with
changes or commits of its own, or a repository nested inside the checkout)
SHALL NOT be shelved, and the checkout SHALL be pinned with that reason
(`worktree-policy`).

#### Scenario: Ignored output stays where it was built
- **WHEN** an agent ends with only ignored build output in its checkout
- **THEN** no shelf is made and the checkout is free with that output in place

#### Scenario: Derived content alone is not shelved
- **WHEN** an agent ends with only a change to an `agents.lock` an earlier release generated
- **THEN** no shelf is made and the checkout is free

#### Scenario: A submodule with changes of its own pins the checkout
- **WHEN** an agent ends with a submodule in its checkout holding changes or commits of its own
- **THEN** that work is not shelved and the checkout is pinned with that reason
