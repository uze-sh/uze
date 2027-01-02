## 1. The transport seam

- [x] 1.1 Split `McpSession`'s JSON-RPC from its stdio wire behind a transport trait; the stdio tests pass unchanged
- [x] 1.2 Read a remote entry in `uze-integrations/src/shared/mcp.rs` (https, port 443, no user information, no `headers`, `http` or `streamable-http`), with the refusals the spec names
- [x] 1.4 Tighten the reader (D16): refuse an address in any notation, a query, a fragment, a `..` segment, non-ASCII, and an entry with both `command` and `url`; test each
- [x] 1.5 Keep the negotiated protocol version in the session and carry it through the transport seam (D20)
- [x] 1.3 Accept `http` and `streamable-http` alike in the authoring check, and test both spellings

## 2. Requests through `curl`

- [x] 2.1 Extend `program::curl` to take the call's time and read response headers from `--dump-header` in the scratch directory (D19); check every option against curl 7.81
- [x] 2.5 Validate what enters curl's config (session id, tokens) and test that a value with a line break or a quote is refused
- [x] 2.2 HTTP transport: `initialize`, the negotiated `MCP-Protocol-Version`, `MCP-Session-Id`, a JSON answer and an event-stream answer read up to its answer, the 1 MiB bound on the result, a stream that ends early as a failure
- [x] 2.3 Re-initialize once on `404`; `DELETE` on drop; a redirect fails the call
- [x] 2.4 A fake remote server in `uze-testkit` (JSON, stream, `401`, `404`, redirect, slow) and transport tests over it

## 3. Connections

- [x] 3.1 The connection record in `uze-core` (`Shaped`, D53), its paths in `UzeHome` and `owned_paths()` as records, forgotten with the plugin
- [x] 3.2 Token entries through `uze_platform::secrets`, a long value split across numbered entries (D23); test a 6000-byte token on the file store, in entries the smallest store holds
- [ ] 3.2a A 6000-byte token kept and read back in the macOS Keychain and the Windows Credential Manager, on a machine whose store a test may write
- [x] 3.3 Attach the bearer token on stdin only; scrub kept tokens from every decoded string of a result and from error text (D24); test a plain, an escaped and a split echo
- [x] 3.5 Refuse a credential whose recorded URL or client id differs from the entry about to be called (D18, D53), with a test
- [x] 3.6 A `401` in use renews once, then "needs sign-in", with no discovery (D21)
- [x] 3.4 Renewal under an exclusive lock with a second read; test two processes and a refused refresh token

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
- [ ] 5.6 Sign-in is offered only for an extension whose grants were accepted (D25), or for agents once 12.3 is in (D32)
- [ ] 5.3 "Needs sign-in" as a withheld state, counted in the bar's warning
- [ ] 5.4 Extensions screen: the two-host confirmation, `Sign in`, `Use a token`, `Sign out`, following the design-system Skill
- [ ] 5.5 `uze extension sign-in` and `sign-out`, refused without the operator's terminal

## 9. Measured before it is relied on

Milestone `agent-mcp`: groups 9 to 15, started once groups 1 to 5 are done
and closed before 6 to 8. Group 9 comes first: its answers fix the numbers
and spellings the rest use.

- [ ] 9.1 A fixture MCP server for the Lab that answers with the **names** of the variables it was given and its working directory, never a value
- [ ] 9.2 On each harness, delivered as UZE delivers a plugin: which of D50's spellings reach the fixture, what an unset variable arrives as, and whether a server the harness starts runs outside its sandbox (D39)
- [ ] 9.3 On each harness: the time a tool call is given, whether a plugin's entry can raise it (Codex `tool_timeout_sec`), whether progress extends it, and whether a cancellation is sent (D42)
- [ ] 9.4 On each harness: whether `list_changed` is acted on in an open session, how an error to `initialize` is shown, and whether two entries with the same command and different arguments are both kept
- [ ] 9.5 On each harness: whether a launch can add paths its sandbox may not read without replacing the operator's settings (D39)
- [ ] 9.6 Write the answers as each integration's declarations, each naming its Lab check; correct D42's and D50's tables where they differ
- [ ] 9.7 Extend the stand-in MCP servers of 7.0 with paged tools, tools with each annotation, a slow tool, a tool that echoes its request, and a log of every request received, so "nothing was sent" is read from the server

## 10. The route of a server

- [ ] 10.1 The route record in `uze-core` (`Shaped`), its path and lock in `UzeHome` and `owned_paths()`, forgotten with the plugin; direct when absent (D31, D34)
- [ ] 10.2 The variables' names handed by the binary to `UzeApplication` and on to the integration registry as a `uze-core` type, and turned into `McpEnvironmentReference`s in `shared/mcp.rs`; a registry with none delivers no routed server (D50)
- [ ] 10.3 The entry of a routed server in `delivered_mcp_servers` and `managed_stdio_plan`: the installed `uze`, the qualified server, `--within`, the references; the route in the build key
- [ ] 10.4 Claude Code: the generated plugin's entry, with a test over the rendered file
- [ ] 10.5 Codex: the generated plugin's entry, or the managed one where 9.2 says the plugin's cannot name variables, with a test
- [ ] 10.6 Antigravity: the generated plugin's entry, with a test
- [ ] 10.7 OpenCode: a `local` entry where a remote one is unsupported today, with a test
- [ ] 10.8 A test over every harness's rendered files: no key, no token, no URL of a routed server
- [ ] 10.9 A harness declared as unable is Unsupported and given no URL; a package's own plugin for a harness is replaced only for the same name and URL, and reported otherwise; tests for both
- [ ] 10.10 Changing the route delivers the plugin again and back: from a delivered URL, routed, and returned to byte-identical output; an update alone changes no delivered byte
- [ ] 10.11 `uze extension route <server> [uze|direct]`: grammar, `command_performance`, the confirmation, refused wherever sign-in is, with a test from an agent's pane (D49)
- [ ] 10.12 UZE's secret directories and the terminal runtime's files added to the harness's deny-read list at launch, per 9.5; tests that the operator's own entries stay and that nothing else of the sandbox changes (D39)

## 11. `uze agent mcp`

- [ ] 11.1 `tools/list` with pages and the raw result of a call in `McpSession`, `result_value` unchanged for scripts (D26)
- [ ] 11.2 The command's grammar, `command_performance`, and the resolution of `<plugin>@<marketplace>/<name>` and a bare name; an ambiguous one refused, listing them; a server delivered directly refused (D31)
- [ ] 11.3 Find a live agent by identifier and key across recorded projects, in `uze-workspace`: no directory, `ended_at_unix` absent; an empty or unresolved reference is no key (D40, D50)
- [ ] 11.4 The protocol over stdio: `initialize` with D26's versions, `ping`, unknown methods, nothing but the protocol on standard output
- [ ] 11.5 Up to four requests at once, the harness's cancellation ending its request, and the time of `--within` counted from arrival (D42)
- [ ] 11.6 Tests of the caller: no key, another agent's identifier, an agent recorded as ended, a key of an earlier launch, a restored tab, a subagent of the same launch; each refusal sends nothing
- [ ] 11.7 The list: what the policy refuses left out, bounds and names of D29, UZE's own name reserved, omissions in the journal, a change announced (D51)
- [ ] 11.8 `uze_sign_in_needed` when there is no usable sign-in, and the error and exit for a caller not admitted (D30, D51)
- [ ] 11.9 The result on its way to an agent: kept tokens scrubbed from every string of text, structured content and errors, and the 1 MiB bound; the tests of 3.3 over this path
- [ ] 11.10 The generation of a sign-in: entries under the next generation, the record last, the read checked before and after, a renewal finished before the process ends, and a `401` compared with the token sent (D44); the connection and tokens of group 3 follow it
- [ ] 11.11 The connection's record read before each request; a session of another sign-in dropped; sign-out under the renewal's lock; the screen's words for a pasted token (D45)
- [ ] 11.12 Tests across processes over the stand-in servers: eight `uze agent mcp` and one extension needing one expired token renew once; a renewal killed at each step leaves no mix; a sign-out during a renewal leaves no token; after a sign-out every process answers `uze_sign_in_needed`; a sign-in to another account reuses no session

## 12. Policy and consent for agents

- [ ] 12.1 The policy record in `uze-workspace` (`Shaped`), bound to the server's URL, with `projects` whose only value is "every", its path and lock in `UzeHome`, forgotten with the plugin, kept on sign-out; an unreadable one or an unknown value refuses (D34, D47)
- [ ] 12.2 The judgment: an explicit answer, else the server's default, else `readOnlyHint: true`; an "allowed" kept with its annotations and asking when they get worse; tests for a missing, `false` and non-boolean hint, and an unlisted tool (D33, D47)
- [ ] 12.3 The confirmation of D32 with D39's sentence, neither choice marked while a harness holds the direct entry (D49), on the Extensions screen and in `uze extension sign-in`; sign-in for a plugin with no extension
- [ ] 12.4 A moved server is held for agents, its "allowed" answers dropped and its "refused" kept; tests with D18's
- [ ] 12.5 Extensions screen: a plugin's remote servers with state, route, default, tools with their hints and answers, recording of contents, and the harnesses where asking is impractical; `uze inspect` shows the same; follow the design-system Skill

## 13. Asking the operator

- [ ] 13.1 `uze-terminal`: a client registers a question endpoint through the person's door, a pane may ask for the registered names and process ids, both dropped on detach; the wire under the crate's own version rule; ADR-056's rule and its tests amended (D41)
- [ ] 13.2 The client's endpoint under `runtime/`, a tenant with its collector; the client checks the key and takes label, project and host from its own records
- [ ] 13.3 The caller's side: the peer the kernel names is the registered process, the server asked is not confined, first answer wins, a closed connection withdraws
- [ ] 13.4 Tests of the channel: a sealed pane cannot register; a listener that is not the registered process gets no question; a key not admitted is not shown; two clients. Where there is no seal, a test of what the process table refuses, and the reference says what that is worth
- [ ] 13.5 Key, route, connection and policy checked again after a question or a lock; tests that change each one while a question waits (D46)
- [ ] 13.6 The value shown and sent: one parse, repeated keys refused, non-printing code points by category, non-ASCII marked; tests that what the stand-in server received is what was shown (D48)
- [ ] 13.7 The toast, the agent marked as waiting, and the dialog: the summary, the full text, `Allow once` after the end was reached, `Refuse` focused, `Always allow` as a second question; drawn-screen tests
- [ ] 13.8 A pass of the design-system Skill's checklist over 13.7, with a look at the real terminal
- [ ] 13.9 Refusals: no client open, the time of D42, the harness's cancellation, arguments over 64 KiB, a ninth question; each says what to do next, and a late answer sends nothing
- [ ] 13.10 Progress to a harness that asked for it while a question waits

## 14. The record of calls

- [ ] 14.1 At the HTTP transport, for agents and extensions: `sent` written and returned before the request, the call refused if it fails, and the ending with its outcome, `unknown` included; a test per outcome and for a process killed after `sent` (D43)
- [ ] 14.2 `mcp.<date>.log` as the fourth journal, one JSON object a line, appended whole by several processes, under the age and size rules, added to the journals' collector
- [ ] 14.3 Tests that `UZE_LOG` neither hides it nor puts it on standard error
- [ ] 14.4 The exported span: the fields of D43, the project's label, no path, argument or result, a child of the launch through `TRACEPARENT`
- [ ] 14.5 Recording of contents per server: cut, scrubbed, in the journal alone; tests over the journal, the export and standard error, with it on and off
- [ ] 14.6 `docs/observability.md`: the fourth journal, the two records, the outcomes, how long it is kept and what leaves the machine

## 15. Agents proven end to end

- [ ] 15.1 Lab contract, on each harness: a server routed through UZE is in the inventory, its read-only tool is called and the answer reaches the model; two routed servers of one plugin both appear; a harness started outside UZE is refused; a token's file is not readable from a sandboxed command where 9.5 says it can be denied
- [ ] 15.2 A journey: sign in once choosing through UZE, two agents on two harnesses call a read, a write asks and is allowed once then refused, the records are read from the journal, sign-out ends both

## 6. Documents and architecture

- [ ] 6.1 `docs/extensions/reference.md` and the author Skill's reference: a remote entry, signing in, where a token is kept
- [ ] 6.2 `SECURITY.md` scope: kept credentials, the sign-in, and that the operator's proxy and certificate settings apply (D22)
- [ ] 6.3 Update the Mermaid diagrams under `docs/architecture/` with UZE's relationship to a remote server and its authorization server; run `make artifacts` and `cargo test -p uze-extensions`
- [ ] 6.4 Amend `extension-mcp` (the Non-Goal and the stdio requirement), `.agents/rules/extensions.md` ("A request leaves only through `fetch`", who holds a credential) and the invariant that a request reaches only a granted host
- [ ] 6.5 Invariants: a token reaches one host and no trace, each tied to its test
- [ ] 6.7 The reference, the author Skill and `SECURITY.md`: a server through UZE, who is served, the policy, the record, the limits of D38 and D39 in the same words, and per harness what its sandbox can be told not to read
- [ ] 6.8 Invariants, each tied to its test: no delivered file holds a credential; only a launch's key is served; through `uze agent mcp`, a refused tool is not sent and an asked one only after a registered client's answer; no call is sent unrecorded; nothing reads a sign-in after its sign-out
- [ ] 6.9 `docs/architecture/`: a harness, `uze agent mcp` and the remote server; the `delivery-model` rule says why `uze` is on this path and not on a hook's
- [ ] 6.6 Record the decisions taken while implementing in `decisions.md`

## 7. Measured against the vendors

- [x] 7.0 Stand-in servers in the testkit, so every flow is proven with nobody signing in: an authorization server (metadata, registration, authorization, token with rotation, revocation) and MCP servers shaped like the market's, namely OAuth on the server's own host with registration (GitLab), OAuth on another host (Atlassian), a pasted bearer token, a declared client id, a JSON answer and an event-stream answer, a forgotten session, and the refusals (metadata naming another resource, a `401` in use, a refused refresh)
- [ ] 7.0a A journey that drives the whole sign-in against the stand-ins: the confirmation, the browser's part played by the test, the redirect, a tool called, a renewal, sign-out

- [ ] 7.1 Sign in to GitLab's server with OAuth and with a fine-grained token, and call one tool, on Linux, WSL2, macOS and Windows
- [ ] 7.2 Sign in to Atlassian's server with OAuth and call one tool
- [ ] 7.4 Read the annotations GitLab's and Atlassian's tools carry, and write down what D33's default allows on each
- [ ] 7.3 Measure the loopback redirect from a Windows browser into WSL2, and write down what the operator does when it fails

## 8. Checks

- [ ] 8.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check`
- [ ] 8.2 `openspec validate --all --strict` and `uze agent rules check`
- [ ] 8.3 Archive `extension-mcp` before this change: `extension-mcp` is a delta over a specification that does not exist until then
