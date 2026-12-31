## Purpose

Says where a declared extension runs and what each part of it needs from
that place, so an extension that reads no file works wherever an agent
stands and one that reads a checkout stays bound to it.

## ADDED Requirements

### Requirement: An extension runs wherever an agent stands
A consented extension enabled in a place SHALL answer for an agent standing
there whether or not the place is a Git checkout. The place SHALL be the
project the agent's directory belongs to, or that directory itself where it
belongs to none.

#### Scenario: A tracker extension in a folder that is no repository
- **WHEN** an extension wanting only `net:gitlab.com` is enabled everywhere and an agent is launched in a folder with no repository
- **THEN** its sources answer and its bar item and drawer are drawn for that agent

#### Scenario: An extension not enabled there
- **WHEN** an extension is enabled by name in project A alone and an agent stands in a folder that is no repository
- **THEN** nothing of it runs there and the Extensions screen says it needs enabling here

### Requirement: Only what reads a checkout needs one
Reading or listing the checkout, running a program and an `applies-when`
SHALL need a checkout. A fetch, an MCP call, the store, the clipboard,
a notification and the agent bridge SHALL NOT.

#### Scenario: A source that reads a file, outside a checkout
- **WHEN** a source of an extension granted `read:checkout` calls `read_checkout` for an agent standing in a folder that is no repository
- **THEN** the call fails saying there is no checkout here, and the extension's other sources still answer

#### Scenario: A program outside a checkout
- **WHEN** an action runs a declared program for an agent standing outside a checkout
- **THEN** the program is not started and the action says it needs a checkout

### Requirement: Consent never widens what a checkout is
A checkout SHALL stay a Git worktree root that is not `/`, a volume root,
the home directory or above it, UZE's own directory or anything above or
below it, a temporary directory or a bare repository, whatever the operator
accepted. Where the agent's directory is refused as a checkout, the
extension SHALL run there as it does where there is none.

#### Scenario: A dotfiles repository in the home directory
- **WHEN** an agent stands in a home directory that is a Git worktree, with an extension granted `read:checkout` and `net:example.com` enabled everywhere
- **THEN** its fetches answer and every read of the checkout fails saying the home directory is not a checkout

### Requirement: A script is told the directory, and the checkout when there is one
A script's `context` SHALL carry `directory`, the agent's directory, on
every call, and `checkout`, the checkout's root, or the empty string where
there is none.

#### Scenario: Outside a checkout
- **WHEN** a source runs for an agent standing in `/work/notes`, which is no repository
- **THEN** `context.directory` is `/work/notes` and `context.checkout` is `""`

#### Scenario: Below a checkout's root
- **WHEN** a source runs for an agent standing in `/work/api/docs`, inside the checkout `/work/api`
- **THEN** `context.directory` is `/work/api/docs` and `context.checkout` is `/work/api`

### Requirement: What does not apply here is not an issue
A source, an action or a surface that cannot answer for want of a checkout
SHALL be shown as not applying in this place: it SHALL draw nothing, SHALL
NOT be counted in the bar's warning, and the Extensions screen SHALL say
which part needs a checkout.

#### Scenario: A bar item fed by a file
- **WHEN** an extension has one bar item fed by a source that reads the checkout and one fed by a fetch, and the agent stands outside a checkout
- **THEN** the fetched item is drawn, the other is absent, and the bar shows no warning for it

### Requirement: An MCP server starts in the checkout, or in its package
A server an extension calls SHALL be started in the checkout's root when
the agent stands in one, and otherwise in the plugin's delivered package,
never in a directory that is no checkout.

#### Scenario: A server started outside a checkout
- **WHEN** an extension calls a granted MCP tool for an agent standing in a folder that is no repository
- **THEN** the server starts in the plugin's delivered package and the tool's result is answered

### Requirement: A place is never a root a checkout may not be
Where the repository enclosing an agent's directory is one that may not be
a checkout, the place SHALL be the agent's directory itself, so enabling
and stored values there cover that directory alone.

#### Scenario: A folder under a home-directory repository
- **WHEN** the home directory is a Git worktree and an extension is enabled by name for an agent in `~/notes`
- **THEN** it is not enabled for an agent in `~/other`, and the two keep separate stored values

### Requirement: What the workspace reads for an extension needs a checkout too
`applies-when`, `paths.changed` and `checkout.changed` SHALL be answered
only for a directory that may be a checkout. Elsewhere `applies-when`
SHALL be unmet and the change signals SHALL neither fire nor read.

#### Scenario: A marker asked of the home directory
- **WHEN** an extension enabled everywhere declares `applies-when ".aws/credentials"` and an agent stands in the home directory
- **THEN** the condition is unmet whether or not the file exists, and nothing under the home directory is listed

### Requirement: Checkouts of one project do not share an answer
An answer kept for one agent's directory SHALL NOT be served to an agent
standing in another directory or another checkout of the same project.

#### Scenario: Two slots of one project
- **WHEN** two agents stand in two checkouts of one project and a source reads a file that differs between them
- **THEN** each is answered from its own checkout

### Requirement: An action that needs a checkout fails where it is seen
An action whose script needs a checkout and finds none SHALL fail with the
reason shown to the operator, and SHALL NOT be reported as not applying.

#### Scenario: An action that sent a request first
- **WHEN** an action's script posts to a granted host and then reads the checkout, outside one
- **THEN** the operator is told the action failed for want of a checkout
