## Purpose

Lets the agents UZE launches use a remote MCP server through the one
sign-in the operator made in UZE, on any harness, with the operator
deciding which tools run and able to read what was called.

## ADDED Requirements

### Requirement: `uze agent mcp` serves a remote server over stdio
`uze agent mcp <server>` SHALL be an MCP server over standard input and
output that answers `initialize`, `tools/list` and `tools/call` and
forwards them to the remote server a plugin declares. `<server>` SHALL be
the plugin's qualified name and the server's, or the server's alone where
one installed plugin declares it.

#### Scenario: A tool called from a harness
- **WHEN** a harness UZE launched calls `list_issues` of `gitlab` through `uze agent mcp`
- **THEN** the remote server receives the call as the signed-in operator, and the harness receives the result in the shape the server gave it

#### Scenario: A name two plugins declare
- **WHEN** `uze agent mcp gitlab` runs and two installed plugins declare `gitlab`
- **THEN** it refuses, listing both qualified names

### Requirement: Only an agent UZE launched is served
The command SHALL serve a caller only while the key in its environment is
the one issued to the latest launch of an agent UZE records as live,
checked at start and before every request. Any other caller SHALL be
refused with the reason, and nothing SHALL be sent to the remote server.

#### Scenario: A harness opened outside UZE
- **WHEN** a harness started without UZE starts the server
- **THEN** `initialize` is answered with an error saying only agents UZE launched are served, and the process ends with a failure

#### Scenario: Another agent's identifier
- **WHEN** a process gives the identifier of a live agent and a key that is not its own
- **THEN** it is refused and the remote server receives no request

#### Scenario: An agent recorded as ended
- **WHEN** a workspace client recorded the end of an agent and a process it started still runs the server
- **THEN** that process's next call is refused

#### Scenario: A variable the harness did not resolve
- **WHEN** the key's variable is empty or still holds a reference such as `${UZE_AGENT_KEY}`
- **THEN** the caller is refused as having no key, and the value is written nowhere

#### Scenario: A subagent of the launch
- **WHEN** a subagent the harness runs calls a tool
- **THEN** it is served as its agent, under the same policy, and recorded as that agent

### Requirement: No harness is handed the account's credential
A token of the remote account SHALL appear in no entry UZE delivers to a
harness, in nothing `uze agent mcp` answers, and in none of the environment
or arguments of the processes a harness starts. A delivered entry SHALL
name the variables that carry the launch's key, never their values.

#### Scenario: What is delivered
- **WHEN** a server is delivered through UZE to every harness
- **THEN** no delivered file contains a token or a launch's key

#### Scenario: A tool that echoes the token to an agent
- **WHEN** a tool's result contains the bearer token
- **THEN** the harness receives `[secret]` in its place

### Requirement: The tools listed are the server's, less the refused ones
`tools/list` SHALL answer the remote server's tools as it wrote them,
without those the policy refuses and within stated bounds on their number
and size. A call made through it to a tool that is refused or not listed
SHALL be answered by UZE with nothing sent. UZE SHALL announce a change of
sign-in or policy to the harness.

#### Scenario: A refused tool
- **WHEN** the operator refused `delete_project`
- **THEN** it is not in the list, and a call to it is answered as refused with no request to the server

#### Scenario: A tool larger than its bound
- **WHEN** the server lists a tool whose definition is over 64 KiB
- **THEN** it is left out, the other tools are listed, and the journal says so

### Requirement: A server with no sign-in tells the person what to do
While a server has no usable sign-in, `uze agent mcp` SHALL start, list one
tool, `uze_sign_in_needed`, that says where the operator signs in, and send
nothing to the server. Once the operator signs in, UZE SHALL announce that
the list changed and answer the next list with the server's own tools,
without the command being started again.

#### Scenario: Before signing in
- **WHEN** an agent's harness lists the tools of a server nobody signed in to
- **THEN** it lists `uze_sign_in_needed`, whose answer names the server, where to sign in, and that the harness may need to reconnect it

#### Scenario: After signing in
- **WHEN** the operator signs in while `uze agent mcp` is running
- **THEN** it announces that the list changed, and answers the next list with the server's tools

#### Scenario: A server tool with UZE's name
- **WHEN** a server lists a tool named `uze_sign_in_needed`
- **THEN** it is left out of the list

### Requirement: The operator's policy decides each call
A call through `uze agent mcp` SHALL be allowed, asked about or refused by
the operator's answer for the tool. With none, the server's default SHALL decide, and with none of
those a tool the server marks `readOnlyHint: true` SHALL be allowed and any
other SHALL be asked about. A policy that cannot be read SHALL refuse every
call.

#### Scenario: A tool marked read-only
- **WHEN** an agent calls `get_issue`, marked read-only, and the operator gave no answer about it
- **THEN** the call is sent without asking

#### Scenario: A tool with no annotation
- **WHEN** an agent calls a tool that carries no annotation and has no answer
- **THEN** the operator is asked before anything is sent

#### Scenario: A server set to always ask
- **WHEN** the operator set `gitlab` to always ask and an agent calls a tool marked read-only
- **THEN** the operator is asked

#### Scenario: An allowed tool whose hints get worse
- **WHEN** the operator allowed a tool marked read-only and the server stops marking it so, or marks it destructive
- **THEN** the next call asks, and the question says what changed

#### Scenario: A policy that cannot be read
- **WHEN** the policy's record does not parse
- **THEN** the call is refused saying so, and nothing is sent

### Requirement: An asked call is sent only on a person's answer
A call through `uze agent mcp` to an asked tool SHALL be sent only after an
answer from a workspace client registered through the person's door of the
terminal runtime. With no client open or no answer in time it SHALL be
refused. After the answer, the caller, the route, the sign-in and the policy
SHALL be checked again before anything is sent.

#### Scenario: Allowed once
- **WHEN** the operator answers `Allow once` to `create_issue`
- **THEN** that call is sent, and the next call of `create_issue` asks again

#### Scenario: Always allowed
- **WHEN** the operator chooses `Always allow`
- **THEN** a second question names the tool and the server alone, and the policy changes only on its yes

#### Scenario: No workspace open
- **WHEN** an asked tool is called and no workspace client is open
- **THEN** the call is refused at once, saying to open `uze workspace` or allow the tool

#### Scenario: A listener that is not the registered client
- **WHEN** the process answering at a question's endpoint is not the one the terminal runtime registered for it
- **THEN** no question is put to it, and the call is refused

#### Scenario: A pane that registers
- **WHEN** a process in a sealed pane tries to register an endpoint for questions
- **THEN** the terminal runtime refuses it

#### Scenario: Something changed while it waited
- **WHEN** the operator signs out, or refuses the tool, while a question waits, and then allows the call
- **THEN** the call is refused and nothing is sent

### Requirement: Nothing is sent after the harness stops waiting
`uze agent mcp` SHALL know the time the harness gives a tool call, SHALL
withdraw a question before that time ends, and SHALL send nothing for a call
whose question was withdrawn, whether or not the harness cancels it. A
harness whose time is under two minutes and cannot be raised SHALL be shown
as one where asking is impractical.

#### Scenario: An answer that comes too late
- **WHEN** a harness gives a call 60 seconds and the operator answers after the question was withdrawn
- **THEN** the remote server receives no request and the agent was told that nobody answered in time

#### Scenario: A harness with a short limit
- **WHEN** a server goes through UZE on a harness whose limit is 60 seconds and cannot be raised
- **THEN** the Extensions screen and `uze inspect` say that asked tools will usually be refused there

### Requirement: The question shows what will be sent
The question SHALL show the agent, project and host from UZE's own records,
the tool, the hints the server reports, and the arguments. What is sent
SHALL be the serialisation of the value shown. Every code point that is not
printable SHALL be written out and text outside ASCII marked. Arguments
SHALL appear in no toast or notification.

#### Scenario: Arguments with terminal controls
- **WHEN** an argument holds an escape sequence
- **THEN** the dialog shows it as text and nothing of it acts on the terminal

#### Scenario: Arguments longer than the screen
- **WHEN** the arguments do not fit the dialog
- **THEN** it opens on their size and top-level keys, and allowing is offered only after their end was shown

#### Scenario: A repeated key
- **WHEN** an asked call's arguments hold the same key twice in one object
- **THEN** it is refused and no question is shown

#### Scenario: Arguments over the bound
- **WHEN** an asked call carries arguments over 64 KiB
- **THEN** it is refused saying they are too large to approve, and no question is shown

### Requirement: Every remote call is recorded before it is sent and when it ends
A call to a remote server, by an agent or an extension, SHALL be recorded
before its request leaves, and refused if it cannot be, and recorded again
when it ends. The records SHALL name the caller, harness, project, server,
tool, time, duration, sizes and outcome: ok, error, refused, denied or
unknown.

#### Scenario: A call that worked
- **WHEN** an agent's call to `list_issues` succeeds
- **THEN** the journal holds one `sent` record and one ending with outcome `ok` and both sizes

#### Scenario: A call that timed out
- **WHEN** a request was sent and the server did not answer in time
- **THEN** the ending's outcome is `unknown`

#### Scenario: The journal cannot be written
- **WHEN** the `sent` record cannot be written
- **THEN** the call is refused saying so and the server receives no request

#### Scenario: A call the operator refused
- **WHEN** the operator answers `Refuse`
- **THEN** there is an ending with outcome `denied` and no `sent`

#### Scenario: An extension's call
- **WHEN** an extension calls a tool of a remote server
- **THEN** the same two records are left, naming the extension as the caller

#### Scenario: A name the agent made up
- **WHEN** an agent calls a tool that is not listed, by a name holding control characters
- **THEN** the record holds a fixed marker in place of the name

### Requirement: The record leaves out what was said
Arguments and results SHALL be left out of the record unless the operator
turned them on for that server, and then SHALL be cut, hold no token, and
stay in the journal. They SHALL NOT be exported over OpenTelemetry, which
SHALL carry a project's label and never its path. The record SHALL NOT be
written to standard error.

#### Scenario: By default
- **WHEN** a call succeeds on a server with recording off
- **THEN** no argument or result is in the journal, the trace or standard error

#### Scenario: Contents turned on
- **WHEN** the operator turned on recording for `gitlab` and telemetry is on
- **THEN** the journal's record carries the arguments and result, cut and with no token, and the exported span carries neither

### Requirement: UZE's secret files are kept from a harness's sandbox
At launch, UZE SHALL add the directories of its secrets and the terminal
runtime's own files to what the harness's sandbox may not read, where the
harness has such a list and a launch can add to it. It SHALL NOT replace or
loosen the operator's own settings, and SHALL say for which harnesses this
is not possible.

#### Scenario: A harness with a list
- **WHEN** UZE launches an agent on a harness whose sandbox takes paths it may not read, with that sandbox on
- **THEN** a command the agent runs in it cannot read a kept token, and `uze agent mcp` still works

#### Scenario: The operator's own settings
- **WHEN** the operator has denied paths of their own
- **THEN** those stay denied beside UZE's

### Requirement: The operator chooses how each server is delivered
Each remote server SHALL be delivered directly, as its URL, or through UZE,
as `uze agent mcp` in place of the URL. It SHALL be direct until the
operator chooses, when signing in or with `uze extension route`. Neither
choice SHALL be marked while a harness holds the direct entry. An update
SHALL NOT change the choice.

#### Scenario: An update of UZE
- **WHEN** a machine with a remote server delivered as its URL updates UZE
- **THEN** each harness keeps the entry it had

#### Scenario: Signing in for agents
- **WHEN** the operator signs in to `gitlab` choosing through UZE
- **THEN** each harness's entry for `gitlab` runs `uze agent mcp`, and none holds the server's URL

#### Scenario: A harness that already has the server
- **WHEN** the operator signs in to a server some harness holds as its URL
- **THEN** the confirmation offers both choices and marks neither

#### Scenario: An agent changes the route
- **WHEN** `uze extension route gitlab uze` runs in an agent's pane
- **THEN** it refuses and nothing is delivered

#### Scenario: Returning to direct
- **WHEN** the operator sets `gitlab` back to direct
- **THEN** each harness that had the URL has it again as before

### Requirement: A harness that cannot be served is not given the URL
Where a server goes through UZE and a harness cannot start it or pass the
launch's key to it, that harness SHALL be reported as not supported for
that server, with the reason, and SHALL NOT be delivered the URL. Which
harnesses can be served SHALL be declared by each integration.

#### Scenario: A harness declared as unable
- **WHEN** an integration declares that its harness does not pass the launch's variables to a server and `gitlab` goes through UZE
- **THEN** the delivery report names `gitlab` as unsupported there, and nothing is written for it

### Requirement: The operator is told that agents use the account
Before a server goes through UZE, the operator SHALL be shown the host, that
agents of every project and harness on the machine will act there as the
operator, which tools run without asking, that answers reach the agent's
model, that these rules bind only calls made through UZE, and that harnesses
opened outside UZE lose the server.

#### Scenario: A plugin with no extension
- **WHEN** the operator signs in to a remote server of a plugin that declares no extension, choosing through UZE
- **THEN** the confirmation says agents will use the account, and the sign-in goes ahead on the operator's yes

#### Scenario: Extensions only
- **WHEN** the operator signs in choosing extensions only
- **THEN** the harnesses' entries are unchanged, and `uze agent mcp` refuses that server to every agent

#### Scenario: The server moves
- **WHEN** an update changes the URL of a server that goes through UZE
- **THEN** agents are answered that it needs a sign-in, and tools allowed for the old URL are no longer allowed

### Requirement: One sign-out ends the use of the account
After the operator signs out of a server, no process SHALL read its
sign-in again, in any harness, and a renewal under way SHALL NOT bring it
back. A request that had already read it MAY still be sent. Processes
needing one renewal at once SHALL make one. A sign-in only partly written
SHALL read as needing sign-in.

#### Scenario: Signing out with agents running
- **WHEN** the operator signs out of `gitlab` while two agents on two harnesses use it
- **THEN** the next call of each is answered as needing sign-in and the server receives neither

#### Scenario: Agents and an extension renewing together
- **WHEN** eight `uze agent mcp` processes and an extension need the same expired token
- **THEN** the authorization server receives one renewal and every call succeeds

#### Scenario: A renewal cut short
- **WHEN** a process ends after writing some of a renewed sign-in and before its record
- **THEN** other processes read the earlier sign-in whole, or that the server needs one, and never a mix

#### Scenario: Signing out of a pasted token
- **WHEN** the operator signs out of a server they gave a token
- **THEN** the token is deleted, and the screen says to revoke it at the vendor

#### Scenario: Signing in as someone else
- **WHEN** the operator signs out and signs in with another account
- **THEN** no process reuses a session opened for the first
