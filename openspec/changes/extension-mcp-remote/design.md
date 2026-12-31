## Context

See proposal.md for the motivation. What exists:

- `McpSessions` (`extensions/mcp.rs`) keeps one live stdio process per
  (extension, server), started from the plugin's `mcp.json` by
  `stdio_server_launch` (`uze-integrations/src/shared/mcp.rs`), which
  refuses every other transport. `McpSession` (`uze-core/src/machine/mcp.rs`)
  speaks newline-delimited JSON-RPC at protocol `2025-06-18`; its result
  shaping (`result_value`) is transport-free.
- A remote entry is already a delivery shape for a harness: it is passed
  through to Claude Code, Codex and Antigravity, and each signs in itself.
- Every request an extension causes leaves through the system's `curl`,
  started by the program runner with the method, headers and body on its
  stdin (`extensions/fetch.rs`, `program::curl`). It answers a status and
  a body, within 10 s and 1 MiB. There is no TLS crate in the release
  (`extension-platform` D19) and no dependency that compiles C.
- `uze_platform::secrets` keeps a value in the Keychain on macOS, the
  Credential Manager on Windows and a `0600` file under UZE's state
  elsewhere (`extension-growth` D5 rejected the Secret Service).
- Consent compares grants, reads and packaged programs (`Wants`); it does
  not compare which server an `mcp` node resolves to.
- The product has no sign-in flow and no listening socket outside tests.

What the vendors require, read from their documentation on 2026-12-31:

- GitLab (`/api/v4/mcp`, Streamable HTTP, protocols up to `2025-11-25`):
  an OAuth token with the `mcp` scope, with Dynamic Client Registration,
  or a fine-grained personal access token. Refreshing rotates both tokens.
- Atlassian (`mcp.atlassian.com/v2/mcp`): OAuth 2.1 by default; an API
  token only where the organisation's administrator allows it, with fewer
  tools.
- The MCP specification makes authorization optional, requires PKCE
  `S256`, protected-resource discovery (RFC 9728), authorization-server
  metadata (RFC 8414 or OIDC), the `resource` parameter (RFC 8707) and a
  redirect that is loopback or HTTPS. Its `2026-07-28` revision adds a
  stateless transport and prefers Client ID Metadata Documents over
  Dynamic Client Registration.

## Goals / Non-Goals

**Goals:**

- A script calls a remote tool exactly as it calls a local one.
- A credential has one owner (UZE), one destination (the host shown at
  consent) and no reader but the transport.
- Nothing that the operator did not start reaches a third host.
- No new dependency and no async runtime.

**Non-Goals:**

- A harness reaching a server through UZE.
- Reading a harness's configuration or its credential store.
- The `2026-07-28` stateless transport; `initialize` is what both vendors
  speak. The transport is written so a second one can be added.
- Client ID Metadata Documents: they need a document UZE publishes and
  keeps stable. Recorded as the next step, since Dynamic Client
  Registration is deprecated from `2026-07-28` on.
- Resources, prompts, sampling, elicitation and the server-to-client
  stream.
- `Basic` credentials (Atlassian's personal API token). OAuth serves that
  server; a bearer service key works.
- Confining the request beyond what `fetch` already has.

## Decisions

### D1 — One transport seam, two transports

`McpSession`'s JSON-RPC (ids, `initialize`, `tools/call`, `result_value`,
the size bounds) moves behind a transport trait with two
implementations: the stdio one that exists and an HTTP one. `McpSessions`
keeps its key, its idle sweep and its serial calls. `launch_of` answers a
stdio launch or a remote target by reading the same `mcp.json` entry.

Rejected: a separate `mcp_remote(...)` primitive. A script would name the
transport, and a plugin moving from a wrapper to the vendor's server would
break every extension that calls it.

### D2 — Each request is one `curl` run

The HTTP transport posts one JSON-RPC message per `curl` run through the
program runner, as `fetch` does: URL in argv, everything else on stdin,
`--max-redirs 0`, https only. The run is given the call's own time (the
`mcp` node's, up to 10 min) and answers the status, the headers UZE asks
for by name (`content-type`, `mcp-session-id`, `www-authenticate`) and the
body. An `text/event-stream` body is read to its end and the event
carrying the response id is taken; a server that holds the stream open
past the result is cut at the call's time.

Rejected: a TLS crate or `rmcp`. `extension-platform` D19 and
`extension-mcp` D4 already decided both, and nothing here changes their
reasons. Rejected: a long-lived `curl`. The session is the header, not
the connection.

### D3 — The session id is memory, never a record

`MCP-Session-Id` lives in the live session and is dropped with it. A
`404` re-initializes once. Ending a session sends `DELETE` and ignores the
answer.

### D4 — A connection belongs to a plugin's server, not to an extension

A sign-in is kept per (`plugin@marketplace`, server name), bound to the
URL and the issuer recorded when it was made. Two extensions of one plugin
share it; two plugins that name the same URL sign in separately.

Rejected: one sign-in per URL for the whole machine. A plugin installed
later would ride a sign-in the operator gave another, with nothing asked.
Rejected: one per extension. The operator would approve the same account
once per drawer.

### D5 — What is kept, and where

Secret values go through `uze_platform::secrets`, one entry each (access
token, refresh token, a registered client's secret if the server issued
one), under service `uze` and an account of the connection's key. Values
are kept one per entry because the Credential Manager holds 2560 bytes.
What is not secret (URL, issuer, token endpoint, client id, scopes,
expiry) is a `Shaped` record under `state/`, named in `UzeHome` and
`owned_paths()` as a record: deleting it costs the operator a sign-in.
Nothing goes to `config.toml`, a receipt or generated configuration.

### D6 — Sign-in is the operator's, and shows two hosts first

`Sign in` on the Extensions screen and `uze extension sign-in` on a
terminal are the only starters, under the rule consent already follows
(`extension-security`: never from an agent, refused without a terminal).
Before the browser opens UZE shows the server's host and the
authorization server's host and waits for the operator: discovery is
driven by the server's own answer, and the person is the check that it
did not point somewhere unexpected.

### D7 — The flow

1. An unauthenticated `initialize`; a `401` gives `resource_metadata`,
   else the well-known paths are tried.
2. Authorization-server metadata by RFC 8414, then OIDC discovery; the
   `issuer` must match and `S256` must be listed.
3. A client id: one the entry declares (`oauth.client_id`), else Dynamic
   Client Registration as a native public client.
4. A listener on `127.0.0.1`, a port the system picks, a path with a
   random segment, alive for this sign-in and at most five minutes.
5. The browser, through the opener the workspace already has; the URL is
   also printed for a machine whose browser is elsewhere.
6. The code is taken only with the `state` sent (and `iss` where the
   server gives one), exchanged with the verifier and `resource`.

Discovery and token requests go through the same `curl` run, to `https`
hosts only, never to an address literal or a private, loopback or
link-local name, with no redirect followed.

Rejected: a device-code flow. Neither vendor documents one for its MCP
server. Rejected: a fixed port. RFC 8252 lets the port vary, and a fixed
one is a thing another program can sit on.

### D8 — A pasted token is a second way in, chosen by the operator

`Use a token` keeps a bearer token typed into the masked field the
Extensions screen already has for a secret preference. It covers GitLab's
fine-grained token and a service key, and a server whose OAuth is turned
off.

### D9 — One renewal at a time

Renewal happens before a call when the access token is within a minute of
its expiry. It takes an exclusive lock on the connection's record, reads
the record again, and renews only if the token is still the stale one.
Both vendors rotate refresh tokens, and a rotated token used twice ends
the whole grant.

### D10 — Scrubbed, not tainted

The transport replaces every kept token found in a result or an error
with `[secret]`. A run is not tainted as a `fetch` with a secret is
(`extension-platform` D18): there the script is handed the secret's
effect on a request it wrote; here it writes neither the request nor the
header.

### D11 — Consent compares where a server is

`Wants` gains, for each server an `mcp` node names, its kind and, when
remote, its URL. A change holds the update like a new grant and deletes
the connection. `grant_meaning` takes the resolved server so a remote
tool reads "calls this tool on `<host>`, signed in as you". Install trust
is unchanged (`audit-consent-covers-execution` D4): a remote entry runs
nothing at install, and nothing is sent before consent and sign-in.

### D12 — One spelling of `type`

`http` and `streamable-http` mean the same entry, in the authoring check
and in the reader. `sse` is delivered to a harness as before and refused
for an extension.

### D13 — "Needs sign-in" is something the operator can fix

It is a withheld state beside "needs consent": counted in the bar's
warning, listed on the Extensions screen with its action. It is not the
"does not apply here" of `extension-anywhere`.

## Decisions after review

An independent design review read this change against the code and the
protocol's sources on 2026-12-31. What it changed is recorded here; where
a decision above says otherwise, these stand.

### D14 — The confirmation says where the credential goes (amends D6, D7)

Discovery is driven by the server, so a server could name a real vendor's
authorization server and receive what it issues. Three things close that:
the protected-resource metadata is read only from the server's own origin
and refused unless its `resource` is the server's URL (RFC 9728 §3.3);
nothing is asked of the authorization server, registration included,
before the operator confirms; and the confirmation states the direction
("`<issuer>` will issue a credential UZE sends to `<server URL>`"), the
scopes and the client id, with the difference called out when the two
hosts differ. A registered client's name carries the server's host, so
the vendor's own page shows it too.

Rejected: refusing an authorization server on another host. Atlassian's
is; the operator is told instead.

### D15 — Every endpoint is `https` at a named host (amends D7)

The claim that discovery avoids "private" names is dropped: `curl`
resolves names, UZE cannot know where one points, and a self-managed
GitLab on an intranet is a private host that must work. What is enforced
is checkable: every endpoint of a sign-in (metadata, authorization, token,
registration, revocation) passes the same URL rule as the server, and the
authorization URL handed to the browser opener is `https` only.

### D16 — A server's URL is a name and a path (amends 1.2 as built)

The reader refuses an address in any notation (a host whose last label is
numeric), a query, a fragment, a `..` segment, non-ASCII, and an entry
naming both `command` and `url`. These are rules of the MCP entry, not of
the shared URL rule: `fetch` keeps queries, which it needs.

### D17 — The redirect path is fixed, the port is not (amends D7)

The listener answers `/callback` on a port the system picks. RFC 8252
exempts only the port from exact matching, and GitLab matches the rest
exactly. Without a declared client id UZE registers a client per sign-in
with that sign-in's redirect; a declared `oauth.client_id` must have been
registered by its owner with `http://127.0.0.1/callback`, and is shown at
consent and in the confirmation. The listener takes `GET` only, checks
`Host`, answers a fixed page that reflects nothing, and requires `iss`
where the metadata says the server sends it. Where the browser is on
another machine the operator pastes the redirected URL back, as `gh` and
`gcloud` allow.

### D18 — Consent compares servers always, and use checks again (amends D11, D4)

`judge` compares reads only when the extension's own directory changed,
and `mcp.json` is outside it. Servers are compared on every judgment, as
grants are: kind, URL and `oauth.*`, for every server an `mcp` node names,
in whichever plugin declares it. An accepted record with no server
recorded is held when the entry is remote. A connection belongs to the
plugin that declares the server; an extension of another plugin that names
it says so in its grant ("signed in through `<plugin>`"). Deletion on
change is not relied on: the transport refuses a credential whose recorded
URL or issuer differs from the entry it is about to call.

### D19 — Headers are read from a file, and nothing enters the config unchecked (amends D2)

`%header{}` needs curl 7.84 and Ubuntu 22.04 ships 7.81. Response headers
are written with `--dump-header` into the run's scratch directory and the
last block is read. A value that goes into curl's config is validated
first: a session id is visible ASCII (0x21 to 0x7E), a token is `token68`.
The session id, the code, the verifier, the tokens and a client secret go
on stdin only.

### D20 — Protocol `2025-06-18`, and a stream ends at its answer (amends D2, D1)

The session keeps the version `initialize` negotiated and sends it as
`MCP-Protocol-Version`; the transport seam carries it. UZE asks for
`2025-06-18`, which both vendors speak and under which a server does not
close a stream before answering. Reading stops at the event that answers;
a stream that ends first is a failure, never an empty result. The 1 MiB
bound is on the result. A remote call's default time stays 30 s.

### D21 — A `401` in use renews once (amends D9)

Discovery happens only inside a sign-in the operator started. A `401` on a
call renews once and repeats; a second one ends in "needs sign-in".
`resource` is sent on renewal. The token and revocation endpoints are
recorded at sign-in and are the only places a refresh token goes.

### D22 — The operator's proxy and certificate settings apply

A token-bearing run keeps `HTTPS_PROXY` and the CA variables `curl` reads,
as `fetch` does. A corporate proxy is the common case, and TLS to the
server still ends at the server unless the operator's own trust store says
otherwise. Whoever can set that environment can already read the token at
rest. `SECURITY.md` states it.

Rejected: clearing them for these runs. Sign-in would fail on the
networks most likely to use this, with nothing gained against a party who
controls the operator's session.

### D23 — Storage says what it can hold (amends D5)

A value longer than the store takes is split across numbered entries and
joined on read, so a long token works under the Credential Manager's
limit. The requirement reads "is handed", not "sees": a program running
as the operator can read the operator's own secret store, and the
reference says so.

### D24 — The scrub reads strings, and a result is the account's data (amends D10)

The scrub runs over each decoded string of a result and over error text,
not over raw bytes, so an escaped or split echo is caught. A pasted token
is at least 16 characters. D10 stands, and its cost is written down: what
a tool answers is the operator's data at that vendor, and an extension may
keep it in its store, notify with it or hand it to an agent under the
grants it has. The consent for a remote tool says the extension reads that
account.

### D25 — Consent comes first

A server can be signed in to only for an extension whose grants the
operator accepted. Where a server lists several authorization servers the
first is taken and shown; the operator's confirmation is the choice.

## Candidate ADRs

- UZE holds credentials for remote services and signs in on the operator's
  behalf: a new trust responsibility, hard to take back once extensions
  depend on it.
- The product listens on a loopback port: the first listener outside
  tests, bounded to a sign-in.

## Risks / Trade-offs

- A plugin declares a URL that imitates a vendor → The host is shown at
  consent and again in the confirmation, which says where the credential
  goes (D14); the server's metadata must name the server itself.
- A token at rest on Linux is a file → It is the store the product already
  uses for a secret preference, `0600` in `0700` directories; the reference
  says so plainly.
- The loopback listener is reachable by other local programs → It answers
  one path with one `state`, accepts no body, and closes on success or
  after five minutes.
- A browser on Windows cannot reach a loopback port inside WSL2 where
  localhost forwarding is off → The printed URL and a pasted token are the
  ways round it; measured on WSL2 before the change is called done.
- `curl` on an old system lacks an option the run needs → The options
  used are named in the tasks and checked against the oldest `curl` the
  platforms ship; a missing one fails the call with its name.
- Dynamic Client Registration is rate-limited and can be turned off by an
  administrator → A declared `oauth.client_id` and the pasted token cover
  it.
- A stream the server never closes costs the call's whole time → The
  bound is the call's own; the reference says a server should close after
  the result.

## Migration Plan

Nothing persisted changes shape; a new record and new secret entries are
added, both forgotten with their plugin. An older build ignores them and
refuses a remote entry as it does today. Rolling back leaves the entries
in the secret store until the plugin is removed or the operator signs
out, so the rollback note says to sign out first.

## Open Questions

- Whether `uze doctor` should list connections and their expiry.
- Whether a connection should be offered at install, beside the grants,
  or only when a call first needs it. The tasks take the second.
