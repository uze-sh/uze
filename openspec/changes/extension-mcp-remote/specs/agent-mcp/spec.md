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

#### Scenario: An agent that ended
- **WHEN** an agent ends while a process it started still runs the server
- **THEN** that process's next call is refused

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

#### Scenario: A tool that echoes the token
- **WHEN** a tool's result contains the bearer token
- **THEN** the harness receives `[secret]` in its place

### Requirement: The tools listed are the server's, less the refused ones
`tools/list` SHALL answer the remote server's tools as it wrote them,
without those the policy refuses and within stated bounds on their number
and size. A call to a tool that is refused or not listed SHALL be answered
by UZE with nothing sent. A change of sign-in or policy SHALL be announced
to the harness.

#### Scenario: A refused tool
- **WHEN** the operator refused `delete_project`
- **THEN** it is not in the list, and a call to it is answered as refused with no request to the server

#### Scenario: A tool larger than its bound
- **WHEN** the server lists a tool whose definition is over 64 KiB
- **THEN** it is left out, the other tools are listed, and the journal says so

### Requirement: A server with no sign-in tells the person what to do
While a server has no usable sign-in, `uze agent mcp` SHALL start, list one
tool that says the operator must sign in and where, and send nothing to the
server. Once the operator signs in, the server's own tools SHALL take its
place without the command being started again.

#### Scenario: Before signing in
- **WHEN** an agent's harness lists the tools of a server nobody signed in to
- **THEN** it lists `sign_in_needed`, whose answer names the server and where to sign in

#### Scenario: After signing in
- **WHEN** the operator signs in while the harness is open
- **THEN** the harness is told the list changed, and the next list holds the server's tools

### Requirement: The operator's policy decides each call
A tool SHALL be allowed, asked about or refused by the operator's answer
for it. With none, the server's default SHALL decide, and with none of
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

#### Scenario: A policy that cannot be read
- **WHEN** the policy's record does not parse
- **THEN** the call is refused saying so, and nothing is sent

### Requirement: An asked tool runs only on a person's answer
An asked call SHALL wait for an answer given in a workspace client of the
operator, and SHALL be sent only after it. An answer from a process that
runs confined or inside a pane of the workspace SHALL NOT be taken. With no
client open, no answer in five minutes, or the harness's cancellation, the
call SHALL be refused.

#### Scenario: Allowed once
- **WHEN** the operator answers `Allow once` to `create_issue`
- **THEN** that call is sent, and the next call of `create_issue` asks again

#### Scenario: No workspace open
- **WHEN** an asked tool is called and no workspace client is open
- **THEN** the call is refused at once, saying to open `uze workspace` or allow the tool

#### Scenario: An answer from an agent's pane
- **WHEN** a process inside a pane of the workspace answers the question
- **THEN** the answer is not taken and the call is not sent

### Requirement: The question shows what will be sent
The question SHALL show the agent, its project, the server's host, the tool
and its arguments in full, with every control and reordering character
written out. Arguments too large to show SHALL be refused unasked, and
arguments SHALL appear in no toast or notification.

#### Scenario: Arguments with terminal controls
- **WHEN** an argument holds an escape sequence
- **THEN** the dialog shows it as text and nothing of it acts on the terminal

#### Scenario: Arguments over the bound
- **WHEN** an asked call carries arguments over 64 KiB
- **THEN** it is refused saying they are too large to approve, and no question is shown

### Requirement: Every call is recorded without its contents
Each call SHALL leave one record in the session journal, and over
OpenTelemetry where telemetry is on, naming the agent, harness, project,
server, tool, time, duration, sizes and outcome: ok, error, refused or
denied. Arguments and results SHALL be left out unless the operator turned
them on for that server, and then SHALL go to the journal alone.

#### Scenario: A call that worked
- **WHEN** an agent's call to `list_issues` succeeds
- **THEN** the journal holds one record of it with outcome `ok` and both sizes, and no argument or result

#### Scenario: A call the operator refused
- **WHEN** the operator answers `Refuse`
- **THEN** the record's outcome is `denied` and says it was asked

#### Scenario: Contents turned on
- **WHEN** the operator turned on recording for `gitlab` and telemetry is on
- **THEN** the journal's record carries the arguments and result, cut and with no token, and the exported span carries neither

### Requirement: The operator chooses how each server is delivered
Each remote server SHALL be delivered directly, as its URL, or through UZE,
as `uze agent mcp` in place of the URL. It SHALL be direct until the
operator signs in to it from UZE, where through UZE is offered as the
marked choice. An update of UZE or of the plugin SHALL NOT change the
choice.

#### Scenario: An update of UZE
- **WHEN** a machine with a remote server delivered as its URL updates UZE
- **THEN** each harness keeps the entry it had

#### Scenario: Signing in for agents
- **WHEN** the operator signs in to `gitlab` with through UZE marked
- **THEN** each harness's entry for `gitlab` runs `uze agent mcp`, and none holds the server's URL

#### Scenario: Returning to direct
- **WHEN** the operator sets `gitlab` back to direct
- **THEN** each harness that had the URL has it again as before

### Requirement: A harness that cannot be served is not given the URL
Where a server goes through UZE and a harness cannot start it or pass the
launch's key to it, that harness SHALL be reported as not supported for
that server, with the reason, and SHALL NOT be delivered the URL.

#### Scenario: A harness without stdio servers
- **WHEN** a harness cannot start a stdio MCP server and `gitlab` goes through UZE
- **THEN** the delivery report names `gitlab` as unsupported there, and nothing is written for it

### Requirement: The operator is told that agents use the account
Before a server goes through UZE, the operator SHALL be shown the host, that
agents of every project and harness on the machine will act there as the
operator, which tools run without asking, that answers reach the agent's
model, and that harnesses opened outside UZE lose the server. The answer
SHALL be the operator's, never an agent's.

#### Scenario: A plugin with no extension
- **WHEN** the operator signs in to a remote server of a plugin that declares no extension, with through UZE marked
- **THEN** the confirmation says agents will use the account, and the sign-in goes ahead on the operator's yes

#### Scenario: Extensions only
- **WHEN** the operator signs in choosing extensions only
- **THEN** the harnesses' entries are unchanged, and `uze agent mcp` refuses that server to every agent

#### Scenario: The server moves
- **WHEN** an update changes the URL of a server that goes through UZE
- **THEN** agents are answered that it needs a sign-in, and tools allowed for the old URL are no longer allowed

### Requirement: One sign-out ends the use of the account
After the operator signs out of a server, no process SHALL send its token
again, in any harness, and a renewal under way SHALL NOT bring the sign-in
back. Processes needing one renewal at once SHALL make one.

#### Scenario: Signing out with agents running
- **WHEN** the operator signs out of `gitlab` while two agents on two harnesses use it
- **THEN** the next call of each is answered as needing sign-in and the server receives neither

#### Scenario: Agents and an extension renewing together
- **WHEN** eight `uze agent mcp` processes and an extension need the same expired token
- **THEN** the authorization server receives one renewal and every call succeeds

#### Scenario: Signing in as someone else
- **WHEN** the operator signs out and signs in with another account
- **THEN** no process reuses a session opened for the first
