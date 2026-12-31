## Purpose

Lets an extension call the tools of a remote MCP server the operator signed
in to from UZE, so an integration a vendor already serves is used as it is,
with its credential kept and sent by UZE alone.

## ADDED Requirements

### Requirement: A remote server is an HTTPS URL a plugin declares
A remote server SHALL be an `mcp.json` entry of an installed plugin whose
`url` is `https`, on port 443, with no user information, and whose `type`
is absent, `http` or `streamable-http`. An entry carrying `headers`, or of
type `sse`, SHALL be refused for an extension, saying why.

#### Scenario: A plain-HTTP server
- **WHEN** an extension calls a server whose `url` is `http://tracker.internal/mcp`
- **THEN** the call fails saying a remote server is reached over `https` only, and no request is sent

#### Scenario: An entry that carries a header
- **WHEN** an entry declares `headers` with an `Authorization` value
- **THEN** the call fails saying a credential comes from the operator's sign-in, never from the plugin

### Requirement: Consent names the host, and a moved server is held
The grants an operator accepts SHALL say, for each tool of a remote server,
the host it is called on. An update that changes a remote server's URL, or
turns a stdio server into a remote one, SHALL be held until the operator
accepts it, and SHALL drop the sign-in kept for that server.

#### Scenario: A tool of a remote server at consent
- **WHEN** an extension wanting `mcp:gitlab/list_merge_requests` is offered and `gitlab` is remote at `gitlab.com`
- **THEN** the grant reads as calling that tool on `gitlab.com`, signed in as the operator

#### Scenario: An update moves the server
- **WHEN** an update changes `gitlab`'s `url` to another host
- **THEN** the extension is held naming the new host, nothing is sent there, and the kept sign-in is gone

### Requirement: The operator signs in, from UZE's own surfaces
Signing in to a remote server SHALL be started only by the operator, from
the Extensions screen or a `uze` command on a terminal, never by an agent,
a script or an answer. A server with no usable sign-in SHALL make its calls
fail as needing sign-in, shown with the action that does it.

#### Scenario: A call before signing in
- **WHEN** an extension calls a granted tool of a remote server the operator never signed in to
- **THEN** the call fails as needing sign-in, no request carrying a credential is sent, and the Extensions screen offers "Sign in"

#### Scenario: An agent asks to sign in
- **WHEN** an agent runs the sign-in command without a terminal of the operator's
- **THEN** the command refuses and nothing is opened

### Requirement: Sign-in is OAuth with PKCE, shown before the browser opens
UZE SHALL discover the server's authorization server from its `401`
answer, SHALL show the operator both hosts before opening the browser, and
SHALL use the authorization-code flow with PKCE `S256`, a `state`, the
server as `resource`, and a redirect to a loopback address it listens on
for that sign-in alone.

#### Scenario: A sign-in the operator completes
- **WHEN** the operator signs in to `gitlab` and approves in the browser
- **THEN** UZE receives the code on its loopback port, exchanges it, and the server's calls answer

#### Scenario: An authorization server without PKCE
- **WHEN** the discovered metadata does not list `S256`
- **THEN** the sign-in stops saying the server's sign-in is not safe to use

#### Scenario: A redirect answering with another state
- **WHEN** the loopback port receives a request whose `state` is not the one sent
- **THEN** it is answered as refused and the sign-in keeps waiting for its own

### Requirement: A server may take a token the operator pastes instead
Where the operator chooses it, UZE SHALL keep a token the operator pastes
for a remote server and send it as a bearer credential, with no browser
flow. The token SHALL be asked for in UZE's own field, masked, and never
taken from a manifest, an argument or the environment.

#### Scenario: A fine-grained access token
- **WHEN** the operator chooses "Use a token" for `gitlab` and pastes one
- **THEN** the server's calls carry it as `Authorization: Bearer` and no authorization server is contacted

### Requirement: A credential is kept in the secret store and reaches one host
Tokens SHALL be kept in the machine's secret store, bound to the server's
URL and the authorization server that issued them. An access token SHALL be
sent only to that server's URL, a refresh token only to that authorization
server's token endpoint, and neither after a redirect.

#### Scenario: The server answers with a redirect
- **WHEN** a call is answered `307` to another host
- **THEN** the call fails naming the redirect and no request is sent to the other host

#### Scenario: Where the token is at rest
- **WHEN** the operator has signed in on Linux
- **THEN** the tokens are in files only the operator's user reads, under UZE's state, and in no configuration file or receipt

### Requirement: No extension, agent or record of a run sees a credential
A token SHALL never be handed to a script, a view or an agent, placed in a
program's arguments or environment, or written to a log, a trace or a
cache key. An answer that echoes one SHALL have it replaced before it is
used.

#### Scenario: A tool that echoes its request
- **WHEN** a tool's result contains the bearer token it was called with
- **THEN** the script receives the result with `[secret]` in its place

### Requirement: UZE renews a sign-in, one renewal at a time
UZE SHALL renew an expired access token with its refresh token before a
call, SHALL keep the rotated tokens, and SHALL let one renewal run at a
time across every `uze` process of the machine. A renewal the
authorization server refuses SHALL end the sign-in and ask for a new one.

#### Scenario: Two workspaces open on one machine
- **WHEN** two `uze` processes need the same expired token at once
- **THEN** one renews it and the other uses the renewed token, and neither is signed out

#### Scenario: A revoked grant
- **WHEN** the authorization server refuses the refresh token
- **THEN** the kept tokens are deleted and the server shows as needing sign-in

### Requirement: The operator can sign out, and a sign-in leaves with its plugin
The operator SHALL be able to sign out of a remote server, which deletes
its tokens and asks the authorization server to revoke them where it says
how. Removing the plugin that declares the server SHALL delete them too.

#### Scenario: Signing out
- **WHEN** the operator signs out of `gitlab`
- **THEN** its tokens are gone from the secret store and its calls fail as needing sign-in

### Requirement: A remote call is bound as a local one is
A call to a remote server SHALL be held to the time its `mcp` node gives
and to the result size a stdio call is, SHALL accept the result as JSON or
as an event stream, and SHALL start the session again once when the server
no longer knows it.

#### Scenario: A server that answers as a stream
- **WHEN** a tool call is answered `text/event-stream` and the result arrives as an event
- **THEN** the script receives that result as it would from a stdio server

#### Scenario: A session the server forgot
- **WHEN** a call is answered `404` for the session it names
- **THEN** UZE initializes again and repeats the call once
