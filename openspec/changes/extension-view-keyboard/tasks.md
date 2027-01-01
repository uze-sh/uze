## 1. The question

- [x] 1.1 RED `declared_gestures.rs::a_drawers_question_is_asked_in_the_view_already_open_beside_it`. Show the view that stands and asks as it is, not anew

## 2. Focus

- [x] 2.1 RED `input_tests.rs::focus_moves_through_the_controls_in_the_order_drawn_and_back`. `Command::FocusPrevious`, the ring of controls, and what each built-in does with the command
- [x] 2.2 RED `input_tests.rs::enter_on_a_focused_toggle_or_button_does_what_a_click_on_it_does`, and `focus_starts_at_the_row_chosen_last`
- [x] 2.3 RED `tree/tests.rs::a_focused_button_and_toggle_are_told_from_every_other`
- [x] 2.4 RED `declared_gestures.rs::a_views_controls_are_walked_and_pressed_from_the_keyboard`, with the hints, and `a_drawers_controls_take_no_key_that_types_in_the_pane`

## 3. What it says and shows

- [x] 3.1 The component catalog, the author reference and the invariants
- [x] 3.2 A journey pressing a button and flipping a toggle with the keys
- [x] 3.3 The recordings that change

## 4. Fields and headers

- [x] 4.1 RED `declared_gestures.rs::a_field_takes_what_is_typed_in_a_view_and_in_an_overlay`, with what Esc is called while typing
- [x] 4.2 RED `declared_gestures.rs::a_drawers_field_takes_what_is_typed_only_while_it_is_typed_into`
- [x] 4.3 `declared_gestures.rs::a_drawers_header_keeps_tab_for_its_tabs_and_its_button_out_of_the_ring`

## 5. What is on screen now

- [x] 5.1 RED `declared_keys.rs::a_field_that_went_is_not_typed_into_when_it_is_back` and the tests beside it: focus and typing end with what they were on
- [x] 5.2 RED `input_tests.rs::a_rows_control_is_known_by_what_its_row_holds`, and a control known by its item rather than its position
- [x] 5.3 RED `tree/tests.rs::the_controls_told_of_are_the_ones_a_press_reaches`
- [x] 5.4 RED `declared_keys.rs::a_paste_goes_where_a_letter_does`
- [x] 5.5 RED `declared_keys.rs::a_drawer_typed_into_is_drawn_by_a_heavy_edge`, and the rule in the design system
- [x] 5.6 `declared_keys.rs::what_is_typed_goes_where_the_frame_says_in_any_order`

## 6. What the person did not end

- [x] 6.1 RED `declared_cut_short.rs::what_is_typed_for_a_field_that_went_is_for_nothing_else`, and what ends the wait
- [x] 6.2 RED `input_tests.rs::a_field_is_typed_into_while_it_is_drawn_whatever_else_its_row_says`, and `naming_the_controls_reads_each_item_once`
- [x] 6.3 RED `input_tests.rs::enter_in_a_field_sends_no_form_the_frame_did_not_show`
- [x] 6.4 RED `declared_gestures.rs::a_drawer_under_the_spaces_card_answers_neither_a_key_nor_a_press`, and everything in front said by `Front`
- [x] 6.5 `declared_cut_short.rs::a_burst_does_what_its_events_do_a_frame_apart`, the loop and the tests taking input through one function
- [x] 6.6 The random walk reads the frames alone, over every kind of surface
