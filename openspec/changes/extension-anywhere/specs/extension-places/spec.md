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

### Requirement: An MCP server starts in the agent's directory
A server an extension calls SHALL be started with the agent's directory as
its working directory, inside a checkout or not.

#### Scenario: A server started outside a checkout
- **WHEN** an extension calls a granted MCP tool for an agent standing in a folder that is no repository
- **THEN** the server starts in that folder and the tool's result is answered
