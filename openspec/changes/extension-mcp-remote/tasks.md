## 1. The transport seam

- [x] 1.1 Split `McpSession`'s JSON-RPC from its stdio wire behind a transport trait; the stdio tests pass unchanged
- [x] 1.2 Read a remote entry in `uze-integrations/src/shared/mcp.rs` (https, port 443, no user information, no `headers`, `http` or `streamable-http`), with the refusals the spec names
- [ ] 1.4 Tighten the reader (D16): refuse an address in any notation, a query, a fragment, a `..` segment, non-ASCII, and an entry with both `command` and `url`; test each
- [ ] 1.5 Keep the negotiated protocol version in the session and carry it through the transport seam (D20)
- [x] 1.3 Accept `http` and `streamable-http` alike in the authoring check, and test both spellings

## 2. Requests through `curl`

- [ ] 2.1 Extend `program::curl` to take the call's time and read response headers from `--dump-header` in the scratch directory (D19); check every option against curl 7.81
- [ ] 2.5 Validate what enters curl's config (session id, tokens) and test that a value with a line break or a quote is refused
- [ ] 2.2 HTTP transport: `initialize`, the negotiated `MCP-Protocol-Version`, `MCP-Session-Id`, a JSON answer and an event-stream answer read up to its answer, the 1 MiB bound on the result, a stream that ends early as a failure
- [ ] 2.3 Re-initialize once on `404`; `DELETE` on drop; a redirect fails the call
- [ ] 2.4 A fake remote server in `uze-testkit` (JSON, stream, `401`, `404`, redirect, slow) and transport tests over it

## 3. Connections

- [ ] 3.1 The connection record in `uze-workspace` (`Shaped`), its paths in `UzeHome` and `owned_paths()` as records, forgotten with the plugin
- [ ] 3.2 Token entries through `uze_platform::secrets`, a long value split across numbered entries (D23); test a 6000-byte token on each store
- [ ] 3.3 Attach the bearer token on stdin only; scrub kept tokens from every decoded string of a result and from error text (D24); test a plain, an escaped and a split echo
- [ ] 3.5 Refuse a credential whose recorded URL or issuer differs from the entry about to be called (D18), with a test
- [ ] 3.6 A `401` in use renews once, then "needs sign-in", with no discovery (D21)
- [ ] 3.4 Renewal under an exclusive lock with a second read; test two processes and a refused refresh token

## 4. Signing in

- [ ] 4.1 Discovery: RFC 9728 from the server's own origin only, `resource` equal to the server's URL, RFC 8414 then OIDC, issuer match, `S256` required, every endpoint through the URL rule (D14, D15)
- [ ] 4.7 The confirmation before any request to the authorization server: issuer, server URL, scopes, client id, the difference of hosts (D14)
- [ ] 4.8 Paste-back of the redirected URL for a browser on another machine (D17)
- [ ] 4.2 Client id: a declared `oauth.client_id`, else Dynamic Client Registration per sign-in as a native public client whose name carries the server's host, after the confirmation
- [ ] 4.3 The loopback listener: `127.0.0.1`, a system-picked port, `/callback`, `GET` only, `Host` checked, one `state`, `iss` where advertised, a fixed answer, five minutes (D17)
- [ ] 4.4 The code exchange with the verifier and `resource`; `iss` checked where given
- [ ] 4.5 A fake authorization server in `uze-testkit` and tests for the three scenarios of the sign-in requirement
- [ ] 4.6 Sign-out: delete, and revoke where the metadata names an endpoint

## 5. Consent and surfaces

- [ ] 5.1 Servers compared on every judgment (kind, URL, `oauth.*`), across the plugin that declares them; an accepted record with no server recorded is held for a remote entry; tests for a moved server of the same and of another plugin (D18)
- [ ] 5.2 `grant_meaning` names the host of a remote tool, the plugin whose sign-in is used and a declared client id, in the dialog, the Extensions screen, `uze status` and `uze inspect`
- [ ] 5.6 Sign-in is offered only for an extension whose grants were accepted (D25)
- [ ] 5.3 "Needs sign-in" as a withheld state, counted in the bar's warning
- [ ] 5.4 Extensions screen: the two-host confirmation, `Sign in`, `Use a token`, `Sign out`, following the design-system Skill
- [ ] 5.5 `uze extension sign-in` and `sign-out`, refused without the operator's terminal

## 6. Documents and architecture

- [ ] 6.1 `docs/extensions/reference.md` and the author Skill's reference: a remote entry, signing in, where a token is kept
- [ ] 6.2 `SECURITY.md` scope: kept credentials, the sign-in, and that the operator's proxy and certificate settings apply (D22)
- [ ] 6.3 Update the Mermaid diagrams under `docs/architecture/` with UZE's relationship to a remote server and its authorization server; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.4 Amend `extension-mcp` (the Non-Goal and the stdio requirement), `.agents/rules/extensions.md` ("A request leaves only through `fetch`", who holds a credential) and the invariant that a request reaches only a granted host
- [ ] 6.5 Invariants: a token reaches one host and no trace, each tied to its test
- [ ] 6.6 Record the decisions taken while implementing in `decisions.md`

## 7. Measured against the vendors

- [ ] 7.0 Stand-in servers in the testkit, so every flow is proven with nobody signing in: an authorization server (metadata, registration, authorization, token with rotation, revocation) and MCP servers shaped like the market's, namely OAuth on the server's own host with registration (GitLab), OAuth on another host (Atlassian), a pasted bearer token, a declared client id, a JSON answer and an event-stream answer, a forgotten session, and the refusals (metadata naming another resource, a `401` in use, a refused refresh)
- [ ] 7.0a A journey that drives the whole sign-in against the stand-ins: the confirmation, the browser's part played by the test, the redirect, a tool called, a renewal, sign-out

- [ ] 7.1 Sign in to GitLab's server with OAuth and with a fine-grained token, and call one tool, on Linux, WSL2, macOS and Windows
- [ ] 7.2 Sign in to Atlassian's server with OAuth and call one tool
- [ ] 7.3 Measure the loopback redirect from a Windows browser into WSL2, and write down what the operator does when it fails

## 8. Checks

- [ ] 8.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check`
- [ ] 8.2 `openspec validate --all --strict` and `uze agent rules check`
