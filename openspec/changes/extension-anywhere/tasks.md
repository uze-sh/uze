## 1. The place and the optional checkout

- [x] 1.1 Carry the agent's directory in `Question` and resolve the place in `ExtensionRunner::answer_unnoted` before the checkout; judge consent and enabling against the place
- [x] 1.2 Make the checkout optional through `answer_over` and `rehearse_over`, keeping the refusal's sentence when there is none
- [x] 1.3 Key `Asked`, the per-project store and residents by the place; test that two folders that are no project keep separate answers and stores
- [x] 1.4 Runner tests over `World`: a fetch-only extension answers in a directory with no repository; one enabled by name elsewhere is withheld as "needs enabling here"

## 2. The reach refuses

- [x] 2.1 Build `CheckoutReach` with an optional root; `read_checkout` and `list_checkout` fail with the refusal's sentence when there is none
- [x] 2.2 Test the three refusals a script can meet: no repository, the home directory, UZE's own directory
- [x] 2.3 Refuse a program without a checkout in `program.rs` and `programs_for`, with a test that nothing is started

## 3. Does not apply here

- [ ] 3.1 Add the `Answer` variant and give it for a program without a checkout and for a script failing on the reach's refusal, matched by type
- [ ] 3.2 Draw nothing for it in a bar item, a band, a status row, a drawer and a view, and leave it out of the bar's warning count (`src/ui/orchestrator/declared/`)
- [ ] 3.3 List it in the Extensions screen under its extension as "needs a checkout" and in `uze status` / `uze inspect`
- [ ] 3.4 Orchestrator test: one extension with a fetched bar item and a file-fed one, an agent outside a checkout, the first drawn and no warning

## 4. Context, MCP and wording

- [x] 4.1 Add `context.directory`; `context.checkout` is `""` without a checkout; engine tests for both scenarios of the spec
- [x] 4.2 Start an MCP server in the agent's directory (`mcp::Call`); test a call from a directory with no repository
- [ ] 4.3 Replace "every project" with "everywhere" in the offer, the grants dialog, the Extensions screen and the reports; drop "Needs a project" where an agent is in front
- [ ] 4.4 Test that an extension wanting `agent:*` enabled everywhere from a plain directory is enabled in that directory alone

## 5. Documents

- [ ] 5.1 Update `docs/extensions/reference.md` (generated) and the author Skill's reference: `context.directory`, the empty checkout, what needs a checkout
- [ ] 5.2 Amend `extension-consent` in `extension-manifest-and-scripts` to match this change's delta, and note D6 of `extension-platform` as kept
- [ ] 5.3 Record the decisions taken while implementing in `decisions.md`
- [ ] 5.4 Add a journey: an agent launched in a folder with no repository shows a fetch-fed bar item of an extension enabled everywhere

## 6. Checks

- [ ] 6.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
- [ ] 6.2 `openspec validate --all --strict` and `uze agent rules check`

## 7. After the design review

- [x] 7.1 Key `Asked` by the agent's canonical directory and the checkout root (D10, replaces the cache part of 1.3); test two slots of one project
- [x] 7.2 The place is the agent's directory where the enclosing repository is refused as a checkout (D11); canonicalise before any lexical key; test `~/notes` and `~/other` under a home repository
- [x] 7.3 Answer `applies-when`, `paths.changed` and `checkout.changed` only for a directory `extension_checkout` accepts (D12), before the gate is lifted; test in the home directory
- [x] 7.4 Start an MCP server in the package root without a checkout (D14, replaces 4.2)
- [ ] 7.5 A typed refusal in `uze-script`, raised only uncaught; the runner maps it alone to "does not apply here", remembered per source and directory; an action fails visibly (D13)
- [ ] 7.6 Residents: optional root, `context.directory`/`context.checkout`, calls judged against the place (D15)
- [ ] 7.7 The old gate's consumers: `report.rs` `checkout_refused` and the offer, `Extensions::project_here`, "runs nothing here" in `src/cli/extensions.rs` and `view/extensions.rs`, `withheld_because`, the refusals in `declared/action.rs`, and "Needs a project" in the design-system skill
- [ ] 7.8 Static "needs a checkout" in `uze status` / `uze inspect` and the screen, with the refusal's sentence kept (D16)

