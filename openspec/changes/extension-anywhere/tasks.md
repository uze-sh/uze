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

- [x] 3.1 Add the `Answer` variant and give it for a program without a checkout and for a script failing on the reach's refusal, matched by type
- [x] 3.2 Draw nothing for it in a bar item, a band, a status row, a drawer and a view, and leave it out of the bar's warning count (`src/ui/orchestrator/declared/`)
- [x] 3.3 List it in the Extensions screen under its extension as "needs a checkout" and in `uze status` / `uze inspect`
- [x] 3.4 Orchestrator test: one extension with a fetched bar item and a file-fed one, an agent outside a checkout, the first drawn and no warning

## 4. Context, MCP and wording

- [x] 4.1 Add `context.directory`; `context.checkout` is `""` without a checkout; engine tests for both scenarios of the spec
- [x] 4.2 Start an MCP server in the agent's directory (`mcp::Call`); test a call from a directory with no repository
- [x] 4.3 Replace "every project" with "everywhere" in the offer, the grants dialog, the Extensions screen and the reports; drop "Needs a project" where an agent is in front
- [x] 4.4 Test that an extension wanting `agent:*` enabled everywhere from a plain directory is enabled in that directory alone

## 5. Documents

- [x] 5.1 Update `docs/extensions/reference.md` (generated) and the author Skill's reference: `context.directory`, the empty checkout, what needs a checkout
- [x] 5.2 Amend `extension-consent` in `extension-manifest-and-scripts` to match this change's delta, and note D6 of `extension-platform` as kept
- [x] 5.3 Record the decisions taken while implementing in `decisions.md`
- [x] 5.4 Add a journey: an agent launched in a folder with no repository shows the store-fed bar item of an extension enabled everywhere, and not the one read off a checkout (a fetch needs a real host, so 8.9 proves it in the runner's tests)

## 6. Checks

- [ ] 6.1 `cargo test --workspace --no-fail-fast`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
- [ ] 6.2 `openspec validate --all --strict` and `uze agent rules check`

## 7. After the design review

- [x] 7.1 Key `Asked` by the agent's canonical directory and the checkout root (D10, replaces the cache part of 1.3); test two slots of one project
- [x] 7.2 The place is the agent's directory where the enclosing repository is refused as a checkout (D11); canonicalise before any lexical key; test `~/notes` and `~/other` under a home repository
- [x] 7.3 Answer `applies-when`, `paths.changed` and `checkout.changed` only for a directory `extension_checkout` accepts (D12), before the gate is lifted; test in the home directory
- [x] 7.4 Start an MCP server in the package root without a checkout (D14, replaces 4.2)
- [x] 7.5 A typed refusal in `uze-script`, raised only uncaught; the runner maps it alone to "does not apply here", remembered per source and directory; an action fails visibly (D13)
- [x] 7.6 Residents: optional root, `context.directory`/`context.checkout`, calls judged against the place (D15)
- [x] 7.7 The old gate's consumers: `report.rs` `checkout_refused` and the offer, `Extensions::project_here`, "runs nothing here" in `src/cli/extensions.rs` and `view/extensions.rs`, `withheld_because`, the refusals in `declared/action.rs`, and "Needs a project" in the design-system skill
- [x] 7.8 Static "needs a checkout" in `uze status` / `uze inspect` and the screen, with the refusal's sentence kept (D16)

## 8. After the implementation review

- [x] 8.1 One application-level question, `ExtensionPlace`, asked by the runner, the reports, the workspace's own answers, the bands and bar and the agent bridge (D19)
- [x] 8.2 The place answered is never a root `extension_checkout` refuses unless an `agents.yaml` declares it, a marketplace anchor not counting (D11); tests for a slot of a home-directory repository and for `~/marketplace.json`
- [x] 8.3 The report judges the directory asked about as the runner does; `open-path`, `applies-when` and the change signals follow D18; a cached answer is keyed by the place too
- [x] 8.4 A management reading is shown only over the context it was read for, and the one at launch is about no agent
- [x] 8.5 A running resident is held to the project owning its checkout, and only its start may be "does not apply" (D13, D18)
- [x] 8.6 Every directory in use is looked at again, an open surface's included; a repository made inside another is noticed; a look that fails is made again
- [x] 8.7 A band keeps the rows it was sized with where its source does not apply
- [x] 8.8 Toasts say the reason without the path; the Extensions drawer says it once; "this place" is gone from what is shown
- [x] 8.9 Tests: fetch and MCP through the runner outside a checkout, the guess that grants nothing, the CLI's words, the answer kept to a project, the `where` field, both widths, and nothing drawn in a band, a status row, a drawer and its door
- [x] 8.10 `docs/architecture/invariants.md` amended, each new property tied to its test
- [x] 8.11 A remembered repository is held to the `.git` that gave it, by what it leads to, and an answer about the one around it is not kept; a repository inside another project's directory is its own place unless an `agents.yaml` declares it
- [x] 8.12 A nested project is the same place in the primary checkout and in every slot
- [x] 8.13 A directory that is gone is no place, for the runner and for what is drawn
- [x] 8.14 Standings are kept only with the place they were read for, and nothing is switched while they are unread
- [x] 8.15 A band is judged by its source's `applies-when` as by its own, before the pane is sized
