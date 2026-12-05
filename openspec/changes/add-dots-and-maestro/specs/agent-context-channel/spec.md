## ADDED Requirements

### Requirement: A maestro's launch is given the dots' instructions
When the agent launched is a maestro, the composed context SHALL include
the dots' `AGENTS.md`, the declared repositories and the roles. The system
SHALL deliver them through the context channel and SHALL NOT write them
into any checkout or into the operator's `AGENTS.md`.

#### Scenario: The maestro is given the dots' instructions
- **WHEN** a maestro is launched in a dots whose `AGENTS.md` says how to size a team
- **THEN** its context holds that text, and no file in the dots changed

#### Scenario: A spawned developer is not given them
- **WHEN** a `dev` agent is spawned for `back`
- **THEN** its context holds `back`'s own instructions and not the dots' `AGENTS.md`
