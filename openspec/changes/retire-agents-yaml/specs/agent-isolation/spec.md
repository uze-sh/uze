## MODIFIED Requirements

### Requirement: A project may declare that its agents start isolated
The system SHALL let a project's settings (`workspace-settings`) declare, as
`worktree`, when an agent launched in it gets a worktree: `always`, at
launch, or `manual`, only when the operator moves it with **To worktree**.
Where it declares `always`, an agent SHALL be placed in a slot at launch,
and the isolation action SHALL have nothing to offer. Where it declares
`manual`, an agent SHALL start in the directory chosen for it. Undeclared, it
SHALL be `always` for a project of a solution and `manual` for any other. No other value SHALL be accepted, and a refusal SHALL name both.

#### Scenario: A project that isolates by default
- **WHEN** a project's settings declare `worktree: always` and an agent is launched
- **THEN** the agent is placed in a checkout of its own at launch

#### Scenario: A project that declares nothing
- **WHEN** a project of no solution declares no `worktree` and an agent is launched
- **THEN** the agent starts in the directory chosen for it

#### Scenario: A solution that declares nothing
- **WHEN** neither a solution nor its project `back` declares `worktree` and an agent is launched in `back`
- **THEN** the agent is placed in a checkout of its own, and the setting is shown as the default of a solution

#### Scenario: A manual project moves agents on request
- **WHEN** a project's settings declare `worktree: manual` and the operator chooses "To worktree" on an agent
- **THEN** that agent alone is moved to a checkout of its own

#### Scenario: A value that is not a choice
- **WHEN** `worktree` holds `isolated` or `in-place`
- **THEN** the workspace refuses the declaration, naming `always` and `manual`
