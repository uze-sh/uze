## MODIFIED Requirements

### Requirement: Enabling is per project
A consented extension SHALL run only in the places it is enabled in, or
everywhere once the operator enables it so, which an extension wanting an
`agent:*` grant never is. A place SHALL be a project, or a directory that
belongs to none. Opening a project that declares a plugin with an extension
not enabled there SHALL offer enabling through a toast and one dialog
listing them all, as a project's commands are offered; putting the dialog
away SHALL record nothing.

#### Scenario: Enabling does not cross projects
- **WHEN** `gsd-band` is enabled in project A and the operator opens project B, which declares the same plugin
- **THEN** B shows the extension as needing enabling and nothing of it runs in B

#### Scenario: Everywhere covers a folder that is no project
- **WHEN** an extension is enabled everywhere and an agent is launched in a folder with no repository, `agents.yaml` or `AGENTS.md`
- **THEN** the extension runs for that agent

#### Scenario: An extension that reaches agents is enabled by name
- **WHEN** the operator enables everywhere an extension wanting `agent:observe`
- **THEN** it is enabled in the place in front alone, and the answer says so

### Requirement: The checkout is a worktree root, never the home directory
The checkout an extension reads SHALL be a Git worktree root the workspace
knows, canonicalised, and SHALL never be `/`, a volume root, `$HOME` or an
ancestor of it, `$UZE_HOME` or anything above or below it, a temporary
directory or a bare repository. The runner SHALL check it on every answer.

#### Scenario: A home directory is not a checkout
- **WHEN** the workspace is opened on a repository whose root is `$HOME`
- **THEN** no extension reads a file there, what needs a checkout does not apply, and the Extensions screen says why
