<!-- One pull request, after `extension-view-keyboard` lands. Commits split by
group. A task marked RED starts from the failing test it names. One marked
GUARD names a test that passes at once: the mutation beside it must turn it
red. MEASURE, FIXTURE, DOCS and LOOK are neither. -->

## 1. Measure the opener

- [ ] 1.1 MEASURE Windows, in `make playground-windows`: `ShellExecuteExW` from the client and `explorer.exe`, by D8's method (twenty presses each with the browser closed, behind and minimised; the process owning the foreground window two seconds later). With Edge, Chrome and Firefox each the default in turn
- [ ] 1.2 MEASURE WSL, in `make playground-linux` on a Windows desktop, needing a person at it: `explorer.exe`, `rundll32.exe url.dll,FileProtocolHandler` and `powershell.exe` reading the address from standard input, by the same method, in Windows Terminal
- [ ] 1.3 MEASURE each way of 1.1 and 1.2 with an address holding `&`, `=`, `,`, `%`, `'`, `(` and `#`: the one a local page received against the one sent
- [ ] 1.4 DOCS write the numbers and the ways chosen into D8 and D7's table. If none passes on WSL, stop and take it to the owner before group 5

## 2. The contract

- [ ] 2.1 RED `crates/uze-contract/src/web.rs::tests::each_rule_refuses_an_address_by_its_own_name`: a table with at least two rows for each rule of D3, among them every form D3 says the parser repairs, a host in another script granted by its ASCII form, a trailing dot, an address literal, a written `:443` accepted, and 2,048 and 2,049 bytes before and after encoding. Add `WebAddress`, `AddressRefused` with a sentence each, and `url` to `Cargo.toml` with its provenance
- [ ] 2.2 RED `web.rs::tests::an_address_is_printable_ascii_of_a_granted_host`, a property test over generated text and fields with a fixed seed: whatever is accepted parses back to itself, names a granted host, and holds no byte outside `0x21..=0x7e`
- [ ] 2.3 RED `crates/uze-contract/src/manifest.rs::tests::a_site_to_open_is_granted_as_a_host_to_request_is`: `open-url:` accepts and refuses what `net:` does, and neither covers the other. Add `Grant::OpenUrl`, `Does::OpenUrl` and its place in `Does::NAMES`; `ActionDecl::needs` reads the literal host
- [ ] 2.4 RED `crates/uze-contract/src/catalog.rs::tests::text_alone_takes_an_address`. Add `PropKind::Address` and `href` on `Text`
- [ ] 2.5 GUARD `tests/architecture/layering.rs`: the contract still does no I/O and names no UZE crate; by naming one

## 3. The check and the editor

- [ ] 3.1 RED `crates/uze-core/src/capability/extension/manifest/tests.rs::an_open_url_names_a_granted_host`, each with line, column and what to write: no grant at all, a literal host not granted, a `net:` grant alone, `http://`, `{url}`, a port, credentials, and a host from data with one grant accepted
- [ ] 3.2 RED `crates/uze-core/src/capability/extension/tests.rs::an_href_names_a_granted_host`, with the same rows, inside a `template` used twice and inside an `each`
- [ ] 3.3 RED `tests.rs::an_href_stands_where_a_key_reaches_it`: refused on `Badge`, `Button`, `List`, `Row` and `Icon`, in a header, and in a view drawn by a section, a status row, a band or a bar item, naming what to write; accepted in a view, a drawer and an overlay
- [ ] 3.4 RED `manifest/tests.rs::open_url_as_a_second_step_is_refused`, and the wrong spellings of the grant (`open-url`, `open-url:https://…`, `open-url:*.x.io`) each told apart
- [ ] 3.5 RED `tests/packages/authoring.rs::a_site_wanted_and_never_opened_is_warned_about`, silent when a source composes its view
- [ ] 3.6 RED `src/cli/lsp/tests.rs::an_address_is_completed_from_the_hosts_wanted`: after `https://` in `open-url` and in `href`; `href` offered on `Text` alone; the diagnostics of 3.1 and 3.2

## 4. The engine

- [ ] 4.1 `Gesture` by value in `Extension::hit`, `Extension::command` and `press`, made where the client reads its input; a commit with no behaviour in it
- [ ] 4.2 RED `tests/architecture/layering.rs::a_gesture_is_made_where_input_is_read`: one file of `src/` makes one, and `extension_test.rs` as the harness's hand. In the same file, `hyperlink.rs` alone writes `]8;`
- [ ] 4.3 RED a compile-fail doctest on `contract::Opening`: none is made without a gesture, nor two from one
- [ ] 4.4 RED `crates/uze-extensions/src/declared/action_tests.rs::an_open_url_opens_the_address_it_resolved`, by a button, a row, a key and the index; `confirm` shows the whole address and the accepting gesture opens it
- [ ] 4.5 RED `action_tests.rs::an_address_that_is_refused_opens_nothing_and_says_why`, one row for each `AddressRefused`; and a field of 5,000 characters, never cut into an address that opens
- [ ] 4.6 RED `action_tests.rs::no_answer_opens_an_address`: a source, an action's script, a program, an MCP answer, an agent event, a tick and a resident's render, each holding a granted address under every likely name. GUARD by adding a member to `Envelope`
- [ ] 4.7 RED `declared/tests.rs::a_text_with_an_address_is_a_link_and_a_refused_one_is_text`, in a list with one bad row, a composed tree, and a resident's (always text)
- [ ] 4.8 RED `declared/tests.rs::no_link_is_bound_before_its_hosts_are_handed_over`, with a fixture source; and links gone once the set is emptied
- [ ] 4.9 RED `declared/input_tests.rs::a_link_is_a_stop_of_the_ring_and_enter_presses_it`, with two links in a row and a link beside a button
- [ ] 4.10 GUARD `crates/uze-extensions/tests/budget.rs`: 500 links bind within the budget; by judging each twice

## 5. The platform and the application

- [ ] 5.1 RED `crates/uze-platform/src/desktop.rs::tests::an_opener_is_given_the_address_as_one_argument`, with a recording program named by `BROWSER`, alone and with `%s`, and an address holding `& ' $ , ;` and `%`. Move `open_in_browser`, its wait and its guard from `src/ui/worker.rs`; `only_a_web_address_is_handed_to_an_opener` moves with them
- [ ] 5.2 RED `desktop.rs::tests::wsl_asks_the_windows_side_first`, over the order alone; `BROWSER` ahead of it on every platform, split by the platform's separator
- [ ] 5.3 Windows and WSL as chosen in 1.4
- [ ] 5.4 RED `tests/lifecycle/extension_consent.rs::a_site_opens_only_while_it_stands_accepted`: not allowed, allowed, held by an update with a new host, not enabled here, withdrawn. Add `Extensions::may_open` and the accepted hosts to what the workspace reads of an extension
- [ ] 5.5 RED `crates/uze-application/src/application/extensions/report.rs`: the grant's words on the consent screen and in `uze inspect`; `open-url:` is no reason to need a checkout

## 6. The workspace

- [ ] 6.1 RED `src/ui/orchestrator/tests/declared_gestures.rs::a_link_opens_by_click_and_by_key_alike`, in a view, a drawer and an overlay, docked and floating, with an opener recorded: the same address, once; a click on it leaves the row's action unrun
- [ ] 6.2 RED `declared_gestures.rs::a_held_key_opens_one_page`, and another address pressed at once opens
- [ ] 6.3 RED `declared_gestures.rs::what_is_pressed_is_what_was_named`: an answer changing the address between the frame and the press
- [ ] 6.4 RED `declared_gestures.rs::the_site_is_named_while_a_link_is_pointed_at_or_focused`, in each surface, for a link, a button and a row; `xn--…` for a name in another script; gone when the pointer leaves; a standing notice kept
- [ ] 6.5 RED `declared_gestures.rs::an_opening_says_the_address_and_a_failure_says_why`: the toast of each, attributed; the record asked off the drawing thread
- [ ] 6.6 RED `src/ui/extension_view/tree/tests.rs::a_link_is_drawn_as_the_design_system_says`, a drawn-screen test in both themes: at rest, with a `role`, pointed at and focused; wrapped over three rows with a target on each; cut with `truncate`; in a table's cell; wide and combining graphemes; the same widths as the text without `href`

## 7. The terminal's own link

- [ ] 7.1 RED `src/ui/hyperlink.rs::tests::a_sequence_holds_the_address_and_nothing_else`, a property test over generated texts, fields and addresses with a fixed seed: every byte a frame writes inside an OSC 8 is a constant, a digit of the number or a byte of the judged address, and no `;`, ESC, BEL or C1 byte is among the address's. Add `LinkAddress` and the last pass in `TerminalSession::draw`
- [ ] 7.2 RED `hyperlink.rs::tests::a_partial_update_leaves_no_link_open`: two frames that differ by one cell, by the address alone, by the link going, and by a wide glyph becoming a narrow one, read back through `alacritty_terminal` (a dev-dependency of the root crate, already in the lock through `uze-terminal`): every cell's glyph and link as meant
- [ ] 7.3 RED `hyperlink.rs::tests::what_covers_a_link_takes_it_away`: a menu, a toast, a scrim, a drawer, and a card with blank cells over blanks of the link
- [ ] 7.4 GUARD `hyperlink.rs::tests::an_address_with_a_semicolon_is_a_link_without_the_sequence`, by dropping the check in `LinkAddress`
- [ ] 7.5 GUARD `hyperlink.rs::tests::sixty_links_are_written_once`: the bytes of a first frame of sixty links bounded, and a second identical frame writes none; by drawing with `AlwaysUpdate`
- [ ] 7.6 GUARD the controls of data still leave every cell: an OSC 8 in a fixture's text gives no hyperlink in 7.2's reading; by calling the pass before `settle_controls`

## 8. What an author has

- [ ] 8.1 RED `tests/packages/authoring.rs::a_link_pressed_in_a_test_is_recorded_and_opens_nothing`, with `BROWSER` naming a recorder that stays empty; the address in the recorded gesture and in the inspector, and the reason where it is text
- [ ] 8.2 RED `tests/architecture/component_catalog.rs::the_showcase_shows_every_address_and_the_action_that_opens_one` (D16)
- [ ] 8.3 FIXTURE `plugins/showcase/extensions/links`: a drawer with `href` in a list and a button on an `open-url` action, wanting `open-url:uze.sh`; its tests and snapshots at 46x30 and 46x8. `showcase` and `surfaces` still ask for nothing
- [ ] 8.4 DOCS `docs/extensions/components/README.md`: a **Links** section, its snippets copied from 8.3, with `media/link.gif` and `media/open-url.gif` recorded by `.demo/components/record.py` with a recording browser; and the line that says nothing in the plugin asks to be allowed, corrected
- [ ] 8.5 DOCS `make extension-docs` for the reference and the schemas; `plugins/uze/skills/author/references/extension.md` and `web/content/docs/workspace/extensions.mdx`: when to use `href` and when `open-url`, that a value is filled as it is, and what the person is shown. Then `make web-check`
- [ ] 8.6 DOCS the design-system skill: a link of a plugin's, at rest and pointed at, and where the site is named
- [ ] 8.7 DOCS `.agents/rules/extensions.md` and `docs/architecture/invariants.md`: an address leaves only on a gesture, by the one validator, for an accepted host; the sequence is the host's; each tied to its test
- [ ] 8.8 DOCS `docs/architecture/system-context.mmd`: the person's browser and the relation to it. `make artifacts` and `cargo test -p uze-extensions`

## 9. In the real terminal

- [ ] 9.1 The world's `browser: recorded` in `journeys/journey.py`, and `journey-browser` among the stand-ins on Unix and Windows, appending its arguments to `{world}/opened.jsonl`; the vocabulary in `journeys/README.md`
- [ ] 9.2 A journey, `journeys/suites/04-workspace/38-a-link-opens-the-page-it-names.yml` (renumber if taken), tagged `gate`: allow an extension naming its host, open its drawer, press a link by click, the same by key, then its button. It checks `opened.jsonl`: three starts, each with exactly one argument, the address byte for byte. A row whose address is refused adds none. Three runs in the `uze-journeys` container. It must fail with the link's target not registered
- [ ] 9.3 LOOK in a real terminal, both themes, at 80 and 200 columns: Windows Terminal, and one of kitty, WezTerm or GNOME Terminal for the preview and the terminal's own gesture; one without OSC 8; and inside tmux. Say which gesture each one follows a link with while the mouse is captured
- [ ] 9.4 LOOK 1.1's and 1.2's twenty presses once more, with the built client
- [ ] 9.5 GUARD `every_plugin_of_the_repositorys_marketplace_checks_clean`; `git diff --stat -- '*.snap'` lists new files only
- [ ] 9.6 `make check` and `openspec validate --all --strict`
