Lab: a PoC module added to the workspace client's own test harness, in scratch
exports of the audited sources and of the fix, debug build on Linux (WSL2). It
raises the two layers on the model, draws the frame and sends real key and mouse
events through `Attach::handle`. No terminal and no installed binary took part.
Tracked as GHSA-4g2m-8478-7pmp.

## INPUT-1

- **Fix**: a frame is drawn by `front::Layer::DRAWN` and the last layer of it
  standing is the front (`src/ui/orchestrator/front.rs`), which alone takes keys,
  text and the pointer (`session/keys.rs`, `session/mouse.rs`, `answering_hits`
  in `orchestrator.rs`). Nothing opens while `a_question_stands`, and a question
  just come to the front waits for its frame and 300 ms
  (`src/ui/orchestrator/arrival.rs`).
- **Regression test**: in `src/ui/orchestrator/tests/layers.rs`, by property:
  - one order, drawn and answered by:
    `the_layers_are_drawn_in_the_order_decided`, and
    `the_layer_on_top_on_the_screen_is_the_one_that_answers`, which reads the
    top layer off the frame for every two layers that can stand together;
  - a covered question answers nothing:
    `the_question_under_another_is_answered_after_it`,
    `the_answers_shown_are_the_ones_pressed`;
  - nothing opens under a question: `nothing_opens_while_a_question_stands`,
    `a_row_under_something_else_has_no_menu_and_does_not_light`;
  - the pointer and a paste stay in front:
    `nothing_the_pointer_does_on_the_overview_reaches_the_pane`,
    `nothing_pasted_on_the_overview_reaches_the_pane` (fails when the overview
    is made to forward a paste to the pane),
    `what_was_held_when_a_question_came_is_let_go_of`,
    `each_thing_held_is_let_go_of_when_a_question_comes`;
  - a question waits to be seen: `a_question_answers_nothing_until_it_was_seen`,
    `a_burst_answers_one_question`.

  `src/ui/orchestrator/tests/declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`
  walks random events over an extension's surfaces while the index, the release
  notes, the status legend, a menu, an interrupt question, a rename and the
  overview come and go on top.

  `cargo test --locked --lib -- orchestrator::tests::layers orchestrator::tests::declared_walks`:
  ```
  test result: ok. 17 passed; 0 failed; 1 ignored; 0 measured; 1734 filtered out; finished in 6.41s
  ```
  The one ignored is the longer walk, run by hand. These tests name
  `front::Layer`, so they do not compile against the audited sources; the PoC,
  which compiles on both, is what shows the failure there.
- **Exploit re-run**: against the audited sources the PoC printed what findings.md
  quotes. Against the fix:
  ```
  POC card: approval's commands readable=false
  POC card: after Right, approval open, on_approve=false
  POC card: after Enter, approval open, on_approve=false, card open=false
  POC card: the project still awaits approval=true
  POC offer, List: after Enter, offer open=false, approval open, on_approve=false, the project still awaits approval=true
  POC offer, Programs: after Enter, offer open=false, approval open, on_approve=false, the project still awaits approval=true
  POC index: opened under the approval=false, typed into it=None, approval open, on_approve=false
  POC menu: opened behind the approval=false
  POC overview: program has the mouse=false: drag sent []
  POC overview: program has the mouse=false: paste sent []
  ```
  With a menu open the index now opens over it, and is what the frame shows
  there. The question over the management screen was not run as a PoC; the
  pairwise test covers it.
- **Residual**: no way to answer a covered layer is known. Accepted limits, and
  gaps in the proof:
  - 300 ms on screen is no proof that a question was read;
  - a toast is drawn over every layer and answers its own press, though while a
    question stands its offer opens nothing;
  - leaving, and the brake on extensions' writes, work over a question by design;
  - every layer is tested two at a time; three or more at once rest on the one
    order, and on the walk for the layers it raises.

  `extension-view-keyboard` lists no residual for layers. The limits it does list
  (typing lost when its field goes, an item without an `id`, a row kept by its
  position) are about a surface's own controls.

## Gate

- `openspec validate --all --strict`: 114 passed, 0 failed.
- `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`:
  clean.
- The two test modules above: passed. `cargo test --locked --test architecture`:
  60 passed.
- Not run for this record, which adds one test to the fix: `cargo test
  --workspace`. #447 reports its suites passing, except three tests that need a
  terminal its shell lacked and that failed the same on `main`; its merge passed
  CI's gate.
