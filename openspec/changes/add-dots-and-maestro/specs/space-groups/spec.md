## ADDED Requirements

### Requirement: A space can be created from a dots
Creating a space SHALL offer the dots the machine knows, and a field for a
Git URL. Choosing one SHALL load it: fetch the dots, clone the repositories
it declares, bring its plugins, and ask the operator to approve the commands
it declares. The space SHALL record which dots it was loaded from, and no
directory.

#### Scenario: A known dots is offered
- **WHEN** the operator creates a space on a machine that holds `team-dots`
- **THEN** `team-dots` is listed beside the field for a URL

#### Scenario: The space remembers its dots
- **WHEN** a space was loaded from `team-dots`
- **THEN** the space shows `team-dots` and is still bound to no directory

### Requirement: Loading a dots shows each step and survives a failure
Loading SHALL list its steps, the fetch, each clone, the plugins and the
approval, each with its state, and SHALL NOT draw or answer input only
after Git returns. A step that fails SHALL show its reason and be
retryable alone, and SHALL NOT stop the steps that do not depend on it.

#### Scenario: One clone fails
- **WHEN** `front` cannot be cloned while `back` and `landing` can
- **THEN** `back` and `landing` show as done, `front` shows its reason and a retry, and the space stays usable

#### Scenario: The client stays responsive
- **WHEN** a clone takes a minute
- **THEN** the client keeps answering keys and other spaces while it runs

### Requirement: Approval is a step of loading
The commands a dots declares SHALL be shown in the loading steps, with a
way to read them, and SHALL run only after the operator approves.

#### Scenario: Reading before approving
- **WHEN** a dots declares `setup: pnpm install` for `back`
- **THEN** the approval step shows that command and nothing has run
