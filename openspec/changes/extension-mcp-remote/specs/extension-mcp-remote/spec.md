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

### Requirement: A remote server is named by a host name and a path
The `url` of a remote server SHALL name its host by a DNS name, never by an
address in any notation, and SHALL carry no query, fragment or `..`
segment. An entry that names both a `command` and a `url` SHALL be refused
rather than read as either.

#### Scenario: An address in place of a name
- **WHEN** an entry's `url` is `https://10.0.0.5/mcp` or `https://2130706433/mcp`
- **THEN** the call fails saying a remote server is named by a host name

#### Scenario: A query on the server's URL
- **WHEN** an entry's `url` is `https://tracker.example/mcp?key=abc`
- **THEN** the call fails saying the URL carries a query

#### Scenario: An entry that is both
- **WHEN** an entry declares a `command` and a `url`
- **THEN** the call fails naming both fields and nothing is started or sent

### Requirement: Consent names the host, and a moved server is held
The grants an operator accepts SHALL say, for each tool of a remote server,
the host it is called on and the plugin whose sign-in is used. An update of
any plugin that changes a named server's URL, kind or declared client,
SHALL hold every extension that names it until the operator accepts, and a
call SHALL be refused while the kept sign-in was made for another URL.

#### Scenario: A tool of a remote server at consent
- **WHEN** an extension wanting `mcp:gitlab/list_merge_requests` is offered and `gitlab` is remote at `gitlab.com`
- **THEN** the grant reads as calling that tool on `gitlab.com`, signed in as the operator

#### Scenario: An update moves the server
- **WHEN** an update changes `gitlab`'s `url` to another host
- **THEN** the extension is held naming the new host, nothing is sent there, and the kept sign-in is gone

#### Scenario: Another plugin's server moves
- **WHEN** an extension of plugin A names `gitlab` of plugin B, and an update of B changes that server's URL
- **THEN** A's extension is held too, and no call of it carries the credential kept for the old URL

#### Scenario: A sign-in made for another URL
- **WHEN** a call finds a kept sign-in whose recorded URL is not the entry's
- **THEN** the call fails as needing sign-in and no request carries that credential

### Requirement: The operator signs in, from UZE's own surfaces
Signing in to a remote server SHALL be started only by the operator, from
the Extensions screen or a `uze` command on a terminal, never by an agent,
a script or an answer. A server that asks for a sign-in and has no usable
one SHALL make its calls fail as needing sign-in, shown with the action that
does it. A server that asks for none SHALL be called without one.

#### Scenario: A call before signing in
- **WHEN** an extension calls a granted tool of a remote server the operator never signed in to
- **THEN** the call fails as needing sign-in, no request carrying a credential is sent, and the Extensions screen offers "Sign in"

#### Scenario: A server anyone may call
- **WHEN** an extension calls a granted tool of a remote server that answers without authorization
- **THEN** the call is answered, and no request of it carries a credential

#### Scenario: An agent asks to sign in
- **WHEN** an agent runs the sign-in command without a terminal of the operator's
- **THEN** the command refuses and nothing is opened

### Requirement: Sign-in is OAuth with PKCE, shown before the browser opens
UZE SHALL use the authorization-code flow with PKCE `S256`, a `state`, the
server as `resource`, and a redirect to a loopback address it listens on
for that sign-in alone. Before any request to the authorization server it
SHALL show the operator that server, the URL the credential will be sent
to, the scopes and the client id, and wait for the operator.

#### Scenario: A sign-in the operator completes
- **WHEN** the operator signs in to `gitlab` and approves in the browser
- **THEN** UZE receives the code on its loopback port, exchanges it, and the server's calls answer

#### Scenario: An authorization server without PKCE
- **WHEN** the discovered metadata does not list `S256`
- **THEN** the sign-in stops saying the server's sign-in is not safe to use

#### Scenario: What the operator confirms
- **WHEN** the operator starts a sign-in to `gitlab` at `https://gitlab.com/api/v4/mcp`, whose authorization server is `gitlab.com`
- **THEN** UZE shows that `gitlab.com` will issue a credential sent to `https://gitlab.com/api/v4/mcp`, with its scopes and client id, and contacts no authorization server before the operator accepts

#### Scenario: An authorization server on another host
- **WHEN** the server's metadata names an authorization server whose host is not the server's
- **THEN** the confirmation says the two differ, above the action that accepts

#### Scenario: A redirect answering with another state
- **WHEN** the loopback port receives a request whose `state` is not the one sent
- **THEN** it is answered as refused and the sign-in keeps waiting for its own

### Requirement: The server's own metadata must name the server
UZE SHALL read a server's protected-resource metadata only from the
server's own origin, SHALL refuse it unless its `resource` is the server's
URL, and SHALL reach every endpoint a sign-in names over `https` at a host
named by a DNS name.

#### Scenario: Metadata that names another resource
- **WHEN** the metadata served for `https://tracker.example/mcp` says `resource` is `https://gitlab.com/api/v4/mcp`
- **THEN** the sign-in stops saying the server describes another one, and no authorization server is contacted

#### Scenario: Metadata on another host
- **WHEN** the server's `401` points its metadata at another host
- **THEN** the sign-in stops and that host is not contacted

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
sent only to that server's URL, a refresh token only to the token and
revocation endpoints recorded at sign-in, and neither after a redirect.

#### Scenario: The server answers with a redirect
- **WHEN** a call is answered `307` to another host
- **THEN** the call fails naming the redirect and no request is sent to the other host

#### Scenario: Where the token is at rest
- **WHEN** the operator has signed in on Linux
- **THEN** the tokens are in files only the operator's user reads, under UZE's state, and in no configuration file or receipt

### Requirement: No extension, agent or record of a run is handed a credential
A token SHALL never be handed to a script, a view or an agent, placed in a
program's arguments or environment, or written to a log, a trace or a
cache key. An answer that echoes one, in any string of its result or its
error, SHALL have it replaced before it is used.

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

#### Scenario: The server refuses a token that has not expired
- **WHEN** a call is answered `401` with a kept token
- **THEN** UZE renews once and repeats the call, and on a second `401` the server shows as needing sign-in, with no discovery started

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
as an event stream, SHALL stop reading at the result, and SHALL start the
session again once when the server no longer knows it.

#### Scenario: A server that answers as a stream
- **WHEN** a tool call is answered `text/event-stream` and the result arrives as an event
- **THEN** the script receives that result as it would from a stdio server

#### Scenario: A stream that ends without the result
- **WHEN** an event stream closes before the event that answers the call
- **THEN** the call fails saying the server closed the stream, and is not counted as an empty result

#### Scenario: A session the server forgot
- **WHEN** a call is answered `404` for the session it names
- **THEN** UZE initializes again and repeats the call once
