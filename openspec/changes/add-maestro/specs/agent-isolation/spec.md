## ADDED Requirements

### Requirement: A worker is always isolated
The `worktree` setting SHALL NOT govern a worker: it SHALL be placed in a checkout of its
own from the project's pool, whether the setting is `always`, `manual` or not declared. An
agent the operator starts SHALL keep following the setting.

#### Scenario: A manual project
- **WHEN** a project's settings declare `worktree: manual` and a maestro starts a worker in it
- **THEN** the worker is placed in a checkout of its own at launch
