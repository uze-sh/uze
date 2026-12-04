## 1. Remembered form

- [x] 1.1 Add `sidebar_rail` and `sidebar_hidden` (`bool`, default false, no field-level `serde(default)`) to `WorkspaceLayout` in `crates/uze-workspace/src/client_layout.rs`, with `Additive` in their doc; add them to its manual `Default`, to `shape()` in `orchestrator.rs` and to the round-trip test's literal; re-export through `uze-application`
- [x] 1.2 Tests: a layout without the fields loads full at its saved width; each combination round-trips; hiding a rail keeps `sidebar_rail`; a file with an unknown extra field keeps width, folds and route; `tests/architecture/earlier.rs` stays green (budget for `client_layout.rs` unchanged)
- [x] 1.3 Carry both through `WorkspaceModel` so a quit saves them; `peeking` stays model-only and is never written; derive one effective form (peeking means full) with a single method
- [x] 1.4 Correct the stale comments at `src/ui.rs:15`, `src/ui.rs:388` and `client_layout.rs:32` that say the management modal has a menu column

## 2. The action and its symbols

- [x] 2.1 `uze-keys`: `Action::ToggleSidebar` (`toggle-sidebar`), no default binding; push it in `offered_without_a_key` so the index lists it; add it with its reason to `every_action_is_either_bound_or_deliberately_unbound`; add its `affordances()` entry (the `«` and top-bar controls); a keymap file binding it in `surfaces` loads and works; the Keys screen is left as is (it lists bound pairs only)
- [x] 2.2 `uze-theme`: symbols for hide and peek in the dark, ascii and nerd themes and the schema; update `Symbol::Manage`'s doc; no inline glyphs (`no_chrome_glyph_is_written_where_it_is_drawn` stays green)

## 3. Geometry

- [x] 3.1 `sidebar_and_column` takes the form (full as today, rail `RAIL_WIDTH` 5, hidden 0); `compute_layout` takes the one effective sidebar from the model
- [x] 3.2 Make its four callers use it: the render, the per-frame PTY resize in `orchestrator.rs`, `agent_room` in `mouse.rs`, and the attach handshake, which builds `Reserved { bar: true, .. }` and the persisted form from `layout.workspace` itself; the PTY is sized from the drawn pane in every form
- [x] 3.3 Audit the hit and wheel sites at width 0 and 5, a test each: the `ResizeSidebar` hit in `render.rs` (not registered when hidden), wheel scrolling of the tree and of Recent in `mouse.rs`, `SelectTab` classification in `mouse.rs` and `tabs.rs`, the extension size fallback, `gestures.rs` `space_blocks`
- [x] 3.4 Layout tests: widths per form, the pane widens by the sidebar's columns when hidden, a peek draws full and the pane gives the columns back

## 4. The manage door moves to the bar (one commit)

- [x] 4.1 `has_bar()` returns true; the bar draws `≡ uze` at its right end, ahead of the release notice (hit `OpenManage`, colour-only hover); remove `≡` from the header
- [x] 4.2 In the same commit, rewrite the tests that assert no bar and that pin "an empty bundled item takes no row" (`tests/surfaces.rs`, `tests/slots.rs`) against `bar_item_view`/`item_draws`, and those that click `≡` in the header (`tests/modal.rs`, `tests/recent.rs`)
- [x] 4.3 In the same commit, update the journeys that click `≡` in the sidebar (`02-packages` two, `04-workspace` `18-…`) to click it in the bar
- [x] 4.4 Add: no plugin items still draws the bar; a bundled item with nothing to say still draws nothing; the PTY size agrees in the handshake, per frame and in `agent_room`

## 5. Hide, peek, pin and what must not be lost

- [x] 5.1 Header ends `+ space │ «`; `«` hides; hit and hover like the header's other controls, colour only; its click equals `toggle-sidebar` (`affordances.rs` text updated, including the one naming the header's trailing control)
- [x] 5.2 Top bar: when hidden, a leading `▸ <space in front>` control laid out before everything else on the strip, present whichever surface the pane shows, following the agent in front; the attention mark when another agent tab (never a shell) is `Completed`
- [x] 5.3 Peek: pressing the control sets `peeking` and draws the sidebar full; choosing an agent ends it; a press the workspace itself answers outside the sidebar ends it and acts, after every popup, picker, menu, dialog, modal and drawer has had the press, delivered against the layout it was made in; pressing the control again or the divider ends it; it binds no scope and no key
- [x] 5.4 While peeking, `pin` stands where `«` stood; pressing it clears `sidebar_hidden` and `sidebar_rail`, ends the peek, and `«` returns
- [x] 5.5 `toggle-sidebar` hides, and shows in the form it was hidden from with no peek
- [x] 5.6 Recent with the form: opening it from a rail or hidden peeks the sidebar showing Recent; leaving it ends a peek Recent opened and no other; a press that ends a peek closes Recent; hiding closes Recent; `hand_recent_the_keys_or_not` handles width 0
- [x] 5.7 Errors become toasts while the sidebar is not full; renaming an agent peeks for the edit and ends with it; the new-agent popup anchors beside the top bar's control (hidden) or the rail's first row (rail), not `Rect::default()`
- [x] 5.8 While not full, the bar offers the action index as a `HintAction` left of `≡ uze`, with the chord when bound and the name alone when not (`affordances.rs` text for `OpenActionIndex` updated)
- [x] 5.9 Tests: hide widens the pane; the control names the space and follows the agent; peek then choose hides again; click-away hides and the pane receives the click; a popup opened from the peek survives its own clicks and the peek ends on its choice; pressing the control or the divider ends the peek; `Esc` during a peek reaches the pane; pin from a hidden rail leaves full; restart during a peek starts hidden; the control survives a narrow strip and an open surface; the mark appears and clears and a finishing shell never raises it; Recent in each of the rules above; the bar hint's click equals its key

## 6. Rail

- [x] 6.1 `render/rail.rs`: one row per agent (status indicator, initial), a `Rule` between spaces, the space in front lifted, the agent in front marked as in full, folds ignored, empty spaces omitted; header holds only `«`; the hits are the full rows' per-agent hit
- [x] 6.2 The rail scrolls with the standard `Scrollbar` rules and keeps the agent in front in view
- [x] 6.3 Drag: in the `dragging_sidebar` branch a column under `SNAP_COLUMNS` (16) sets `sidebar_rail` and leaves the width, at or over it clears it and writes the clamped width; the rail's divider registers `ResizeSidebar`
- [x] 6.4 `widget::Tip` (text and a rect, nothing else); the rail anchors it beside the hovered row, draws it after the pane, registers no hit, and removes it when the pointer leaves the row
- [x] 6.5 `TestBackend` tests: rows per status; a blank row between spaces; the lifted space; a folded space listed; an empty space omitted; a wide-grapheme initial; scrolling to the agent in front; the tip's text and rect; snap in and out restores the width
- [ ] 6.6 Tune `SNAP_COLUMNS` by hand with the rail on screen; record the value in the constant's doc

## 7. Design system, docs, journey

- [x] 7.1 `.agents/skills/design-system/SKILL.md`: amend the bar's rules (always drawn; `≡ uze` first from the right ahead of the release notice; empty bundled items still draw nothing), add the tip, the three forms, `pin`, and that a peek takes no keys; run its checklist on every surface touched
- [x] 7.2 `docs/architecture/invariants.md`: the properties this change holds, each tied to its test (a peek is never persisted and takes no keys; a hidden sidebar always leaves a way back; the manage door is in the bar in every form)
- [ ] 7.3 A journey scene that hides, peeks, chooses, pins and restarts, checked against the saved layout rather than the output

## 8. Verify

- [ ] 8.1 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`, `uze agent rules check`, `openspec validate --all --strict`
- [ ] 8.2 Run the real client by hand in each form (full, rail, hidden, peek), with a plugin bar and without one, in a narrow terminal and with a pane selection active across a peek
