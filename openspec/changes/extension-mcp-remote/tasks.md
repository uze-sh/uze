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
- [ ] 5.6 Sign-in is offered only for an extension whose grants were accepted (D25), or for agents once 11.3 is in (D32)
- [ ] 5.3 "Needs sign-in" as a withheld state, counted in the bar's warning
- [ ] 5.4 Extensions screen: the two-host confirmation, `Sign in`, `Use a token`, `Sign out`, following the design-system Skill
- [ ] 5.5 `uze extension sign-in` and `sign-out`, refused without the operator's terminal

## 9. The route of a server

Groups 9 to 13 come after 1 to 5, and before 6 to 8 are closed.

- [ ] 9.1 The route record in `uze-core` (`Shaped`), its path and lock in `UzeHome` and `owned_paths()`, forgotten with the plugin; direct when absent (D31, D34)
- [ ] 9.2 The stdio entry for a routed server in `uze-integrations/src/shared/mcp.rs`: the installed `uze`, the qualified server, the two variables by name handed over by `uze-application`; the route in the build key (D37)
- [ ] 9.3 Claude Code, Codex and Antigravity: the entry replaces the URL in the generated plugin; OpenCode: a `local` entry; a tool time limit where the vendor has a field. A test per integration over the rendered file, with no variable's value in it
- [ ] 9.4 A harness that cannot be served is Unsupported and given no URL; a package's own plugin for a harness is replaced only for the same name and URL, and reported otherwise; tests for both
- [ ] 9.5 Changing the route delivers the plugin again and back; a test that starts from a delivered URL, routes it, and returns to byte-identical output; an update alone changes no delivered byte

## 10. `uze agent mcp`

- [ ] 10.1 `tools/list` with pages and the raw result of a call in `McpSession`, `result_value` unchanged for scripts (D26)
- [ ] 10.2 The command: grammar, `command_performance`, the protocol over stdio with the versions of D26, cancellation, four requests at once; nothing but the protocol on standard output
- [ ] 10.3 Resolve `<plugin>@<marketplace>/<name>` and a bare name; refuse an ambiguous one, listing them, and a server delivered directly (D31)
- [ ] 10.4 Find a live agent by identifier and key across recorded projects, in `uze-workspace`, with no directory; checked at start and before each request (D27)
- [ ] 10.5 Tests of the caller: no key, another agent's identifier, an ended agent, a key of an earlier launch, a subagent of the same launch; each refusal sends nothing to the server
- [ ] 10.6 The list: what the policy refuses left out, bounds and names of D29, omissions in the journal, `list_changed` on a sign-in or a policy change
- [ ] 10.7 `sign_in_needed` when there is no usable sign-in, and the error and exit for a caller not admitted (D30)
- [ ] 10.8 The connection record read before each request; its sign-in identifier; a session of another sign-in dropped; sign-out under the renewal's lock (D28)
- [ ] 10.9 Tests across processes over the stand-in servers: eight `uze agent mcp` and one extension needing one expired token renew once; a sign-out during a renewal leaves no token; after a sign-out every process answers `sign_in_needed`; a sign-in to another account reuses no session

## 11. Policy and consent for agents

- [ ] 11.1 The policy record in `uze-workspace` (`Shaped`), bound to the server's URL, its path and lock in `UzeHome`, forgotten with the plugin, kept on sign-out; an unreadable one or an unknown answer refuses (D34)
- [ ] 11.2 The judgment: an explicit answer, else the server's default, else `readOnlyHint: true`; tests for a missing, `false` and non-boolean hint, a hint that goes away, and an unlisted tool (D33)
- [ ] 11.3 The confirmation of D32, with through UZE marked and extensions only beside it, on the Extensions screen and in `uze extension sign-in`; sign-in for a plugin with no extension; the same confirmation when the route is turned on later
- [ ] 11.4 A moved server is held for agents, its "allowed" answers dropped and its "refused" kept; tests with D18's
- [ ] 11.5 Extensions screen: a plugin's remote servers with state, route, default, tools and their answers, and recording of contents; `uze inspect` shows the same; follow the design-system Skill

## 12. Asking the operator

- [ ] 12.1 The question's channel: one private endpoint per client under `runtime/`, a tenant with its collector; the caller checks the listener before sending, the client checks the key (D35)
- [ ] 12.2 Tests of the channel: an answer from a process inside a pane or confined is not taken; a question with a key not admitted is not shown; two clients, first answer wins; a closed connection withdraws
- [ ] 12.3 The toast, the agent marked as waiting, and the dialog with `Allow once`, `Always allow` and `Refuse`; drawn-screen tests, including hostile characters in the arguments and a long value
- [ ] 12.4 Refusals: no client open, five minutes, the harness's cancellation, arguments over 64 KiB, a ninth question; each says what to do next
- [ ] 12.5 Progress to a harness that asked for it while a question waits

## 13. The record of calls

- [ ] 13.1 The event at `uze::audit` with the fields and outcomes of D36, written for every way a call ends; a test per outcome
- [ ] 13.2 `mcp.<date>.log` as a third journal under the existing age and size rules, registered with its collector; the target survives any `UZE_LOG`
- [ ] 13.3 Tests of the contents: by default no argument, result or token appears in the journal or the trace; with recording on, they are in the journal, cut and scrubbed, and never in the OTLP export
- [ ] 13.4 `docs/observability.md`: the third journal, the event, its fields and what is left out

## 6. Documents and architecture

- [ ] 6.1 `docs/extensions/reference.md` and the author Skill's reference: a remote entry, signing in, where a token is kept
- [ ] 6.2 `SECURITY.md` scope: kept credentials, the sign-in, and that the operator's proxy and certificate settings apply (D22)
- [ ] 6.3 Update the Mermaid diagrams under `docs/architecture/` with UZE's relationship to a remote server and its authorization server; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.4 Amend `extension-mcp` (the Non-Goal and the stdio requirement), `.agents/rules/extensions.md` ("A request leaves only through `fetch`", who holds a credential) and the invariant that a request reaches only a granted host
- [ ] 6.5 Invariants: a token reaches one host and no trace, each tied to its test
- [ ] 6.7 The reference, the author Skill and `SECURITY.md`: a server through UZE, who is served, the policy, the record, and D38's limits in the same words
- [ ] 6.8 Invariants, each tied to its test: no delivered file holds a credential; only a live launch is served; a refused tool is never sent; an asked one only after a person's answer; one sign-out ends all
- [ ] 6.9 `docs/architecture/`: a harness, `uze agent mcp` and the remote server; the `delivery-model` rule says why `uze` is on this path and not on a hook's
- [ ] 6.6 Record the decisions taken while implementing in `decisions.md`

## 7. Measured against the vendors

- [ ] 7.0 Stand-in servers in the testkit, so every flow is proven with nobody signing in: an authorization server (metadata, registration, authorization, token with rotation, revocation) and MCP servers shaped like the market's, namely OAuth on the server's own host with registration (GitLab), OAuth on another host (Atlassian), a pasted bearer token, a declared client id, a JSON answer and an event-stream answer, a forgotten session, and the refusals (metadata naming another resource, a `401` in use, a refused refresh)
- [ ] 7.0a A journey that drives the whole sign-in against the stand-ins: the confirmation, the browser's part played by the test, the redirect, a tool called, a renewal, sign-out

- [ ] 7.0b Extend the stand-in MCP servers with paged tools, tools with each annotation, a slow tool, a tool that echoes its request, and a log of every request received, so "nothing was sent" is read from the server
- [ ] 7.0c Lab contract, on each harness: a server routed through UZE is in the inventory, its read-only tool is called and the answer reaches the model, with the two variables present in the server's environment; two routed servers of one plugin both appear
- [ ] 7.0d Lab, per harness: started outside UZE the server is refused and the harness shows why; with no sign-in `sign_in_needed` is offered, and whether `list_changed` replaces it in an open session; the limit the harness puts on a call that waits. Record what differs as a declared limitation
- [ ] 7.0e A journey: sign in once with through UZE marked, two agents on two harnesses call a read, a write asks and is allowed once then refused, the record is read from the journal, sign-out ends both
- [ ] 7.1 Sign in to GitLab's server with OAuth and with a fine-grained token, and call one tool, on Linux, WSL2, macOS and Windows
- [ ] 7.2 Sign in to Atlassian's server with OAuth and call one tool
- [ ] 7.4 Read the annotations GitLab's and Atlassian's tools carry, and write down what D33's default allows on each
- [ ] 7.3 Measure the loopback redirect from a Windows browser into WSL2, and write down what the operator does when it fails

## 8. Checks

- [ ] 8.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check`
- [ ] 8.2 `openspec validate --all --strict` and `uze agent rules check`
