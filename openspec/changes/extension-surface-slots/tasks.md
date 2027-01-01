<!-- One pull request, after `extension-view-layout` lands. Commits split by
group. A task marked RED starts from the failing test it names. One marked
GUARD names a test that passes at once: the mutation beside it must turn it
red. -->

## 1. The contract

- [ ] 1.1 RED `crates/uze-contract/src/region.rs::tests::a_region_says_which_surfaces_have_it_and_what_it_holds`. Add `Region`, `Fill`, `RegionSpec` and `REGIONS` (D4) with a one-line doc for each region
- [ ] 1.2 RED `crates/uze-contract/src/compiled.rs::tests::expansion_counts_what_the_header_holds`, templates included. Add `CompiledView.regions` and the one iterator over regions and body; move `expansion` onto it
- [ ] 1.3 RED `compiled.rs::tests::a_view_compiled_without_regions_still_reads`: a document with no `regions` key

## 2. The check

- [ ] 2.1 RED `crates/uze-core/src/capability/extension/tests.rs::a_header_is_read_apart_from_the_body`: the three forms of `title`, `trailing`, a header after the body, a view of a header alone ("draws nothing")
- [ ] 2.2 RED `tests.rs::a_header_refuses_what_it_does_not_hold`, each with line, column and what to write: a `List`, a `Chart` behind a `use`, two `Tabs` or a `Text` in `title`, `each`/`grow`/`min-width`/`sticky`/`primary`, `trailing #false`, `title` at the top level, an unknown word, `header` twice, `Header`
- [ ] 2.3 RED `tests.rs::a_region_is_refused_unless_every_surface_of_the_view_has_it`: a band, a drawer with a view, a composed and a resident source. Hand `compile_view` the surfaces that name the file
- [ ] 2.4 RED `tests.rs::ids_icons_and_lookups_of_a_header_are_the_views`: a duplicate `id` across header and body, an unknown icon in `trailing`, a `show` in the body on the header's tabs accepted

## 3. The binding

- [ ] 3.1 RED `crates/uze-extensions/src/declared/tests.rs::a_header_is_bound_before_its_body_in_one_id_space`. Bind regions, carry them in `Content::Tree`, list them in the inspector
- [ ] 3.2 RED `declared/input_tests.rs::the_tab_keys_move_the_headers_tabs_first`; with no header they move the body's (GUARD, by binding the body first)
- [ ] 3.3 RED `declared/tests.rs::a_title_whose_field_is_missing_is_the_manifests`, with control characters and a 4,000-character value, and `SurfaceInfo.title` the manifest's in each case (GUARD, by answering the header's)
- [ ] 3.4 RED `declared/tests.rs::a_headers_rows_follow_the_view_and_never_the_data`: absent controls, `title #false` with and without `trailing`, waiting, withheld, failed with no good draw. `SurfaceInfo` says the rows

## 4. Drawing

- [ ] 4.1 GUARD `src/ui/extension_view/header/tests.rs::no_header_is_drawn_as_the_title_alone`, every width from 0 to 80 and heights 0, 1 and 2, compared with a copy of today's expected cells; by moving the title one cell. Move `render_title` into `header.rs`
- [ ] 4.2 RED `header/tests.rs::a_header_lines_up_with_the_title_and_the_right_edge`: text, `Tabs` for a title, each compact node in `trailing`, both themes and the three glyph sets
- [ ] 4.3 RED `header/tests.rs::what_does_not_fit_leaves_in_order_and_whole`: one header with a title, two quiet nodes, three tabs (the last chosen) and a button, at every width from 60 down to 0. At each: no glyph cut but the title's and the chosen tab's, every hit over drawn cells, no two overlapping, and what is drawn a subset of the width above
- [ ] 4.4 RED `header/tests.rs::a_pointed_control_in_a_header_lifts_as_in_a_body`
- [ ] 4.5 RED `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_header_stays_while_its_body_scrolls`: side and bottom drawers, floating and docked; wheel over the header and the body, the bar dragged to its end, with a `sticky` head under it
- [ ] 4.6 RED `declared_gestures.rs::tabs_in_the_header_choose_the_body`, by click and by key with the drawer focused, and a `Button` there runs its action once with its item
- [ ] 4.7 RED `src/ui/orchestrator/tests/declared.rs::a_fitted_drawer_measures_its_header`: one row shorter with no title, asked for its view once a frame
- [ ] 4.8 RED `declared.rs::a_hidden_title_leaves_the_hosts_parts`: close mark and its click, Esc, accent, resize edge, error banner under a header, a withheld extension headed by the manifest's title; its door and its action index entry by the manifest's title (GUARD, by pushing the header's hits first)
- [ ] 4.9 RED `declared.rs::a_broken_save_keeps_the_last_header`

## 5. What an author has

- [ ] 5.1 RED `tests/packages/authoring.rs::a_header_is_drawn_clicked_and_snapshotted_by_the_harness`: `click "merged"`, `expect`, `expect-absent`, a snapshot at 46x30. `extension_test.rs` calls the same function
- [ ] 5.2 RED `authoring.rs::what_a_size_drops_from_a_header_is_noted_and_fails_nothing`, in `plugin test` and `plugin check`
- [ ] 5.3 RED `src/cli/lsp/tests.rs::inside_a_region_only_what_it_holds_is_offered`: `header` at the top, `title` and `trailing` in it, nodes in each, hover, and a diagnostic for a `List`
- [ ] 5.4 RED `tests/architecture/generated_docs.rs::the_reference_prints_every_region`, and `region.rs::tests::the_check_the_editor_and_the_reference_read_one_table` in the crate that can see all three. Generate the Regions section and the schemas with `make extension-docs`
- [ ] 5.5 The `showcase` fixture gains a drawer with `title` and `trailing`, one with tabs for a title and one with none, each with tests and snapshots at 46x30, 46x8 and 30x12
- [ ] 5.6 `plugins/uze/skills/author/references/extension.md` and `web/content/docs/workspace/extensions.mdx`: surface, body and region in one paragraph, the two recipes, header or `sticky`, give a header's action a `key`; then `make web-check`
- [ ] 5.7 The design-system skill: the anatomy table of the design, the order things leave a header, no `primary` there, no trust statement on that row. `docs/architecture/invariants.md`: a view with no region draws as it did, and the host's parts are never an author's, each tied to its test

## 6. What does not change

- [ ] 6.1 GUARD `every_plugin_of_the_repositorys_marketplace_checks_clean` and `uze agent plugin check` on each plugin of `tests/_fixtures/canonical`, by moving the title one cell. `git diff --stat -- '*.snap'` lists new files only
- [ ] 6.2 GUARD `crates/uze-extensions/tests/budget.rs`: a view with no header binds in what it did; `NODE_CAP` counts a header's nodes, by leaving regions out of the walk

## 7. In the real terminal

- [ ] 7.1 A journey, `journeys/suites/04-workspace/36-a-drawers-tabs-stand-on-its-title-row.yml`, tagged `gate`: open a drawer, change its tab on the title row by click and by key, press a header button. It checks the record the action's script wrote to the store, never the screen. Three runs in the `uze-journeys` container. Load-bearing: it fails with the header's hits not registered
- [ ] 7.2 Look at it in a real terminal, in a world of its own: both themes, the three glyph sets, side, bottom, floating and fitted, at 80 and 200 columns, and the chips' ground on the raised card
- [ ] 7.3 `make check` and `openspec validate --all --strict`
