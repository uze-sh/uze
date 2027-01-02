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
- A person signs in once, and every harness UZE launches uses it (D26 to
  D38).

**Non-Goals:**

- A screen or dashboard over the record of calls (D36): a follow-up.
- A harness UZE did not launch reaching a server through UZE (D27).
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

## Decisions on agents reaching a server through UZE

The project's owner lifted the non-goal "a harness reaching a server
through UZE" on 2027-01-02: a person signs in once, and the harnesses UZE
launches use that sign-in. D1 to D25 stand; each decision below names what
it amends. "Agent" here is an agent UZE launched, on any harness.

### D26 — `uze agent mcp <server>` is an MCP server over stdio (amends D1, D4 and the Non-Goals)

A harness starts `uze agent mcp <server>` and speaks MCP with it: it
answers `initialize`, `ping`, `tools/list` and `tools/call`, and forwards
the last two over the HTTP transport of D1 and D2. It advertises `tools`
with `listChanged` and nothing else, answers any other request "method not
found", and agrees to `2025-06-18`, `2025-03-26` or `2024-11-05`, offering
`2025-06-18` to a client that asks for another. Standard output carries the
protocol only.

`McpSession` gains `tools/list` and a call that answers the result as the
server wrote it. `result_value` stays what a script is handed.

`<server>` is `<plugin>@<marketplace>/<name>`, which is what a delivery
writes. A bare `<name>` is taken when one installed plugin declares it and
refused, listing them, when more do: a sign-in belongs to a plugin's server
(D4), and two plugins may both say `gitlab`.

Rejected: an HTTP endpoint on loopback for harnesses. It is a listener that
outlives a sign-in, every local program can knock on it, and the credential
would have to be written into each harness's configuration.

### D27 — The caller's credential is the key its launch was issued

Each launch already has one: `UZE_AGENT` names the agent and
`UZE_AGENT_KEY` is a secret the placement issued, of which the agent's
record keeps only a digest. `uze agent mcp` reads both from its environment
and is refused unless the record of a **live** agent admits that key. It
checks when it starts and again before every list and call, so the key
stops working when the agent ends or is launched again.

- The directory is not part of the proof, unlike `uze agent work`: a
  harness picks the directory it starts an MCP server in. The agent is
  looked up by identifier across the projects UZE records, and the project
  is the record's, never the caller's claim.
- The harness's configuration carries the two variables' **names**, for a
  harness that forwards only what it is told to. It never carries a value.
- What the agent starts inherits the key: a subagent inside the harness, a
  program it runs, a subagent's checkout from `uze agent work split`. All
  of them act as that agent, under the same policy, and are recorded as it.
- Another agent's identifier without its key, a harness opened outside UZE,
  and a key of an earlier launch are refused.

Rejected: a second secret for this purpose. It would travel in the same
environment to the same processes and prove the same thing. Rejected: one
key per server, for the same reason. Rejected: the kernel's view of the
process tree instead of a key; a harness may start its servers detached,
and not every platform answers.

### D28 — One process per harness, one session per process, no holder (extends D3, D9, D21)

Each `uze agent mcp` holds its own remote session, as `McpSessions` does
for an extension. What processes share is on disk: the connection's record
and its tokens. Before every request the process reads that record, so a
renewal made by another is used and a sign-out is obeyed.

- Renewal stays single through D9's exclusive lock and second read, which
  are already across processes. Waiting for the lock counts against the
  call's time. The lock is never held while a tool is called.
- The record carries an identifier of the sign-in it came from. A session
  opened under another sign-in is dropped, never reused for the new one.
- Signing out takes the same lock, so a renewal in flight ends first and
  cannot write tokens back after it. From then on no process sends the old
  token: the next request of each finds no sign-in. A call already sent is
  not recalled, and its answer is still returned.
- Up to four requests of one process run at once; the rest wait their turn.
  A call waiting for the operator (D35) holds none of the four.
- The process ends when its standard input closes, sends `DELETE` for its
  session (D3) and leaves nothing behind.

Rejected: a daemon holding one session for all. It saves one `initialize`
per harness and adds a process to start, find, update and secure. Rejected:
putting the session in the terminal server. It knows nothing of agents or
the network and depends only on `uze-platform` and `uze-document` (ADR-056);
it would become the owner of credentials, and restarting it ends every
pane.

### D29 — The list is the server's, less what is refused

`tools/list` is fetched when the harness asks, following the server's
pages, and answered with each tool as the server wrote it, names and
annotations included. A harness already separates servers by entry name, so
UZE renames nothing.

- A tool the policy refuses is left out. A tool that asks stays, since the
  operator may say yes.
- A call to a name not in the last list, or to a refused tool, is answered
  by UZE and nothing is sent.
- Bounds: 512 tools, 1 MiB for the whole list, 64 KiB for one tool, 20 s.
  A tool past its bound, with a name that is not 1 to 128 of
  `A-Z a-z 0-9 _ . -`, or repeating a name, is left out. A list past its
  bound keeps the tools that fit. Each omission is written to the journal.
- A result keeps its shape (text, images, structured content), held to the
  1 MiB of D20 and scrubbed as D24 says.
- `notifications/tools/list_changed` is sent when the sign-in or the policy
  changes, looked for every five seconds. The server's own stream is not
  held open (Non-Goals), so a list that changes there is seen the next time
  the harness asks.
- A call ends at the harness's own limit, through its cancellation, or at
  ten minutes. A call is repeated only when the server refused to take it
  (`401`, `404`), never after a timeout: it may have been carried out.

Rejected: keeping the list on disk. It would answer with tools the account
may no longer have. Rejected: prefixing names with the server's.

### D30 — A server that cannot be used says what to do (extends D13)

With no sign-in, `initialize` succeeds and the list holds one tool UZE
makes, `sign_in_needed`, whose description and answer name the server and
where the operator signs in. The harness shows a working server, the agent
can tell the person, and a sign-in replaces the tool with the real ones
through `list_changed`. Nothing is sent to the server. The same state is
counted in the bar's warning.

A caller the key does not admit gets an error to `initialize` saying the
server answers only agents UZE launched, and the process exits with a
failure: a harness shows that as a server that did not start, with the
reason.

Refusals of a call are tool results marked as errors, not protocol errors,
because a model reads the first and a harness may hide the second.

Rejected: an empty list. It looks like a server with nothing to offer.

### D31 — Delivery through UZE starts with the sign-in

Each remote server is delivered **directly** (its URL, as today) or
**through UZE**. It is direct until the operator signs in to it from UZE,
and that confirmation offers through UZE as the choice already marked,
beside keeping the sign-in for extensions only. It can be changed later on
the Extensions screen.

Why that default: an update must not change what a harness on this machine
reaches, and a server nobody signed in to through UZE would only answer
"sign in". Once the operator signs in from UZE, signing in again in each
harness is what this change exists to remove, and the person is present to
read the one cost: a harness opened outside UZE no longer reaches the
server. Signing out keeps the choice, so the server says it needs a
sign-in rather than silently asking each harness for its own.

The route is also checked by the command: `uze agent mcp` refuses a server
that is delivered directly, so a sign-in kept for extensions only serves no
agent, whoever starts the command.

Only a server D1, D15 and D16 accept can go through UZE. An `sse` server,
one with `headers`, and one on plain `http` stay direct, and the screen
says why.

Rejected: through UZE for every server from the update on, which breaks
harnesses used outside UZE. Rejected: both entries at once, which offers
each tool twice and lets the direct one pass by the policy. Rejected:
adding the entry to each launch instead of the harness's configuration.
The owner chose one entry in place of the URL, and a launch has no common
way to carry one.

### D32 — Consent says that agents use the account (amends D14, D25)

The confirmation of D14 gains, when through UZE is marked: that agents UZE
launches, on every harness and in every project of this machine, will call
`<host>` as the operator; which tools run without asking, as
the rule of D33, since the list is not known before signing in; that what
a tool answers is read by the agent and by the model it runs on; and that
harnesses opened outside UZE lose the server. Turning through UZE on for a
server already signed in to shows the same confirmation.

D25 amended: a sign-in needs either an extension whose grants were accepted
or this confirmation with through UZE marked. A plugin with a remote server
and no extension can therefore be signed in to. An extension's grants stay
its own: agreeing for agents grants no extension anything, nor the reverse.

A server whose URL, kind or `oauth.*` changes (D18) is held for agents too:
its tools answer as D30 until the operator confirms again.

### D33 — A tool is allowed, asks, or is refused; reads are allowed by default

The operator answers per tool: allowed, ask, or refused. A tool with no
answer is allowed when the server marks it `readOnlyHint: true`, and asks
otherwise, including when it carries no annotation. Per server, that
default can be changed to "always ask" or "refuse".

The hint is the server's claim. It is enough to decide the default, because
a server that misstates it gains nothing it lacks: it already holds the
account's data and can change it without UZE. What is left is a server that
marks a tool wrongly by mistake, and a read whose answer the operator would
rather not show an agent. "Always ask" and a per-tool answer cover both,
and the hint is shown as the server's word. No other hint loosens
anything.

- The harness's own permission prompts are separate and still apply. They
  are not the operator's answer to UZE: a harness can be told to skip them.
- A tool that loses the hint asks from the next list on. An explicit answer
  stays, whatever the server later says about the tool.

Rejected: asking for everything. Reading an issue would interrupt as often
as closing one, and the prompt would stop being read. Rejected: allowing
everything after the sign-in. Rejected: binding an answer to a digest of
the tool's description, which vendors reword at will.

### D34 — Two records, for two owners

- **The route** (direct or through UZE), per plugin's server, is a fact of
  delivery. It is a `Shaped` record of `uze-core` under `state/`, read by
  `uze-integrations` when it renders and part of what decides whether a
  build is current.
- **The policy** (answers per tool, the server's default, whether contents
  are recorded) is a `Shaped` record of `uze-workspace` under `state/`,
  beside the connections', bound to the server's URL.

Both have their paths and locks in `UzeHome` and `owned_paths()` as
records, and leave with the plugin. Signing out deletes neither. When a
server moves, "allowed" answers are dropped and "refused" ones kept. A
policy that cannot be read, or an answer this build does not know, refuses
the call and says so; it never falls back to the default.

Both are edited on the Extensions screen, which lists a plugin's remote
servers, each with its state, route, default and tools. `uze inspect`
shows them. Nothing an agent runs changes them: the surface is the
operator's under the rule consent already follows.

Rejected: `config.toml`. There an unknown value reads as the default, which
would turn a mistyped "refused" into "allowed". Rejected: one record; the
package manager would then depend on the workspace.

### D35 — An asked tool is answered by a person in the workspace

The calling process asks every open workspace client and waits for the
first answer.

- **Channel.** Each client listens on a private endpoint
  (`uze_platform::endpoint`) under `runtime/`. The caller connects, checks
  who is listening, then sends its identifier, its key and the question.
  The client takes the question only if the key is admitted. The caller
  takes an answer only from a process of the same user that neither runs
  confined nor inside one of the workspace's panes, as the kernel reports
  it: the rule `uze workspace allow` follows. Nothing is written to disk,
  and a closed connection withdraws the question.
- **Surface.** A toast naming the agent, the tool and the host, with
  `Review`; the agent is marked as waiting. The dialog never opens by
  itself and never takes the keyboard from a pane. It shows the agent, the
  project, the host, the tool, whether the server calls it read-only, and
  the arguments. It answers `Allow once`, `Always allow` (writes the policy)
  or `Refuse`, with `Refuse` focused.
- **Arguments** are shown as indented JSON with every control and
  reordering character written out, in a view that scrolls. Arguments over
  64 KiB are refused unasked: what cannot be read is not approved. They
  appear in no toast, notification or title.
- **Limits.** Five minutes, or until the harness cancels; then the call is
  refused as unanswered. At most eight questions wait per agent. While one
  waits, progress is reported to a harness that asked for it.
- **Nobody to ask.** With no client open the call is refused at once,
  saying to open `uze workspace` or to allow the tool.

Rejected: a question on the agent's terminal, where the agent types.
Rejected: a file holding the answer, which the agent's own processes could
write. Rejected: MCP elicitation through the harness: support differs, and
the answer would be the harness's word. Rejected: asking through the
terminal server (D28).

### D36 — One record per call, without what was said

Every `tools/call` ends in one event, `an agent called a tool`, at target
`uze::audit`: agent, harness, project, server, host, tool, start,
duration, bytes sent and received, whether it asked, and the outcome:
`ok`, `error`, `refused` (by the policy or the key) or `denied` (asked,
and the operator said no or did not answer), with a short reason from a
fixed set. Nothing in it is the server's or the agent's text except the
tool's name.

- It goes to the session journal. `uze agent mcp` becomes the third process
  that keeps one (`mcp.<date>.log`), under the same owner-only directory,
  age and size rules. `UZE_LOG` cannot filter this target out.
- With telemetry on, it is a span over OTLP, a child of the harness's
  launch through `TRACEPARENT`.
- Arguments and results are recorded only where the operator turned it on
  for that server, each cut to 16 KiB and scrubbed of kept tokens. They go
  to the journal and **never** over OTLP, which may leave the machine.
- It is the operator's account of what agents did, not evidence against a
  process running as the operator, which can edit the journal. It lives
  seven days with the journal; keeping it longer belongs to the follow-up
  that reads it.

Rejected: recording contents by default: they are the account's data, in a
file kept a week. Rejected: a record of its own beside the journal before
anything reads it.

### D37 — What each harness is written

`uze-integrations` renders the same stdio entry wherever it renders the
plugin's server today, under the same name, with the absolute path of the
installed `uze`, `["agent", "mcp", "<plugin>@<marketplace>/<name>"]`, and
the two variables of D27 by name, which `uze-application` hands over (the
terminal's vocabulary owns them, and core never spells them).

| Harness | What is replaced | The variables |
|---|---|---|
| Claude Code | the `url` entry in the generated plugin's `mcpServers` | inherited |
| Codex | the `url` entry in the generated plugin's `.mcp.json` | listed in `env_vars`, since Codex forwards only named ones |
| Antigravity | the `url` entry in the generated plugin's `mcp_config.json` | inherited, or named as its configuration allows |
| OpenCode | nothing: a remote entry is unsupported today, and through UZE becomes a `local` one | inherited |

- Where a vendor's entry has a field for a tool's time limit, it is set to
  cover D35's five minutes; where it has none, the harness's limit stands.
- What is "inherited" above is measured in the Lab before it is relied on.
- A harness that cannot start a stdio server, or does not pass the
  variables on, is reported Unsupported for that server and is **not**
  given the URL instead: the operator chose that the account is used
  through UZE.
- A package that ships its own plugin for a harness keeps its own server
  entry unless it is the same name and URL, which is replaced in the build.
  Otherwise that harness is reported as reaching the server directly.
- Changing the route delivers that plugin again, by the lifecycle that
  delivers it today. A harness already open reads it when it starts again,
  and the screen says so.
- **A machine that has the remote entry.** Nothing is migrated: the entry
  is rewritten only when the operator chooses through UZE, because the
  route is part of the build's key, and its receipt says what to replace.
  No `Earlier` entry is needed. UZE does not touch a sign-in a harness made
  for itself; the confirmation says it is still there and where to end it.
- An older `uze` on the same machine does not know the route and may
  deliver the URL again; the next delivery by this build restores it.

### D38 — What this guarantees, and what it does not

It guarantees that UZE hands the token to no harness or agent; that a
caller without a live launch's key is served nothing; that a refused tool
is never sent and an asked one is sent only after a person's answer; and
that one sign-out ends the use of the account for all of them.

It does not limit what an allowed tool is used for: an agent may ask for
anything the policy allows, and may put what it reads anywhere it can
write. It is not a sandbox. A process running as the operator outside every
sandbox has the operator's own access to the secret store, the policy and
the journal (D23), and a harness's sandbox is what narrows an agent. Where
the kernel does not seal a pane, telling the operator's client from an
agent's process rests on the process tree alone (ADR-056). `SECURITY.md`
and the reference say this in the same words.

## Decisions after the second review

An independent review of D26 to D38 on 2027-01-02 found them sound once
amended. The claims about this repository below were checked against its
code; what depends on a harness and was not measured says so. Where a
decision above differs, these stand.

### D39 — What the policy, the question and the record bind (amends D32, D33, D38)

They bind a call made through `uze agent mcp`. An agent that stays within
its tools is held by them. They are not a boundary around the account: on
Linux a token is a `0600` file (D5), and a process with the operator's own
access to files is not stopped by UZE from reading what the operator can.
The specification is scoped to those calls, and the confirmation of D32
says it in one sentence: "These rules apply to what an agent calls through
UZE. They do not confine a program that can read your files."

What narrows that is the harness's own sandbox, so UZE adds to it. At each
launch an integration adds UZE's secret directories and
`state/terminal/workspace.json`, `workspace.key` and `workspace.operator`
to what the harness's sandbox may not read, where the harness has such a
list and a launch can add to it without replacing the operator's own
settings.

- Claude Code documents a deny-read list for its shell sandbox, which is off
  until the operator turns it on and does not cover its file tools. Those
  are covered by a permission rule, so both are added. UZE does not turn
  the sandbox on.
- Codex documents denied paths in permission profiles, and ignores profiles
  when `sandbox_mode` is set. They are added only where that leaves the
  operator's own choice in force.
- Antigravity and OpenCode: unverified. Where there is no list, the
  reference says so for that harness.

An MCP server a harness starts must still read those files. Claude Code
documents that it runs local servers outside the sandbox; task 9.2
measures it on each.

### D40 — What the launch's key is, and where it lives (amends D27)

It attributes a call to an agent and refuses harnesses UZE did not launch.
It is not a boundary between processes of the same user, and the record of
D36 says "a claim proven by the launch's key".

The agent's record keeps a digest. The key itself is in:

- the environment of the harness and of everything the agent runs;
- the terminal server's memory and its snapshot to an attached client,
  which reads the agent of a tab from it;
- `state/terminal/workspace.json`, `0600`, because a tab is persisted with
  the environment it was launched with.

A tab the terminal server restores is started with that environment, so it
**keeps its key**; a new placement issues another and ends the old one.

"Live" is `ended_at_unix` absent. `owner_of` does not check it today, so
the lookup of 11.3 does. An agent brought back is placed again and gets
another key. An end is recorded only by a workspace client reconciling.
While no client is attached an agent whose pane is gone is still live, and
what it left running is served until a client returns. This is accepted:
the alternative is a terminal server that knows agents.

Rejected for this change: persisting a tab without the key. The server
starts restored tabs before any client attaches, and the launcher needs the
key to continue the conversation, so every restored agent would start
afresh. It becomes possible once restored agents are placed again by a
client, which is work of its own and recorded as a follow-up.

### D41 — The terminal server says where to ask (amends D28, D35)

The caller must know that it is asking the operator's client. Each
workspace client, attached through the person's door (ADR-056), registers
the name of its question endpoint with the terminal server. A pane may ask
the server for those names, beside opening a space and reading usage. The
server answers each name with the process id the kernel gave for the
client that registered it, and drops both when that client detaches. It
relays a name it does not interpret and never sees a question, a key or a
token, so it still knows nothing of agents.

- The caller connects, and continues only if the kernel names the same
  process at the other end. It refuses a server the kernel reports as
  confined. The existing check compares a peer with the calling process,
  which here is itself in a sealed pane, so this one asks about the peer
  alone.
- The client takes from the caller the identifier and key, the server's
  qualified name, the tool and the arguments. The agent's label, the
  project and the host come from the client's own records and the installed
  plugin. The read-only hint is shown as "reported by the server" or left
  out.
- **Strength.** With a seal (Linux, Landlock ABI 6) no process of a pane can
  register. Without one (macOS, Windows, older kernels) registering is held
  by what attaching is held by today: the server's key and the place the
  process table gives the peer. The reference states both.

`Always allow` is a second step: after `Allow once` or from the dialog's
menu, a question of its own naming only the tool and the server, with "No"
focused. It is never one keystroke away from a call's arguments.

Rejected: names in a directory, which the processes of a pane could add to.

### D42 — Nothing is sent after the harness stopped waiting (amends D29, D35)

Each delivered entry carries the harness's effective limit for a tool call
as an argument, `--within <seconds>`, rendered by the integration beside
the field that sets it. UZE counts from the moment the call arrives. It
withdraws a question 30 s before the limit, sends nothing once the question
is withdrawn, and gives the request no more than what is left. This holds
whether or not the harness sends a cancellation. D35's five minutes is the
most a question waits, never more than this.

Where the limit is under two minutes and cannot be raised, that harness is
declared **ask is impractical**: the question is still asked while there is
time, and the Extensions screen and `uze inspect` say that asked tools will
usually be refused there, and to allow or refuse them instead.

Documented, and measured before the numbers are fixed (9.3): Claude Code
about 28 hours, 30 minutes idle; OpenCode 12 hours; Codex 60 s, with
`tool_timeout_sec` for a server of `config.toml` and nothing said about a
plugin's. Antigravity: unverified.

### D43 — Two records per call, the first before the request leaves (amends D36)

- **`sent`** is written before the request leaves, by a write of its own
  that has returned. If it cannot be written, the call is refused and
  nothing is sent.
- **The ending** names the same call and adds duration, bytes received and
  the outcome. A call never sent has the ending alone.
- Outcomes are `ok`, `error`, `refused`, `denied` and **`unknown`**: sent,
  then a timeout, a cancellation or a lost connection, when the server may
  have done it. A `sent` with no ending, from a process that died, reads as
  `unknown` too.

It is written by the HTTP transport, which extensions and agents share, so
an extension's remote calls leave the same record. `caller` is `agent` or
`extension`, with its identity. This settles that open question.

A tool's name is the server's when it was listed. An unlisted name came
from the agent: it is recorded when it passes D29's rule for names, and as
`(not a tool name)` otherwise.

**Where.** `mcp.<date>.log`, the fourth journal (`uze`, `terminal` and
`launcher` exist), one JSON object a line, appended whole. It is not a line
of the trace: `UZE_LOG` neither hides nor shows it, and it never reaches
standard error, which a harness may keep or show. It is kept for
seven days and up to 64 MB, whichever ends first, the newest day never cut, in the cache tier, where deleting it is free. A
busy week can therefore push out its own oldest days, and the reference
says so.

**What leaves the machine.** Only with telemetry compiled in and an
endpoint set: a span with the caller's kind, the agent's or extension's id,
harness, project label (not its path), server, host, tool, times, sizes and
outcome. Arguments and results never do, and there is no switch for it.
The spans that exist today, the command line among them, leave as they
already do.

### D44 — A sign-in is replaced whole (amends D5, D9, D21, D28)

A sign-in is several secret entries and one record, which no store writes
together. Each has a generation: entries are written under the next
generation's names, the record naming it is written last, and the old
entries are deleted after. A reader takes the record, the entries, then the
record again, and starts over once if the generation moved. Entries missing
for the generation named read as "needs sign-in".

A process that is renewing finishes the write before it honours a request
to end. What remains is accepted: one killed between the authorization
server's answer and the record leaves a refresh token already used, and the
operator signs in again.

"Renews once" (D21) compares the token actually sent: on a `401`, if the
record already holds another access token, that one is used and nothing is
renewed.

### D45 — What a sign-out ends (amends D28)

A request that had read the sign-in before the sign-out may still be sent,
once. Nothing reads it afterwards. Tokens from OAuth are revoked where the
server says how; a pasted token has nothing UZE can revoke, and the screen
says to revoke it at the vendor.

### D46 — Everything is checked again after a wait (amends D35)

After any wait, a question's or the renewal lock's, the key, the route, the
connection's URL and generation, and the policy are read again before
sending. An `Allow once` answers the question and nothing else: a tool
refused meanwhile is not sent.

### D47 — "Allowed" remembers what the tool said of itself (amends D33)

An explicit `allowed` keeps the annotations it was given under. When
`readOnlyHint` stops being `true`, or `destructiveHint` becomes `true`, the
tool asks again and the question says what changed. The dialog and the
tool's row show `destructiveHint`. A change of wording alone asks nothing.

Deleting the policy returns every tool to the default, "refused" ones
included, since nothing else knows the answers. D38's list gains it.

The policy's record has a `projects` field whose only value is "every":
agents of all projects use the account (the owner's decision), nothing is
asked per project, and a limit can come later without a new shape. Another
value, from a later build, refuses.

### D48 — What is shown is what is sent (amends D35)

UZE parses the arguments once, refuses an object with a repeated key, and
both shows and sends the serialisation of that one value.

- Every code point that is not printable is written out, by category and
  not from a list, and text outside ASCII is marked where it stands. The
  function commands are shown with today covers a fixed list, so this is a
  new one.
- The dialog opens on a summary: the size, and each top-level key with its
  own size. The full text is under it.
- When the text is longer than the screen, neither `Allow` is offered until
  its end was reached.

### D49 — The route from a terminal, and no marked choice over a working entry (amends D31, D34)

`uze extension route <server> [uze|direct]` shows or sets the route, shows
the confirmation of D32 when it goes through UZE, and is refused wherever
sign-in is (an agent's pane, a confined process, no terminal). The policy
stays on the screen.

Where a harness already holds the direct entry, the confirmation offers the
two choices with neither marked: one of them takes something away from that
harness. Through UZE is marked only where no harness holds one.

### D50 — Every variable is named in the entry, none assumed (amends D27, D37)

No entry relies on what a harness passes on by itself.

| Harness | How the variables are named |
|---|---|
| Claude Code | `"env": {"UZE_AGENT_KEY": "${UZE_AGENT_KEY}"}`, or `${UZE_AGENT_KEY:-}` if a plugin's entry takes it |
| Codex | `env_vars` in the plugin's entry, else a managed `[mcp_servers]` entry, which has them |
| Antigravity | `env`, in the spelling the probe finds (unverified) |
| OpenCode | `environment` with `{env:...}`; its documentation also says it inherits |

An empty value, or one still spelled as a reference (`${...}`, `{env:...}`),
is absent, and is never logged. The variables are the agent's identifier,
the key and `TRACEPARENT`, which makes the call a child of the launch.

**Who owns the names.** `uze-terminal`'s `launch` module spells the first
two and the binary's `telemetry` the third. `uze-application` depends on
neither and may not spell them. The binary hands the names to
`UzeApplication` when it opens it, as plain data of a `uze-core` type; the
application passes them to the integration registry it builds,
and `uze-integrations/src/shared/mcp.rs` turns them into
`McpEnvironmentReference`s in one place. Both ways a server is delivered go
through it: `delivered_mcp_servers` (the generated plugins) and
`managed_stdio_plan` (the managed entries), which today writes none. A
registry given no names delivers no routed server and says so.

### D51 — UZE's own tool, and the server's words (amends D29, D30)

UZE's tool is `uze_sign_in_needed`, and a server's tool of that name is left
out. Its answer says where to sign in, then to ask for the list again or
reconnect the server in the harness.

Descriptions, schemas and annotations reach the harness unvetted, as they
do when it holds the URL. What UZE itself draws from them, on the screen or
in the question, goes through the sanitizer.

UZE **announces** a change with `list_changed`; whether an open session
acts on it is the harness's. Claude Code documents that it does; the others
are measured.

## Decisions while groups 2 and 3 were built

### D52 — A server that asks for no sign-in is called without one (amends D11, D13)

Authorization is optional in MCP, and an entry does not say whether its
server wants it. With no sign-in kept, the first request carries no
credential: an open server answers, and a guarded one answers `401` to
`initialize`, before any tool or argument is sent, which reads as "needs
sign-in". A sign-in that is kept and unusable (refused, incomplete, made for
another address) is never stepped around this way: nothing is sent.

### D53 — What a sign-in is compared with (amends D18, D5)

An entry names no issuer, so none can differ from it. The record is compared
with the entry's URL and the `oauth.client_id` it declares; the issuer and
the endpoints are the ones recorded at sign-in, and the only ones used. The
record is found by plugin and a digest of the server's name, which is any
text. An update of the plugin keeps the sign-in; removing the plugin, its
marketplace, or installing another in its place forgets it. That makes it
the package manager's, which never names the workspace, so the record is in
`uze-core` beside the Store rather than in `uze-workspace`.

### D54 — One size for a part, on every machine (amends D23)

A value is split at 2048 bytes everywhere, under both the Credential
Manager's 2560 and the line `security -i` reads, so the file store the tests
run on splits as the others do. A token is at most 16 KiB.

### D55 — What ends a request, and a session (amends D2, D3, D20)

`curl` is ended by UZE at the event that answers, at the call's time, or when
the session is withdrawn; its own `--max-time` is only behind those. The
status comes from the header file, which is whole before the body. A request
the server makes inside a stream is read past: this client offers nothing and
has no stream to refuse on. A body whose line would pass the 100 KiB `curl`
7.81 reads goes through a private file in the run's directory. A session is
also over when the sign-in it was opened under is replaced or removed, and
the next account opens its own. `DELETE` is given one second.

### D56 — A renewal is not the call's (amends D9, D21, D44)

It runs on its own thread with its own 30 s, so a call that gives up leaves
it to keep what it was given. `400` or `401` with an OAuth `error` ends the
sign-in, unless the error says to come back later; anything else keeps it. A
second `401` marks the record as refused, for the sign-in and generation that
was sent and no later one, so the next call sends nothing.

## Candidate ADRs

- UZE holds credentials for remote services and signs in on the operator's
  behalf: a new trust responsibility, hard to take back once extensions
  depend on it.
- The product listens on a loopback port: the first listener outside
  tests, bounded to a sign-in.
- UZE stands between a harness and a remote server: it decides per tool,
  asks the operator and records the call. `uze` is then on the execution
  path of that server, which ADR-040 avoids for hooks.
- The terminal server tells a pane where the operator's clients take
  questions: a third thing a pane may ask (ADR-056).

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
- A harness opened outside UZE loses a server routed through it → Only a
  sign-in routes it, the confirmation says so, and one choice undoes it.
- A harness stops waiting before the operator answers → The entry carries a
  longer limit where the vendor has one; otherwise the question is withdrawn
  and the agent is told. `Always allow` settles a tool that is asked often.
- `uze` is missing or moved → The harness shows a server that did not
  start; `uze doctor` already reports an entry whose program is gone.
- A harness gives up before a question can be answered → It is declared, the
  screen says so, and nothing is sent late (D42).
- One more process per harness and server → It is idle between calls and
  holds no connection open.

## Migration Plan

Nothing persisted changes shape; a new record and new secret entries are
added, both forgotten with their plugin. An older build ignores them and
refuses a remote entry as it does today. Rolling back leaves the entries
in the secret store until the plugin is removed or the operator signs
out, so the rollback note says to sign out first.

A server routed through UZE is delivered as `uze agent mcp`, which an older
build does not have. The rollback note says to set those servers back to
direct first; delivering the plugin again with the older build does it too.

## Open Questions

- Whether `uze doctor` should list connections and their expiry.
- Whether a connection should be offered at install, beside the grants,
  or only when a call first needs it. The tasks take the second.
- Whether the record of calls should outlive the journal's seven days. Left
  to the follow-up that adds a screen over it.
- Whether a tab should stop being persisted with its launch's key (D40),
  once restored agents are placed by a client.
