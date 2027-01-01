## MODIFIED Requirements

### Requirement: A project may declare that its agents start isolated
For a project in no solution the operator's settings (`workspace-settings`) MAY declare, as
`worktree`, when an agent launched in it gets a worktree: `always`, at launch, or `manual`,
only when the operator moves it with **To worktree**. Undeclared it SHALL be `manual`, and
the agent SHALL start in the directory chosen for it. Where isolation is at launch, the
isolation action SHALL have nothing to offer. No other value SHALL be accepted, and a refusal
SHALL name both.

#### Scenario: A project that isolates by default
- **WHEN** the settings of a project of no solution declare `worktree: always` and an agent is launched
- **THEN** the agent is placed in a checkout of its own at launch

#### Scenario: A project that declares nothing
- **WHEN** a project of no solution declares no `worktree` and an agent is launched
- **THEN** the agent starts in the directory chosen for it

#### Scenario: A manual project moves agents on request
- **WHEN** such a project's settings declare `worktree: manual` and the operator chooses "To worktree" on an agent
- **THEN** that agent alone is moved to a checkout of its own

#### Scenario: A value that is not a choice
- **WHEN** `worktree` holds `isolated` or `in-place`
- **THEN** the workspace refuses the declaration, naming `always` and `manual`

## ADDED Requirements

### Requirement: An agent in a solution's project is always isolated
An agent the workspace launches in a project of a solution SHALL be placed in a checkout of
its own, whatever space it is launched from and whatever the operator's settings say.
`dots.yaml` SHALL have no `worktree`, and declaring one SHALL be refused, saying that agents
there are always isolated.

#### Scenario: From a free space
- **WHEN** an agent is launched in `back`, which a solution declares, from a space opened on none, and `config.toml` says `worktree = "manual"`
- **THEN** it is placed in a checkout of its own

#### Scenario: Declared in the solution
- **WHEN** `dots.yaml` declares `worktree: manual` under `workspace` or under `back`
- **THEN** the key is reported as refused with that reason, and the other settings apply

#### Scenario: A clone the solution did not record
- **WHEN** an agent is launched in a second clone of `back` that no solution has recorded
- **THEN** it is placed by the operator's own settings
