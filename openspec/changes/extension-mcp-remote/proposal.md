## Why

An extension reaches an MCP server only when a plugin ships it as a stdio
program. The servers people already use are remote and signed in to
(GitLab's at `/api/v4/mcp`, Atlassian's at `mcp.atlassian.com`), and UZE
cannot join the session a harness holds with them. So the same integration
gets written twice, as a stdio wrapper over a CLI or a REST API with a
token of its own (#431). UZE needs to be a client of a remote server in
its own right, signed in by the operator, without holding a credential
anywhere it can leak.

The same sign-in is asked again by every harness, because each holds its
own session with the same server. Once UZE is a client, it can be the only
one: the person signs in once, and the agents UZE launches call the server
through it, under a policy the person sets and a record the person can
read.

## What Changes

- An extension's `mcp(server, tool, args)` reaches a server a plugin's
  `mcp.json` declares with a `url`, over Streamable HTTP. The script, the
  grant (`mcp:<server>/<tool>`) and the `mcp` node do not change.
- The operator signs in to a remote server from UZE: OAuth 2.1 with PKCE
  in the browser, answered on a loopback port, as harnesses do. A server
  that takes a token instead is given one the operator pastes.
- UZE keeps the tokens in the machine's secret store, renews them, and
  sends them only to the server they were issued for. No script, view,
  agent, log or trace sees one.
- Consent names the host a remote tool is called on. An update that moves
  a server to another URL is held, and its sign-in is dropped.
- A server that needs signing in is shown as such, with the action to do
  it, and can be signed out of.
- `uze agent mcp <server>` is a stdio MCP server that forwards to the remote
  one. A server the operator routes through UZE is delivered to each harness
  as that command, in place of its URL.
- Only an agent UZE launched is served, proven by the key its launch was
  issued. No harness is handed the account's token.
- The operator decides per tool: allowed, ask, or refused. What the server
  marks read-only is allowed and the rest asks, until the operator says
  otherwise. An asked tool waits for a person in the workspace.
- Every remote call, an agent's or an extension's, is recorded before it is
  sent and when it ends (who, where, which tool, how long, how it ended,
  sizes), in a journal kept with the session's and, with telemetry on, over
  OpenTelemetry. Arguments and results are left out unless the operator
  turns them on for a server, and then stay on the machine.
- These rules hold for calls made through UZE. They do not confine a program
  that can read the operator's files; at launch UZE adds its secret files to
  what each harness's sandbox may not read, where the harness allows it.
- Signing out ends it for every extension and harness at once.
- Nothing changes on a machine until the operator signs in: a plugin's stdio
  servers work as before and a remote server is delivered as its URL. A
  server routed through UZE is no longer reached by a harness opened outside
  UZE; the sign-in says so and offers the other choice, and
  `uze extension route` changes it from a terminal.

Not in this change: a screen or dashboard over the record of calls (the
follow-up to this one), servers from a harness's own configuration, MCP resources, prompts, sampling and
elicitation, the stateless transport of protocol `2026-07-28`, and the
deprecated HTTP+SSE transport.

## Capabilities

### New Capabilities

- `extension-mcp-remote`: calling a remote MCP server from an extension:
  which servers are reachable, the transport, signing in and out, where a
  credential is kept and where it may go, and what consent says.
- `agent-mcp`: an agent's harness calling a remote MCP server through
  `uze agent mcp`: who is served, what is listed, the policy per tool and
  its approval, the record of each call, and how the server is delivered.

### Modified Capabilities

- `extension-mcp`: "The server is the one a harness is handed" stops
  requiring stdio. The capability is still a delta of the `extension-mcp`
  change, so that change is archived first.
- `mcp-as-second-capability`: a generated entry may name `uze` in place of a
  remote server, and "no literal secret" is stated for what UZE generates,
  since UZE now keeps a remote server's credential itself.

## Impact

- `crates/uze-application/src/application/extensions/`: `mcp.rs` (a second
  kind of session), a new `mcp/` for the HTTP transport, sign-in and
  renewal, `program.rs` (the `curl` run answers headers and takes the
  call's time), `consent.rs` and `report.rs` (what an update is compared
  by, what a grant says).
- `crates/uze-core/src/machine/mcp.rs`: the wire is split from the
  transport so both kinds share the protocol.
- `crates/uze-integrations/src/shared/mcp.rs`: reading a remote entry for
  an extension; `crates/uze-core` authoring check: one spelling of `type`.
- `crates/uze-workspace/src/extensions/`: the sign-in record;
  `crates/uze-core/src/machine/home.rs`: its paths, as records.
- `src/ui/view/extensions.rs`, `src/ui/overlay.rs`, `src/ui/worker.rs`:
  sign in, sign out, the state. `src/cli/`: the same from a terminal.
- `docs/extensions/reference.md`, the author Skill's reference,
  `SECURITY.md` (scope), `docs/architecture/` (a new relationship: UZE to
  a remote server and its authorization server).
- `src/cli/agent.rs`, `grammar.rs`, `src/command_performance.rs`: the
  `uze agent mcp` command. `crates/uze-application/src/application/`: the
  server it runs, the policy's judgment and the approval's channel.
- `crates/uze-core`: the route of a server (a record of delivery);
  `crates/uze-workspace`: the policy's record and finding a live agent by
  its key. `crates/uze-integrations`: the entry each harness is written.
- `src/ui/orchestrator/`: the question about a tool, beside the one about a
  project's commands. `src/telemetry.rs`: a fourth journal;
  `docs/observability.md`.
- `crates/uze-terminal`: a client registers where it takes questions and a
  pane may ask for it, which amends ADR-056. The launchers add UZE's
  secret files to a harness's deny-read list.
- `conformance/`: a remote server reached through UZE on every harness.
- No new dependency: requests go through the system's `curl` (D19 of
  `extension-platform`), and the loopback answer is `std::net`.
