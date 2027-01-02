<!-- Two pull requests. Groups 1 to 9 are one: the action, `href`, and the
opener in `uze-platform` with the Windows side first under WSL. Group 10 needs a
real Windows desktop and may land later; nothing in 1 to 9 waits for it.
Commits split by group. A task marked RED starts from the failing test it
names. One marked GUARD names a test that passes at once: the mutation beside it
must turn it red. MEASURE, FIXTURE, DOCS and LOOK are neither.

No dependency is added, dev-dependencies included. A property test draws its
cases from a small seeded generator written beside it, and prints the seed of
the case that failed. -->

## 1. The ground

- [x] 1.1 Groups 2, 3, 5 and 7 may start before `extension-view-keyboard` is on main (7 over cells stamped by its tests; 3.3 names the places the ring is in). Groups 4, 6, 8 and 9 start after
- [x] 1.2 Rebase on main containing `extension-view-keyboard` and confirm what the plan takes from it: how a node becomes a stop of the ring (`Control`, `focus_on`), that a stop is known by its item, that the Enter after a stop went does nothing, and that the footer names a focused control by `Action::Activate` and "press". Where one differs, amend the design before group 4

## 2. The contract

- [x] 2.1 RED `crates/uze-contract/src/web.rs::tests::each_rule_refuses_an_address_by_its_own_name`: a table with at least two rows for each rule of D3, among them every form D3 says the parser repairs, each refused; a host in another script refused as written and accepted as `xn--…`; a host in capitals accepted; a trailing dot, an escape in the host, an empty user and an empty port; a single label, `localhost` and a name under it, IPv4 in each spelling, IPv6, and a last label of digits or `0x…`; a written `:443` accepted and any other port not; 2,048 and 2,049 bytes before and after encoding. Add `WebAddress`, `AddressRefused` with a sentence each, `is_site_name`, and `url` to `Cargo.toml` with its provenance
- [x] 2.2 RED `web.rs::tests::an_address_is_printable_ascii_of_an_allowed_host`, a property test over generated text and fields, seeded by hand: whatever is accepted parses back to itself, names a granted host spelled as the text spelled it, and holds no byte outside `0x21..=0x7e`
- [x] 2.3 RED `crates/uze-contract/src/manifest.rs::tests::a_site_to_open_is_granted_by_its_full_name`: `open-url:` refuses a single label, `localhost`, and a last label of digits or `0x…`. RED `a_host_to_request_is_written_as_the_host_reached`: `net:` takes the first two and an IPv4 address in four decimal parts, and refuses any other spelling of a number; neither covers the other. Add `Grant::OpenUrl`, `Does::OpenUrl` and its place in `Does::NAMES`; `ActionDecl::needs` reads the literal host
- [x] 2.4 RED `crates/uze-contract/src/catalog.rs::tests::text_alone_takes_an_address`. Add `PropKind::Address` and `href` on `Text`
- [x] 2.5 GUARD `tests/architecture/layering.rs`: the contract still does no I/O and names no UZE crate; by naming one

## 3. The check and the editor

- [x] 3.1 RED `crates/uze-core/src/capability/extension/manifest/tests.rs::an_open_url_names_a_granted_host`, each with line, column and what to write: no grant at all, a literal host not granted, a `net:` grant alone, `http://`, `{scheme}://…`, `{base}/x`, a reference with a space beside it, a port, credentials; `{url}` with no grant refused, and with one accepted; a host from data with one grant accepted
- [x] 3.2 RED `crates/uze-core/src/capability/extension/tests.rs::an_href_names_a_granted_host`, with the same rows, inside a `template` used twice and inside an `each`
- [x] 3.3 RED `tests.rs::an_href_stands_where_a_key_reaches_it`: refused on `Badge`, `Button`, `List`, `Row` and `Icon`, in a header, and in a view drawn by a section, a status row, a band or a bar item, naming what to write; accepted in a view, a drawer and an overlay
- [x] 3.4 RED `manifest/tests.rs::open_url_as_a_second_step_is_refused`, and the wrong spellings of the grant (`open-url`, `open-url:https://…`, `open-url:*.x.io`, `open-url:intranet`, `open-url:127.0.0.1`) each told apart
- [x] 3.5 RED `tests/packages/authoring.rs::a_site_wanted_and_never_opened_is_warned_about`, silent when a source composes its view and when any template is a lone reference
- [x] 3.6 RED `authoring.rs::an_address_handed_over_whole_is_noted_and_fails_nothing`: a note with its line, and the package clean. RED `crates/uze-extensions/src/declared/tests.rs::a_fixtures_addresses_are_judged`: a lone reference filled by a fixture with a refused address is reported with its rule, and by the same validator
- [x] 3.7 RED `src/cli/lsp/tests.rs::an_address_is_completed_from_the_hosts_wanted`: after `https://` in `open-url` and in `href`; `href` offered on `Text` alone; the diagnostics and the note of 3.1, 3.2 and 3.6

## 4. The engine

- [x] 4.1 RED `src/ui/gesture.rs::tests::only_a_press_makes_a_gesture`: a table of every kind of terminal event; the left button and a key going down alone answer one. Then the gesture kept on the model while its event is routed and taken by the first call that reaches an engine, `Option<Gesture>` in `Extension::hit`, `command` and `press` (D5). `Outcome` loses `Clone` and `Eq`
- [x] 4.2 RED `tests/architecture/layering.rs::a_gesture_is_made_where_input_is_read`: over the non-test code of `src/` and of the crates, `gesture.rs` alone makes one, and `extension_test.rs` goes through it. In the same file (`one_module_writes_the_terminals_link` is already there for the sequence): `open_web_page` is named in `src/` by the worker alone, and its function for an extension's page takes an `Opening`
- [x] 4.3 RED compile-fail doctests on `contract::Opening`: none is made without a gesture, nor two from one, and neither it nor an `Outcome` is cloned
- [x] 4.4 RED `crates/uze-extensions/src/declared/link_tests.rs::an_open_url_opens_the_address_it_resolved`, by a button, a row, a key and the index, from both shapes of template; `confirm` gives the whole address, what waits is a `WebAddress`, and the accepting gesture opens it. The same target hit with no gesture opens nothing
- [x] 4.5 RED `link_tests.rs::an_address_that_is_refused_opens_nothing_and_says_why`, one row for each `AddressRefused`; and a field of 5,000 characters, never cut into an address that opens
- [x] 4.6 RED `link_tests.rs::no_answer_opens_an_address`: a source, an action's script, a program, an MCP answer, an agent event, a tick and a resident's render, each holding a granted address under every likely name. GUARD by adding a member to `Envelope`
- [x] 4.7 RED `declared/link_tests.rs::a_text_with_an_address_is_a_link_and_a_refused_one_is_text`, in a list with one bad row, a composed tree, and a resident's (always text)
- [x] 4.8 RED `declared/link_tests.rs::no_link_is_bound_before_its_hosts_are_handed_over`, with a fixture source; and links gone once the set is emptied
- [x] 4.9 RED `declared/link_tests.rs::a_link_is_a_stop_of_the_ring_and_enter_presses_it`, with two links in a row and a link beside a button; and `a_link_whose_address_changed_is_another_link`: focus ends, and the Enter that follows opens nothing
- [x] 4.10 GUARD `crates/uze-extensions/tests/budget.rs`: 500 links bind within the budget; by judging each twice

## 5. The platform and the application

- [x] 5.1 RED `crates/uze-platform/src/desktop.rs::tests::an_opener_is_given_the_address_as_one_argument`, with a recording program named by `BROWSER`: alone, with `%s`, with an argument, and at a path that holds spaces; and an address holding `& ' $ , ;` and `%`. Move `open_in_browser`, its wait and its guard (`http` or `https`, as today) from `src/ui/worker.rs`; `only_a_web_address_is_handed_to_an_opener` moves with them
- [x] 5.2 RED `desktop.rs::tests::wsl_asks_the_windows_side_first`, over the list alone; `BROWSER` ahead of it on every platform, split by the platform's separator. RED `each_opener_declines_by_its_own_rule`: one that exits 1 is passed over for a launcher and taken at its word for a Windows-side program, which only a failure to start passes over
- [x] 5.3 RED `desktop.rs::tests::the_systems_opener_is_never_found_by_path`: each of the system's own is a whole path in a directory of the system's. `tools` says where `System32` is, on Windows and under WSL
- [x] 5.4 RED `tests/lifecycle/extension_consent.rs::a_site_opens_only_while_it_stands_accepted`: allowed; and, each opening nothing with its own answer, not allowed, undecided, held by an update with a new host, not enabled here, withdrawn, withdrawn while a `confirm` stands, a record that cannot be read, and one held by another process past the wait. Add `Extensions::may_open` and the accepted hosts to what the workspace reads of an extension
- [x] 5.5 RED `crates/uze-application/src/application/extensions/report.rs`: the grant's words on the consent screen and in `uze inspect`, that the address may carry what the extension reads, and the mark on an `xn--` name; `open-url:` is no reason to need a checkout
- [x] 5.6 RED `crates/uze-platform/src/desktop.rs::tests::a_remote_session_starts_no_opener`, with either variable set and a recorder named by `BROWSER` that stays empty

## 6. The workspace

- [x] 6.1 RED `src/ui/orchestrator/tests/declared_links.rs::a_link_opens_by_click_and_by_key_alike`, in a view, a drawer and an overlay, docked and floating, with an opener recorded: the same address, once; a click on it leaves the row's action unrun
- [x] 6.2 RED `declared_links.rs::a_held_key_opens_one_page`: with repeats reported, and with a run of presses over three seconds of a clock the test holds; the same press a second after the last opens again, and another address pressed at once opens
- [x] 6.3 RED `declared_links.rs::what_is_pressed_is_what_was_named`: an answer changing the address between the frame and the press; a link that appeared, and one whose address changed, pressed at 299 ms and at 301. RED `a_pointer_that_passes_opens_nothing`: a movement, a wheel, a drag begun on a link, a right button and a release on one
- [x] 6.4 RED `declared_links.rs::the_site_is_named_while_a_link_is_pointed_at_or_focused`, in each surface, for a link, a button and a row: the host whole at every width it fits, the end of it kept at one it does not, the path elided in the middle and marked; `xn--…` for a name in another script; gone when the pointer leaves; a standing notice kept
- [x] 6.5 RED `declared_links.rs::an_opening_says_the_address_and_a_failure_says_why`: the toast of each, a remote session's among them, attributed, with `copy` giving the whole address; the record asked off the drawing thread
- [x] 6.6 RED `src/ui/extension_view/tree/tests.rs::a_link_is_drawn_as_the_design_system_says`, a drawn-screen test in both themes: at rest, with a `role`, pointed at and focused; wrapped over three rows with a target on each; cut with `truncate`; in a table's cell; wide and combining graphemes; the same widths as the text without `href`
- [x] 6.7 RED `declared_links.rs::each_hint_of_a_link_does_what_its_key_does`: the footer's `press` in a view and an overlay and the notice's `copy` in all three surfaces, each by its key and by a click, with a 2,000-byte address copied whole and nothing opened by `copy`. Add `Action::CopyAddress` and its chord, live in a drawer as D11 says

- [x] 6.8 RED `declared_links.rs::a_key_is_the_links_only_while_its_site_is_named`: an extension that suggests the chord of `copy` keeps it while no page is named
- [x] 6.9 GUARD `declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`, with links in what it walks over: a page is asked for by a press on a drawn link or Enter on the one drawn with the keys, by exactly the address drawn, and by no other step

## 7. The terminal's own link

- [x] 7.1 RED `src/ui/hyperlink.rs::tests::a_sequence_holds_the_address_and_nothing_else`, a property test over generated texts, fields and addresses, seeded by hand: every byte a frame writes inside an OSC 8 is a constant, a hexadecimal digit of the identifier or a byte of the judged address, and no `;`, ESC, BEL or C1 byte is among the address's. Add `LinkAddress` and the last pass, called wherever `settle_controls` is
- [x] 7.2 RED `hyperlink.rs::tests::a_partial_update_leaves_no_link_open`: two frames that differ by one cell, by the address alone, by the link going, and by a wide glyph becoming a narrow one, written by the real backend into bytes and read back by a small reader in the test (cursor moves, text and OSC 8, and it fails on anything else): every cell's glyph and link as meant, and the identifier the same in both frames
- [x] 7.3 RED `hyperlink.rs::tests::what_covers_a_link_takes_it_away`: a floating surface, as menus, toasts and drawers are drawn on, a scrim, a line of text, a card with blank cells over blanks of the link, and the same glyph in the same style written again: **each** leaves its cells without a link, and the cells not covered keep theirs. No stamp is left in a frame
- [x] 7.4 GUARD `hyperlink.rs::tests::an_address_the_sequence_cannot_carry_is_a_link_without_it`: one with `;`, and 512 and 513 bytes; by dropping each check in `LinkAddress`
- [x] 7.5 GUARD `hyperlink.rs::tests::a_frame_spends_no_more_than_its_budget_on_links`: sixty ordinary links all have the sequence; a screen of 500-byte ones stays under 128 KiB, the same links with it in each of two frames; a second identical frame writes none; and the pass over a full screen of links stays within a small part of a frame. By counting only what changed, and by drawing with `AlwaysUpdate`
- [x] 7.6 GUARD the controls of data still leave every cell: an OSC 8 in a fixture's text gives no hyperlink in 7.2's reading; by calling the pass before `settle_controls`

## 8. What an author has

- [x] 8.1 RED `tests/packages/authoring.rs::a_link_pressed_in_a_test_is_recorded_and_opens_nothing`, with `BROWSER` naming a recorder that stays empty; the address in the recorded gesture and in the inspector, and the reason where it is text
- [x] 8.2 RED `tests/architecture/component_catalog.rs::the_showcase_shows_every_address_and_the_action_that_opens_one` (D16)
- [x] 8.3 FIXTURE `plugins/showcase/extensions/links`: a drawer with `href` in a list and a button on an `open-url` action, wanting `open-url:uze.sh`; its tests and snapshots at 46x30 and 46x8. `showcase` and `surfaces` still ask for nothing
- [x] 8.4 DOCS `docs/extensions/components/README.md`: a **Links** section, its snippets copied from 8.3, its two scenes in `.demo/components/record.py` with a browser that opens nothing; and the line that says nothing in the plugin asks to be allowed, corrected
- [ ] 8.9 DOCS `media/link.gif` and `media/open-url.gif`, recorded from a person's terminal with `python3 .demo/components/record.py link open-url` (D16), looked at, shown in the **Links** section, and asked for by 8.2's test
- [x] 8.5 DOCS `make extension-docs` for the reference and the schemas; `plugins/uze/skills/author/references/extension.md` and `web/content/docs/workspace/extensions.mdx`: when to use `href` and when `open-url`, the two shapes of template and when to take each, what the note on a lone reference says, that a value is filled as it is, which hosts can be granted, and what the person is shown. Then `make web-check`
- [x] 8.6 DOCS the design-system skill: a link of a plugin's, at rest and pointed at, where the site is named, how an address is shortened, and its `copy`
- [x] 8.7 DOCS `.agents/rules/extensions.md` and `docs/architecture/invariants.md`: an address leaves only on a press, by the one validator, for an accepted host, and may carry what the extension reads; the record is asked at each opening and fails closed; the sequence is the host's; each tied to its test
- [x] 8.8 DOCS `docs/architecture/system-context.mmd`: the person's browser and the relation to it. `make artifacts` and `cargo test -p uze-extensions`

## 9. In the real terminal

- [x] 9.1 A browser in every world of `journeys/journey.py`: `journey-browser`, among the stand-ins `uze-fake-harness` writes (`crates/uze-testkit`), an executable on Unix and on Windows, appending its arguments to `{world}/opened.jsonl`; said in `journeys/README.md`
- [x] 9.2 A journey, `journeys/suites/04-workspace/38-a-link-opens-the-page-it-names.yml` (renumber if taken), tagged `gate`: allow an extension naming its host, open its drawer, press a link by click, the same by key, then its button. It checks `opened.jsonl`: three starts, each with exactly one argument, the address byte for byte. A row whose address is refused adds none. Three runs in the `uze-journeys` container. It must fail with the link's target not registered
- [ ] 9.3 LOOK in a real terminal, both themes, at 80 and 200 columns: Windows Terminal, and one of kitty, WezTerm or GNOME Terminal for the preview and the terminal's own gesture; one without OSC 8; and inside tmux. Say which gesture each one follows a link with while the mouse is captured
- [ ] 9.4 One journey already tagged `gate` that runs in the Windows world is run with links on its screen (9.2's extension added to its world): it passes unchanged, so the sequences disturb nothing a ConPTY reads back
- [x] 9.5 GUARD `every_plugin_of_the_repositorys_marketplace_checks_clean`; `git diff --stat -- '*.snap'` lists new files only
- [ ] 9.6 `make check` and `openspec validate --all --strict`

### What two reviews settled

- [x] 9.7 `declared_links.rs`: `nothing_an_extension_says_stands_where_a_site_is_named`, `what_a_forms_page_has_from_the_data_is_looked_at_first`, `an_actions_key_opens_what_it_would_have_for_long_enough`, `a_held_key_opens_no_other_page`, `a_page_just_opened_stays_opened_when_another_is`, `a_key_is_not_the_links_where_no_site_is_named`, `a_question_that_cannot_show_the_address_offers_only_a_copy`, `a_question_answered_after_consent_went_opens_nothing`, `no_page_is_opened_from_a_place_not_found`, `a_standing_toast_copies_its_address_whatever_was_opened_since`, `a_repeat_and_a_release_leave_no_gesture`, `the_terminal_is_told_of_the_links_in_sight`
- [x] 9.8 `hyperlink.rs::tests::a_link_drawn_over_another_has_its_cells_to_itself`; `desktop.rs`: `rundll32.exe` by its full path; the architecture suite names who reads a gesture from an event
- [x] 9.9 `Extensions::sites_accepted` is the one judge of which sites stand accepted, and a refused page has a type that cannot allow one
- [x] 9.10 The consent speaks of a script only where one runs, and the `net:` rule is stated in the proposal and in `extension-scripts`
- [x] 9.11 An action's key opens at once on a row the person moved to, its wait counted from when the data was last drawn: `a_row_the_person_moves_to_opens_at_once`, `a_row_the_data_moves_to_waits_to_be_read`, `a_row_the_person_moves_to_out_of_sight_waits`
- [x] 9.12 On a row, both keys wait from when the keys came there: `a_row_that_opens_waits_from_when_the_data_chose_it`, `enter_opens_at_once_the_row_the_person_moved_to`, `the_keys_an_emptied_list_gives_back_wait_on_the_other`
- [x] 9.13 Nothing covered settles: `a_covered_surface_is_not_read_meanwhile`, `the_rows_under_a_question_are_not_read_meanwhile`
- [x] 9.14 A move counts from the row that was drawn as chosen: `a_move_from_a_row_nobody_saw_chosen_waits`, `moves_that_follow_one_another_open_at_once`
- [x] 9.15 `the_sites_accepted_go_with_the_confinement`: a machine that stops confining keeps no accepted site
- [x] 9.16 A walk over lists that open pages, one and two, with answers, moves and a modal in any order: `a_key_opens_only_the_page_of_a_row_that_was_read_in_any_order`

## 10. The browser comes to the front (a pull request of its own)

Needs a real Windows desktop. No person presses anything.

- [ ] 10.1 A script under `playground/`, run by `playground/windows/up.sh` and on a Windows desktop against the WSL world: it opens the client in Windows Terminal, sends the press, and reads which process owns the foreground window until it is the browser's or ten seconds have passed; its control first (D8). It writes one line a press, with the time taken
- [ ] 10.2 MEASURE Windows, in `make playground-windows`: `ShellExecuteExW` from the client and `rundll32.exe url.dll,FileProtocolHandler`, twenty presses each with the browser closed, behind and minimised, with the default browser and one other
- [ ] 10.3 MEASURE WSL, in Windows Terminal on a Windows desktop with the distribution of `make playground-linux`: `rundll32.exe url.dll,FileProtocolHandler` and `powershell.exe` reading the address from standard input, the same way
- [ ] 10.4 MEASURE each way of 10.2 and 10.3 with an address holding `&`, `=`, `,`, `%`, `'`, `(` and `#`: the one a local page received against the one sent
- [ ] 10.5 DOCS write the numbers and the ways chosen into D8 and D7's table. If none passes, take it to the owner with the best of them
- [ ] 10.6 RED `desktop.rs::tests`, 5.2's order and rules for the ways chosen; then the ways, and 10.2 and 10.3 once more with the built client
- [ ] 10.7 `make check` and `openspec validate --all --strict`; only then is the change archived
