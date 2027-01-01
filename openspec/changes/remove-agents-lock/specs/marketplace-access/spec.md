## ADDED Requirements

### Requirement: A public repository needs no credentials
For an `https://` identity, the system SHALL attempt anonymous HTTPS first, with no credential helper, no agent, no `.netrc` and no prompt. A repository that answers anonymously SHALL be installed without any credential being consulted, whatever spelling the declaration used.

#### Scenario: A public marketplace on a machine with no keys
- **WHEN** a machine with no SSH key and no credential helper installs a project that declares a public `https://github.com/…` marketplace
- **THEN** the install succeeds

#### Scenario: A declaration spelled over SSH still installs a public repository anonymously
- **WHEN** a declaration names `git@github.com:hiukky/ai.git`, the repository is public, and the machine has no SSH key
- **THEN** the install succeeds over anonymous HTTPS to `github.com/hiukky/ai`

### Requirement: Only the canonical identity is recorded and compared
The system SHALL write only the reduced form into a declaration and the machine's marketplace registry, and SHALL compare two sources only by their reduced forms — in the registry, the Store, the marketplace mirror, the catalogue cache and the link check.

#### Scenario: A local checkout's SSH origin is recorded in its reduced form
- **WHEN** a project declares `path:` pointing at a checkout whose `origin` is `git@github.com:hiukky/ai.git` and `uze install` resolves it
- **THEN** the Store records the plugin as from `https://github.com/hiukky/ai`

#### Scenario: An old spelling does not conflict with its canonical form
- **WHEN** the machine registry, the Store and the mirror hold a marketplace recorded as `git@github.com:hiukky/ai.git` and the operator adds `hiukky/ai` under the same name
- **THEN** no conflict is reported, the mirror is not re-cloned, and the entry is rewritten to `https://github.com/hiukky/ai`

## MODIFIED Requirements

### Requirement: The host table is machine-scoped and input only
The system SHALL ship the aliases `github` (github.com, the default), `gitlab` (gitlab.com), `codeberg` (codeberg.org) and `bitbucket` (bitbucket.org). The table SHALL live in the machine's own state, SHALL NOT be read from or written to any project file, and SHALL play no part in canonical identity or in how a repository is reached; no project SHALL need a machine to hold a particular alias in order to install.

#### Scenario: The shipped table
- **WHEN** the operator lists the table on a machine that never changed it
- **THEN** it holds `github` as the default, `gitlab`, `codeberg` and `bitbucket`

#### Scenario: A project is resolved the same way on every machine
- **WHEN** two machines with different default hosts and different aliases install the same declaration
- **THEN** both reach the same repositories

### Requirement: A private repository is reached with the operator's own credentials, on the same host
When anonymous HTTPS fails for any reason other than the host not resolving, the system SHALL try HTTPS with the operator's configured Git credentials, and then SSH at `git@<host>:<path>.git`, against the same host and repository path. The operator's `~/.ssh/config` SHALL be honoured. SSH SHALL run non-interactively and SHALL refuse a host whose key the operator has not accepted before offering any key.

#### Scenario: Private over SSH with a key in the agent
- **WHEN** the repository is private, the operator's key is loaded in `ssh-agent`, and no credential helper is configured
- **THEN** the fetch succeeds over SSH, and the next fetch goes to SSH first

#### Scenario: A self-hosted forge the machine never configured
- **WHEN** a declaration names `https://git.acme.io/team/plugins`, the repository is private, the machine has no alias for `git.acme.io`, and the operator's key is accepted by `git@git.acme.io`
- **THEN** the fetch succeeds over SSH

#### Scenario: An SSH host the operator never accepted
- **WHEN** the SSH attempt reaches a host absent from the operator's `known_hosts`
- **THEN** it fails without offering a key and without waiting on a prompt, and the message says how to accept the host

#### Scenario: HTTPS blocked, SSH open
- **WHEN** port 443 of the host refuses connections and SSH with the operator's key is accepted
- **THEN** the fetch succeeds over SSH

#### Scenario: No transport has access
- **WHEN** the repository is private and neither the helper nor SSH is accepted
- **THEN** the command fails, nothing is recorded, and one message names the identity, each transport tried, and the reason each gave

#### Scenario: A refresh nobody answers changes nothing
- **WHEN** a mirror's refresh fails on every transport, including a forge that answers with an empty repository
- **THEN** the mirror keeps every ref it had and the remote it was last reached by

## REMOVED Requirements

### Requirement: Only the canonical identity is written and compared
**Reason**: It named `agents.lock` among the files written.
**Migration**: None: the requirement above keeps the rule for every record that remains.

### Requirement: A public repository is reached without credentials
**Reason**: Its scenarios named a lock.
**Migration**: None: the requirement above keeps the rule for a declaration.
