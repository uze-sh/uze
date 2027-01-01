## MODIFIED Requirements

### Requirement: Each harness receives rules by its most native route
The system SHALL deliver rules to Antigravity natively, by relying on its
own reading of `.agents/rules/`, and SHALL install nothing for it; the glob
rules it does not apply SHALL come with the launch (`solution-rules`). It
SHALL deliver rules to Claude Code, Codex and OpenCode through a generated
rules engine, reported as an adapted route. The route SHALL be reported per
harness with its reason, including, for Claude Code, that its native
mechanism needs a rules directory inside the project.

#### Scenario: Antigravity is left to itself
- **WHEN** UZE sets up Antigravity on a machine
- **THEN** no rules engine, hook entry or plugin is installed for it
- **AND** `uze status` reports Antigravity's rules route as native

#### Scenario: Claude Code reports why it is adapted
- **WHEN** `uze status` reports the rules route for Claude Code
- **THEN** the route is adapted and the reason names the project-local rules directory UZE declines to create

#### Scenario: A glob rule on Antigravity
- **WHEN** the workspace launches Antigravity, signed in, in a project of no solution and its agent writes a file a project's glob rule matches
- **THEN** the next model call carries the rule, and nothing was installed for the machine
