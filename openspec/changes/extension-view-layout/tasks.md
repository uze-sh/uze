<!-- One pull request, its commits split by group. A task marked RED starts
from the failing test it names. One marked GUARD names a test that already
passes: it is proved by the mutation beside it, which must turn it red. -->

## 1. The contract

- [x] 1.1 RED `catalog.rs::tests::a_list_takes_a_gap_and_a_table_rows_to_choose`. Add `sticky` to `COMMON_PROPS` and `COMPOSED_PROPS`, `gap` to `List`, `id` and `action` to `Table`, and their one-line docs
- [x] 1.2 RED `compiled.rs::tests::sticky_stands_only_ahead_of_what_scrolls` (after a `List`, inside an item, in a `template`, under a repeated `Stack`, alone, after a `use`, a repeated `Badge`, a `List` and a `Table` with `each`). The place rule of D4 as one function over a `CompiledView`, answering path, span and reason
- [x] 1.3 RED `capability/extension/tests.rs::a_sticky_node_is_refused_where_it_could_not_stay`. Say it in the check with line, column and what to write, and refuse a `sticky` that is not a literal
- [x] 1.4 RED `declared/compose.rs::tests::a_composed_answer_keeps_its_head_or_is_refused_whole`. Say it for a composed answer by the node's path

## 2. A list's gap and an item's ground

- [x] 2.1 RED `tree/tests.rs::a_lists_gap_stands_between_items_and_belongs_to_none` (total rows, no hit and no ground in a gap, none before the first or after the last). Carry `gap` from the binder to `NodeKind::List`; draw it, count it in `height`, step over it and leave it out of the chosen rows
- [x] 2.2 RED `tree/tests.rs::a_section_folds_a_list_counting_its_gaps`: the mark stands where the gap would start, with no blank row over it
- [x] 2.3 `tree/tests.rs::a_pointed_item_is_one_block_from_edge_to_edge`, for hover and for selection, in both themes. Expected RED: the items on both sides of a gap, which take no ground, since there is no gap yet. Expected GUARD, by dropping `rows` for 1 in the ground's rectangle: a blank row of the item's own gap, a short line, a cut line, a `Box` with a ground, an item cut at each edge
- [x] 2.4 RED `declared_gestures.rs::the_arrows_pass_over_a_gap_and_bring_only_the_item_into_sight`, in a drawer with a gap of 1 and of 3

## 3. A table's rows

- [x] 3.1 RED `declared/tests.rs::a_table_with_an_action_hands_it_the_item_of_the_row`, with a table that names neither over a list in the same view, which takes no key from it (GUARD, by registering every table). Rename the act of a list to rows to choose and register it for a `Table` naming `action` or `id`, with the items the binder already collects
- [x] 3.2 RED `tree/tests.rs::a_choosable_table_reads_as_a_list_under_its_headings` (ground and target across the column gaps and every line of a tall row, headings inert, a button in a cell first, a section's rows lifted without a ground), with a table that names neither beside it, its cells as today (GUARD, by insetting every table). One helper for the state, ground and target of a row, used by `list` and `table`; inset a choosable table with its headings through `list_inner` in `natural`, `height` and `table`, and answer its chosen row to `sight`
- [x] 3.3 RED `declared_gestures.rs::enter_on_a_tables_chosen_row_does_what_a_click_on_it_does_once`: click, arrows, Enter once, a page of a long table, the arrows stopping at its last row over a list; and `confirm=` with the row's fields, on a `view` and on a drawer whose view is closed

## 4. The head

- [x] 4.1 RED `tree/tests.rs::a_head_is_kept_only_while_it_leaves_the_rest_room`, at 4, 5, 6, 10 and 30 rows with heads of 1, 2 and 6. Carry `sticky` on `view::Node`; `h` as D1 defines it, and whether it is kept (D3)
- [x] 4.2 RED `tree/tests.rs::what_is_under_a_head_scrolls_and_the_head_does_not`: cells, hits in both windows, none of the body's over the head, `at_end` at the end and before it, `animates` from the head alone and from the body alone, the bar's track, visible and total; and, with the same head, a view that fits, a section that folds, a band and a status row, whose cells are those without `sticky` (GUARD, by keeping a head where nothing scrolls). Paint the two windows and merge them by D2's table
- [x] 4.3 RED `tree/tests.rs::a_chosen_row_is_brought_under_the_head_and_never_behind_it`, upwards and downwards, with a list in the head too, whose chosen row is never hidden
- [x] 4.4 RED `tree/tests.rs::an_item_taller_than_the_room_under_a_head_shows_its_top_there`, and through the client that Enter acts on it
- [x] 4.5 RED `tree/tests.rs::a_resize_past_the_heads_threshold_keeps_the_last_row_shown`
- [x] 4.6 RED `declared_gestures.rs::a_head_that_outgrows_half_while_scrolled`: the view goes to its top and the pressed tab is on screen. `ContentRows` carries the head
- [x] 4.7 RED `declared_gestures.rs::a_drawers_head_stays_while_its_list_is_scrolled_paged_and_dragged`, in a side drawer, a bottom drawer of 8 rows, a view and an overlay: wheel over the head and over the body, PageDown and PageUp, the bar dragged to both ends (but in an overlay, whose bar takes no drag today), a tab of the head clicked while scrolled
- [x] 4.8 RED `declared_gestures.rs::a_fitted_drawer_cut_short_by_the_frame_keeps_its_head`; its card as tall as without `sticky` when it fits is the GUARD in it, by adding `h` to `content_rows`
- [x] 4.9 RED `tests/packages/authoring.rs::a_head_a_size_does_not_keep_is_noted_and_fails_nothing`: the author's harness notes it, and `plugin check` prints the note
- [x] 4.10 RED `tree/tests.rs::a_head_costs_its_own_rows` and `a_frame_measures_the_tree_once_and_then_only_down_to_its_last_row`, in nodes measured, over `NODE_CAP` nodes loose in the stack, in a list, in a `List gap=65535` and in a table, at the top and scrolled: `stacked`, `list` and `table` stop past the window. `crates/uze-extensions/tests/budget.rs`: binding the same tree costs what it does without the head
- [x] 4.11 RED `tree/tests.rs::a_chosen_row_that_starts_in_the_head_neither_scrolls_nor_is_hidden`

## 5. Icons

- [x] 5.1 RED `src/ui/theme.rs::tests::every_icon_an_extension_may_name_draws_in_every_glyph_set`, both directions; it fails on `comment`
- [x] 5.2 GUARD first, by giving `review.comments` a glyph in `dark.json`: `src/ui/orchestrator/tests/slots.rs::the_review_count_is_led_by_a_mark_only_in_a_nerd_font`. Then `Symbol::ReviewComments`, `IconGlyph::Own` and the review's drawer on it, the exception in `load.rs` renamed, `icon.comment` given its glyphs and the theme schema regenerated. `1 draft · 6h12 today` in `slots.rs` and `1 draft` in `review/tests.rs` pass unwritten
- [x] 5.3 RED `capability/extension/tests.rs::an_unknown_icon_is_refused_with_what_it_is_close_to` (`calender`, `git-merge`, a declared icon misspelled, `zebra`, a name of 200 characters)
- [x] 5.4 RED `capability/extension/tests.rs::a_table_an_icon_reads_names_icons` (`{table:field}`, `{table::key}`, one table per locale, `default=`, an empty entry), with the same extension loading as installed (GUARD, by making the load path strict); `src/cli/lsp/tests.rs::a_table_an_icon_reads_is_told_in_the_editor`; and `tests/packages`: `uze agent plugin check` failing at the entry's line
- [x] 5.5 RED `declared/tests.rs::a_name_no_icon_has_draws_nothing_and_says_so`. Keep the unknown name in the trace, say it in the inspector and warn when a fixture gives it

## 6. What an author has

- [x] 6.1 RED `tests/architecture/generated_docs.rs::the_author_skill_carries_the_reference`. Write the reference to both places; `make extension-docs` for them and for the schemas under `docs/extensions/`
- [x] 6.2 `extension.md`: a head and when it is kept, `gap`, a table's rows, that `key=` takes the first `List` or `Table` that chooses, that an overlay opens with row 0 of each selected and the arrows never cross between them, the link to the shipped reference, a name nothing holds. The same on `web/content/docs/workspace/extensions.mdx`, then `make web-check`
- [x] 6.3 The `showcase` fixture gains a component using all of it, with tests an author could write: `scroll "down" 100` then the tab still clicked, `press "enter"` and `click` on a table's row with `expect-action`, and snapshots at 46x30, 46x8 and 100x30
- [x] 6.4 The language server completes and documents the new properties, in the cases of `src/cli/lsp/tests.rs`
- [x] 6.5 The design-system skill: an item is one block with a gap that is nobody's, a head stays and gives way, and the blank exception is `review.comments`
- [x] 6.6 `docs/architecture/invariants.md`: a view that asks for nothing new is drawn as it was, a head never makes a row unreachable, and every listed icon draws, each tied to its test

## 7. In the real terminal

- [x] 7.1 A journey, `04-workspace/35-a-drawer-keeps-its-head-and-its-table-answers.yml`, tagged `gate`: a drawer with sticky tabs over a table longer than it is, scrolled to its end by the wheel, its tab changed, a row chosen with the arrows and run with Enter, one clicked. It checks the records the action's script wrote to the store, never the screen, and asks no `confirm=`. Three runs in the `uze-journeys` container
- [x] 7.2 Look at it in a real terminal in a world of its own: both themes, the three glyph sets, a side drawer and a short bottom one
- [x] 7.3 Every existing snapshot passes unwritten: `uze agent plugin check` on `plugins/workspace`, `plugins/pingpong` and each plugin of `tests/_fixtures/canonical`, `every_plugin_of_the_repositorys_marketplace_checks_clean`, and `git diff --stat -- '*.snap'` lists new files only
- [x] 7.4 The gate of the pull request, and `openspec validate --all --strict`
