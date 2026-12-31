## 1. The transport seam

- [x] 1.1 Split `McpSession`'s JSON-RPC from its stdio wire behind a transport trait; the stdio tests pass unchanged
- [ ] 1.2 Read a remote entry in `uze-integrations/src/shared/mcp.rs` (https, port 443, no user information, no `headers`, `http` or `streamable-http`), with the refusals the spec names
- [ ] 1.3 Accept `http` and `streamable-http` alike in the authoring check, and test both spellings

## 2. Requests through `curl`

- [ ] 2.1 Extend `program::curl` to take the call's time and answer the named response headers; check the options against the oldest `curl` each platform ships
- [ ] 2.2 HTTP transport: `initialize`, `MCP-Protocol-Version`, `MCP-Session-Id`, a JSON answer and an event-stream answer, the 1 MiB bound
- [ ] 2.3 Re-initialize once on `404`; `DELETE` on drop; a redirect fails the call
- [ ] 2.4 A fake remote server in `uze-testkit` (JSON, stream, `401`, `404`, redirect, slow) and transport tests over it

## 3. Connections

- [ ] 3.1 The connection record in `uze-workspace` (`Shaped`), its paths in `UzeHome` and `owned_paths()` as records, forgotten with the plugin
- [ ] 3.2 Token entries through `uze_platform::secrets`, one value per entry; test the 2560-byte case
- [ ] 3.3 Attach the bearer token on stdin only; scrub kept tokens from results and errors; test the echo scenario
- [ ] 3.4 Renewal under an exclusive lock with a second read; test two processes and a refused refresh token

## 4. Signing in

- [ ] 4.1 Discovery: RFC 9728 from `401` and the well-known paths, RFC 8414 then OIDC, issuer match, `S256` required, public https hosts only
- [ ] 4.2 Client id: a declared `oauth.client_id`, else Dynamic Client Registration as a native public client
- [ ] 4.3 The loopback listener: `127.0.0.1`, a system-picked port, a random path, one `state`, five minutes
- [ ] 4.4 The code exchange with the verifier and `resource`; `iss` checked where given
- [ ] 4.5 A fake authorization server in `uze-testkit` and tests for the three scenarios of the sign-in requirement
- [ ] 4.6 Sign-out: delete, and revoke where the metadata names an endpoint

## 5. Consent and surfaces

- [ ] 5.1 `Wants` carries each named server's kind and URL; a change holds the update and deletes the connection
- [ ] 5.2 `grant_meaning` names the host of a remote tool, in the dialog, the Extensions screen, `uze status` and `uze inspect`
- [ ] 5.3 "Needs sign-in" as a withheld state, counted in the bar's warning
- [ ] 5.4 Extensions screen: the two-host confirmation, `Sign in`, `Use a token`, `Sign out`, following the design-system Skill
- [ ] 5.5 `uze extension sign-in` and `sign-out`, refused without the operator's terminal

## 6. Documents and architecture

- [ ] 6.1 `docs/extensions/reference.md` and the author Skill's reference: a remote entry, signing in, where a token is kept
- [ ] 6.2 `SECURITY.md` scope: kept credentials and the sign-in
- [ ] 6.3 Update the Mermaid diagrams under `docs/architecture/` with UZE's relationship to a remote server and its authorization server; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.4 Amend `extension-mcp` (the Non-Goal and the stdio requirement) and `.agents/rules/extensions.md` (who holds a credential)
- [ ] 6.5 Invariants: a token reaches one host and no trace, each tied to its test
- [ ] 6.6 Record the decisions taken while implementing in `decisions.md`

## 7. Measured against the vendors

- [ ] 7.1 Sign in to GitLab's server with OAuth and with a fine-grained token, and call one tool, on Linux, WSL2, macOS and Windows
- [ ] 7.2 Sign in to Atlassian's server with OAuth and call one tool
- [ ] 7.3 Measure the loopback redirect from a Windows browser into WSL2, and write down what the operator does when it fails

## 8. Checks

- [ ] 8.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check`
- [ ] 8.2 `openspec validate --all --strict` and `uze agent rules check`
