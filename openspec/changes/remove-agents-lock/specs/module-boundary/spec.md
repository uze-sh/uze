## ADDED Requirements

### Requirement: The package manager reports its own state alone
The package manager's report of what a project still owes (`uze status`,
and whether `uze install` has anything to do) SHALL count only
package-manager state: the declared plugins, their rule copies, and the
`AGENTS.md` regions an earlier release wrote. What the workspace's policy
owes SHALL be reported by the workspace.

#### Scenario: A workspace policy changed
- **WHEN** a project's workspace policy changed since the last `uze install`
- **THEN** `uze status` does not report the package environment as having
  pending changes because of it

## REMOVED Requirements

### Requirement: The package manager reports only what it owns
**Reason**: It counted the lock, and a region of `AGENTS.md` no longer written.
**Migration**: None.
