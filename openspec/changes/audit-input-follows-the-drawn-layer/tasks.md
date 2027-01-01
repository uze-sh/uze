## 1. INPUT-1 - what is drawn on top is what answers

- [x] 1.1 One ordered list, `front::Layer`, that `render.rs` draws by and `front` is read from; regression tests `layers.rs::the_layers_are_drawn_in_the_order_decided`, `the_layer_on_top_on_the_screen_is_the_one_that_answers`
- [x] 1.2 A covered question answers nothing, by key or press: `the_question_under_another_is_answered_after_it`, `the_answers_shown_are_the_ones_pressed`
- [x] 1.3 Nothing opens while a question stands, and no menu opens under anything: `nothing_opens_while_a_question_stands`, `a_row_under_something_else_has_no_menu_and_does_not_light`
- [x] 1.4 The pointer and a paste on the overview reach nothing behind it, and what was held when a question came is let go of: `nothing_the_pointer_does_on_the_overview_reaches_the_pane`, `nothing_pasted_on_the_overview_reaches_the_pane`, `what_was_held_when_a_question_came_is_let_go_of`, `each_thing_held_is_let_go_of_when_a_question_comes`
- [x] 1.5 A question waits for its frame and 300 ms: `a_question_answers_nothing_until_it_was_seen`, `a_burst_answers_one_question`
- [x] 1.6 The random walk with layers coming and going: `declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`
- [x] 1.7 Exploit re-run: the PoC against the audited sources and against the fix

## 2. Close

- [x] 2.1 `docs/architecture/invariants.md`, "What is drawn on top is what answers", with the proving tests
- [x] 2.2 `openspec validate --all --strict`; write evidence.md
