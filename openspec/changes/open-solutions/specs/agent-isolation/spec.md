## MODIFIED Requirements

### Requirement: A space has no kind, and its agents choose their directory
A space is a named group of agents, and an agent of it MAY run in any directory, a
Git repository or not. A directory SHALL NOT identify a space: the projects a space
works in are the directories its agents were started in. A space MAY be opened on a
solution (`space-groups`), and one that is not SHALL ask for no kind.

#### Scenario: Creating a space asks nothing but its name
- **WHEN** the operator creates a space that is opened on no solution
- **THEN** they give it a name and nothing else, and the space exists

#### Scenario: A directory that is not a repository is a directory like any other
- **WHEN** the operator starts an agent in a directory that is not a Git working tree
- **THEN** the agent starts there, in the space the operator is in
