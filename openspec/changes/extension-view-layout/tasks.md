<!-- One pull request. Each task starts from the failing test it names; the
groups are its commits. -->

## 1. The contract

- [ ] 1.1 Add `sticky` to `COMMON_PROPS` and `COMPOSED_PROPS`, `gap` to `List`, `id` and `action` to `Table`, and their one-line docs. First: `catalog.rs::tests::a_list_takes_a_gap_and_a_table_rows_to_choose`
- [ ] 1.2 The place rule of D4 as one function over a `CompiledView`, answering path, span and reason. First: `compiled.rs::tests::sticky_stands_only_ahead_of_what_scrolls` (after a `List`, inside an item, in a `template`, under a repeated `Stack`, alone, after a `use`)
- [ ] 1.3 Say it in the check with line, column and what to write, and refuse a `sticky` that is not a literal. First: `capability/extension/tests.rs::a_sticky_node_is_refused_where_it_could_not_stay`
- [ ] 1.4 Say it for a composed answer by the node's path. First: `declared/compose.rs::tests::a_composed_answer_keeps_its_head_or_is_told_why_not`

## 2. A list's gap and an item's ground

- [ ] 2.1 Carry `gap` from the binder to `NodeKind::List`; draw it, count it in `height`, step over it when folding and leave it out of the chosen rows. First: `tree/tests.rs::a_lists_gap_stands_between_items_and_belongs_to_none` (total rows, no hit and no ground in a gap, none before the first or after the last)
- [ ] 2.2 First: `tree/tests.rs::a_section_folds_a_list_counting_its_gaps`
- [ ] 2.3 First: `tree/tests.rs::a_pointed_item_is_one_block_from_edge_to_edge` (a blank row of its own gap, a short line, a cut line, a `Box` with a ground, an item cut at each edge), for hover and for selection, in both themes. It may pass from the start for what #436 fixed; whatever it finds is fixed here
- [ ] 2.4 First: `declared_gestures.rs::the_arrows_pass_over_a_gap_and_bring_only_the_item_into_sight`, in a drawer with a gap of 1 and of 3

## 3. A table's rows

- [ ] 3.1 Rename the act of a list to rows to choose and register it for a `Table` naming `action` or `id`, with the items the binder already collects. First: `declared/tests.rs::a_table_with_an_action_hands_it_the_item_of_the_row`
- [ ] 3.2 First: `declared/tests.rs::a_table_that_names_neither_takes_no_key_from_the_list_under_it`
- [ ] 3.3 One helper for the state, ground and target of a row, used by `list` and `table`; inset a choosable table with its headings, and answer its chosen row to `sight`. First: `tree/tests.rs::a_choosable_table_reads_as_a_list_under_its_headings` (ground and target across the column gaps and every line of a tall row, headings inert, a button in a cell first, a section's rows lifted without a ground)
- [ ] 3.4 First: `tree/tests.rs::a_table_that_names_neither_draws_the_cells_it_drew`
- [ ] 3.5 Through the client: click, arrows, Enter once, `confirm=` with the row's fields, a page of a long table. First: `declared_gestures.rs::enter_on_a_tables_chosen_row_does_what_a_click_on_it_does_once`

## 4. The head

- [ ] 4.1 Carry `sticky` on `view::Node`; count the head's rows at a width, its gap included, and decide whether it is kept (D3). First: `tree/tests.rs::a_head_is_kept_only_while_it_leaves_the_rest_room`, at 4, 5, 6, 10 and 30 rows with heads of 1, 2 and 6
- [ ] 4.2 Paint the two windows and report the rows and the bar of the one that scrolls. First: `tree/tests.rs::what_is_under_a_head_scrolls_and_the_head_does_not` (cells, hits in both windows, none of the body's over the head, the bar beside the body alone)
- [ ] 4.3 First: `tree/tests.rs::a_chosen_row_is_brought_under_the_head_and_never_behind_it`, upwards and downwards, with a list in the head too
- [ ] 4.4 First: `tree/tests.rs::crossing_the_heads_threshold_keeps_the_last_row_shown`
- [ ] 4.5 First: `tree/tests.rs::a_head_changes_no_cell_where_nothing_scrolls` (everything fits, a section that folds, a band, a status row)
- [ ] 4.6 Through the client, in a drawer 80x30, a bottom drawer of 8 rows, a view and an overlay: wheel over the head and over the body, PageDown and PageUp, the bar dragged to both ends, a tab of the head clicked while scrolled. First: `declared_gestures.rs::a_drawers_head_stays_while_its_list_is_scrolled_paged_and_dragged`
- [ ] 4.7 First: `src/ui/orchestrator/tests/declared.rs::a_fitted_drawer_is_as_tall_with_a_head_as_without_one`
- [ ] 4.8 A head over the largest tree in `crates/uze-extensions/tests/budget.rs` and the frame's own budget test

## 5. Icons

- [ ] 5.1 Hold the list and the glyphs together. First: `src/ui/theme.rs::tests::every_icon_an_extension_may_name_draws_in_every_glyph_set`, both directions; it fails on `comment`
- [ ] 5.2 Give `icon.comment` its two glyphs, measured in Cascadia Mono, Noto Sans Mono and Consolas; remove its exception from `load.rs`; update what the review count's tests expect
- [ ] 5.3 Suggest names by spelling, then by a shared word, then where the list is. First: `capability/extension/tests.rs::an_unknown_icon_is_refused_with_what_it_is_close_to` (`calender`, `git-merge`, a declared icon misspelled, `zebra`)
- [ ] 5.4 The pass over the lookup tables an `Icon` reads, run by the check and the language server alone. First: `capability/extension/tests.rs::a_table_an_icon_reads_names_icons`
- [ ] 5.5 First: `crates/uze-application/src/application/extensions/compiled.rs::tests::an_installed_extension_whose_table_names_no_icon_still_loads`
- [ ] 5.6 Keep the unknown name in the trace, say it in the inspector and warn when a fixture gives it. First: `declared/tests.rs::a_name_no_icon_has_draws_nothing_and_says_so`

## 6. What an author has

- [ ] 6.1 Write the reference to both places. First: `tests/architecture/generated_docs.rs::the_author_skill_carries_the_reference`; then `make extension-docs`
- [ ] 6.2 `extension.md`: a head and when it is kept, `gap`, a table's rows, "the first `List` or `Table` with rows to choose", the link to the shipped reference, a name nothing holds. The same on `web/content/docs/workspace/extensions.mdx`
- [ ] 6.3 The `showcase` fixture gains a component using all of it, with tests an author could write: `scroll "down" 100` then the tab still clicked, `press "enter"` and `click` on a table's row with `expect-action`, and snapshots at 46x30, 46x8 and 100x30. First: those tests, red until groups 2 to 4 are in
- [ ] 6.4 The language server completes and documents the new properties. First: a case in `src/cli/lsp`'s completion tests for `Table`
- [ ] 6.5 The design-system skill: an item is one block with a gap that is nobody's, a head stays and gives way, and `icon.comment` is no exception
- [ ] 6.6 `docs/architecture/invariants.md`: a view that asks for nothing new is drawn as it was, a head never makes a row unreachable, and every listed icon draws, each tied to its test

## 7. In the real terminal

- [ ] 7.1 A journey, `04-workspace/34-a-drawer-keeps-its-head-and-its-table-answers.yml`, tagged `gate`: a drawer with sticky tabs over a table longer than it is, scrolled to its end by the wheel, its tab changed, a row chosen with the arrows and run with Enter, one clicked. It checks the records the action's script wrote to the store, never the screen. First: the journey, red before group 4
- [ ] 7.2 Look at it by hand with `make try`: both themes, the three glyph sets, a side drawer and a short bottom one; the mark for `comment` is judged here
- [ ] 7.3 Every existing snapshot passes unwritten: `uze agent plugin check` on `plugins/workspace` and each plugin of `tests/_fixtures/canonical`, and `git diff --stat -- '*.snap'` lists new files only
- [ ] 7.4 `make check`, `cargo test --workspace --no-fail-fast`, `openspec validate --all --strict`
