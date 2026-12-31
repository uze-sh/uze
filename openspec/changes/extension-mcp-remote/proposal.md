## Why

An extension reaches an MCP server only when a plugin ships it as a stdio
program. The servers people already use are remote and signed in to
(GitLab's at `/api/v4/mcp`, Atlassian's at `mcp.atlassian.com`), and UZE
cannot join the session a harness holds with them. So the same integration
gets written twice, as a stdio wrapper over a CLI or a REST API with a
token of its own (#431). UZE needs to be a client of a remote server in
its own right, signed in by the operator, without holding a credential
anywhere it can leak.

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
- **BREAKING** for nobody: a plugin's stdio servers work as before, and
  what a harness is delivered is untouched.

Not in this change: a harness using UZE's connection (a bridge), servers
from a harness's own configuration, MCP resources, prompts, sampling and
elicitation, the stateless transport of protocol `2026-07-28`, and the
deprecated HTTP+SSE transport.

## Capabilities

### New Capabilities

- `extension-mcp-remote`: calling a remote MCP server from an extension:
  which servers are reachable, the transport, signing in and out, where a
  credential is kept and where it may go, and what consent says.

### Modified Capabilities

- `extension-mcp`: "The server is the one a harness is handed" stops
  requiring stdio. The capability is still a delta of the `extension-mcp`
  change, so that change is archived first.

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
- No new dependency: requests go through the system's `curl` (D19 of
  `extension-platform`), and the loopback answer is `std::net`.
