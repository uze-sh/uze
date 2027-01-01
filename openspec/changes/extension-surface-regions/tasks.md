<!-- One pull request, after `extension-view-layout` lands. Commits split by
group. A task marked RED starts from the failing test it names. One marked
GUARD names a test that passes at once: the mutation beside it must turn it
red. FIXTURE, DOCS and LOOK are neither. -->

## 1. The contract

- [x] 1.1 RED `crates/uze-contract/src/region.rs::tests::a_region_says_which_surfaces_have_it_and_what_it_holds`. Add `Region`, `Fill`, `RegionSpec` and `REGIONS` (D4) with a one-line doc for each region
- [x] 1.2 RED `crates/uze-contract/src/compiled.rs::tests::expansion_counts_what_the_header_holds`, templates included. Add `CompiledView.regions` and the one iterator over regions and body; move `expansion` onto it, and leave the place rule of `sticky` on the body's items, with a `Tabs` in a header over a `sticky` head that stays well placed (GUARD, by walking regions there)
- [x] 1.3 GUARD `compiled.rs::tests::a_view_compiled_without_regions_still_reads`, by removing `#[serde(default)]`

## 2. The check

- [x] 2.1 RED `crates/uze-core/src/capability/extension/tests.rs::a_header_is_read_apart_from_the_body`: the three forms of `title`, `trailing`, a header after the body, a view of a header alone ("draws nothing")
- [x] 2.2 RED `tests.rs::a_header_refuses_what_it_does_not_hold`, each with line, column and what to write: a `List`, a `Toggle`, a `Kbd`, a `Chart` behind a `use`, a `Text` in `title`, `each`/`grow`/`sticky`/`truncate`/`marquee`/`primary`, a `min-width` on `Tabs` and one over 24
- [x] 2.3 RED `tests.rs::a_header_is_written_one_way`: `title` bare, `title ""`, `title "x" { … }`, a reference in a title, a property on `header`, `title` and `trailing`, `trailing #false` and an empty one, a second `Tabs` in either place, `title` at the top level, an unknown word, `header` twice, `Header`
- [x] 2.4 RED `tests.rs::a_region_is_refused_unless_every_surface_of_the_view_has_it`: a band, a drawer with a view, a composed and a resident source. Hand `compile_view` the surfaces that name the file and the actions
- [x] 2.5 RED `tests.rs::a_headers_button_needs_an_action_with_a_key`: no `key`, a bare letter, an action on another surface, `item`
- [x] 2.6 RED `tests.rs::ids_icons_and_lookups_of_a_header_are_the_views`: a stateful node with no `id`, a duplicate `id` across header and body, an unknown icon in `trailing`, a `show` in the body on the header's tabs accepted
- [x] 2.7 RED `tests/packages/authoring.rs::a_header_row_that_may_be_empty_is_warned_about`: `title #false` over a `trailing` whose every node is conditional, and no warning once one is not

## 3. The binding

- [x] 3.1 RED `crates/uze-extensions/src/declared/tests.rs::a_header_is_bound_before_its_body_in_one_id_space`. Bind regions, carry them in `Content::Tree`, list them in the inspector
- [x] 3.2 RED `declared/tests.rs::an_idless_control_in_a_header_never_shares_state_with_the_bodys_first`, on a view compiled by hand. Prefix the cursor by region
- [x] 3.3 GUARD `declared/tests.rs::a_written_title_never_reaches_the_surfaces_name`: `SurfaceInfo.title` is the manifest's with each form of `title`, control characters and a 4,000-character one included; by answering the header's
- [x] 3.4 RED `declared/tests.rs::a_headers_rows_follow_the_view_and_its_state_and_never_the_data`: absent controls, `title #false` with and without `trailing`, waiting, withheld, not applying here, failed with no good draw. Add `Extension::header_rows(surface)`, which builds nothing (`builds()` unchanged)
- [x] 3.5 RED `declared/input_tests.rs::the_tab_keys_move_the_headers_tabs_first`; with no header they move the body's (GUARD, by binding the body first)
- [x] 3.6 RED `declared/tests.rs::literal_tabs_draw_and_answer_before_the_first_answer`, the choice kept when it arrives; `Tab each=` in the title's place gives the manifest's title, and a literal `Button` is absent until then
- [x] 3.7 RED `declared/tests.rs::a_preference_decides_what_a_region_draws`: `{pref.x}` and `when="pref.x"` in `trailing`

## 4. Drawing and the keys

- [x] 4.1 GUARD `src/ui/extension_view/header/tests.rs::no_header_is_drawn_as_the_title_alone`, every width from 0 to 80 and heights 0, 1 and 2, against today's cells written out; by moving the title one cell. Move `render_title` into `header.rs`
- [x] 4.2 RED `src/ui/widget/segmented.rs::tests::a_wide_label_is_placed_by_cells`. Count cells; its popover's cells are unchanged (GUARD, by dropping its separator's width)
- [x] 4.3 RED `header/tests.rs::a_header_lines_up_with_the_title_and_the_right_edge`: text, the segmented control for a title and in `trailing`, each quiet node, a `Button`, a wide and a combining grapheme in the title and in a tab, both themes and the three glyph sets
- [x] 4.4 RED `header/tests.rs::what_does_not_fit_leaves_in_order_and_whole`: a title, two quiet nodes (one of 60 cells), three tabs (the last chosen) and a button, at every width from 60 to 0. At each: no glyph cut but the title's, a capped text's and the chosen tab's, every hit over drawn cells, no two overlapping, `+N` the number that left and no target, the nodes left out answered
- [x] 4.5 RED `header/tests.rs::the_pointer_and_the_clock_move_nothing`: 4.4's widths again with each target pointed and with `now` crossing `9s`, `59s`, `59m59s` and `23h59m`, giving identical rects and the same drawn set; and the drawer animating for an `Elapsed` in the header over a still body
- [x] 4.6 RED `src/ui/extension_view/tree/tests.rs::tabs_that_do_not_fit_keep_the_chosen_one`, in a body and a header by one function, with `+N`; `tabs_wider_than_the_room_draw_only_the_ones_that_fit_whole` passes unwritten. If any `.snap` changes, take D6's fallback and amend D6
- [x] 4.7 RED `src/ui/orchestrator/tests/declared_gestures.rs::a_focused_drawers_action_answers_its_key_and_the_index`: with the agent's pane and with a view behind it, docked and floating, the index opened by F1 and closed, `confirm=`, the key unanswered once the drawer gives the keys back, and a bare letter still typed to the agent
- [x] 4.8 RED `declared_gestures.rs::a_drawers_header_stays_while_its_body_scrolls`: side and bottom drawers, floating and docked; wheel over the header and the body, the bar dragged to its end, with a `sticky` head under it
- [x] 4.9 RED `declared_gestures.rs::a_header_answers_a_click_and_a_key_alike`: its tabs choose the body, its button runs its action once with the row chosen in the body, by click and by key, and by key at the width where the button left
- [x] 4.10 RED `declared_gestures.rs::a_fitted_drawer_measures_its_header`: `title #false`, withheld, then allowed, the card changing by exactly one row, its view asked once a frame in each. Make `CARD_CHROME_ROWS` a function of `header_rows`
- [x] 4.11 RED `declared_gestures.rs::a_hidden_title_leaves_the_hosts_parts`: close mark and its click with a `Button` under it, Esc, accent, resize edge, error banner under a header, a withheld extension headed by the manifest's title; its door, index entry and consent by the manifest's title (GUARD, by pushing the header's hits first)
- [x] 4.12 RED `declared_gestures.rs::a_broken_save_keeps_the_last_header`

## 5. What an author has

- [x] 5.1 RED `tests/packages/authoring.rs::a_header_is_drawn_clicked_and_snapshotted_by_the_harness`: `click "merged"`, `expect`, `expect-absent`, a snapshot at 46x30. `extension_test.rs` calls the same function
- [x] 5.2 RED `authoring.rs::what_a_size_drops_from_a_header_is_noted_and_fails_nothing`, in `plugin check`, the one command that runs the tests; `expect-absent … because="no room"` passes there and fails where it fits, and the inspector says it
- [x] 5.3 RED `src/cli/lsp/tests.rs::inside_a_region_only_what_it_holds_is_offered`: `header` at the top, `title` and `trailing` in it, nodes in each, hover, and a diagnostic for a `List`
- [x] 5.4 RED `tests/architecture/generated_docs.rs::the_check_the_editor_and_the_reference_read_one_table`, walking `REGIONS`. Generate the Regions section and the schemas with `make extension-docs`
- [x] 5.5 FIXTURE `showcase` gains a drawer with `title` and `trailing`, one with tabs for a title and one with none, each with tests and snapshots at 46x30, 46x8 and 30x12
- [x] 5.6 DOCS `plugins/uze/skills/author/references/extension.md` and `web/content/docs/workspace/extensions.mdx`: surface, body and region in one paragraph; the two recipes; header or `sticky`; header tabs take the tab keys, so a body's `Tabs` under them has none; a header's action has a `key`; `pref.*` is how the operator chooses what a header shows. Then `make web-check`
- [x] 5.7 DOCS the design-system skill. Rewrite the three standing rules this changes: "A surface's header shows only its capitalised name, muted" (its name, or what its author puts in the header's regions), "A plugin's drawer is headed by one row, its title" (by its header, one row or none) and "No empty line at the top of a surface" (a header with nothing in it has no row). Add the order things leave a header, `segmented` there and chips in a body, no `primary`, no trust statement on that row
- [x] 5.8 DOCS `docs/architecture/invariants.md`: a view with no region is headed as it was, the host's parts are never an author's, the pointer moves nothing in a header, and what leaves a header keeps a key, each tied to its test

## 6. What does not change

- [x] 6.1 GUARD `every_plugin_of_the_repositorys_marketplace_checks_clean` and `uze agent plugin check` on each plugin of `tests/_fixtures/canonical`, by moving the title one cell. `git diff --stat -- '*.snap'` lists new files only
- [x] 6.2 GUARD `crates/uze-extensions/tests/budget.rs`: a view with no header binds in what it did, and a header with a `Tab each=` of 500 binds and draws within the budget, by leaving regions out of `NODE_CAP`'s count
- [x] 6.3 DOCS in `extension-view-layout`'s design, wherever it then is, say that its non-goal "Controls in the drawer's title and `header=#false`" is superseded by this change

## 7. In the real terminal

- [ ] 7.1 A journey, `journeys/suites/04-workspace/36-a-drawers-tabs-stand-on-its-title-row.yml` (renumber if 35 has not landed), tagged `gate`: open a drawer, change its tab on the title row by click and by key, run a header button's action by click and by its key. It checks the records the action's script wrote to the store, never the screen. Three runs in the `uze-journeys` container. It must fail with the header's hits not registered
- [ ] 7.2 LOOK in a real terminal, in a world of its own: both themes, the three glyph sets, side, bottom, floating and fitted, at 80 and 200 columns, and a `Button` at the right end of `trailing` right under the close mark
- [ ] 7.3 `make check` and `openspec validate --all --strict`
