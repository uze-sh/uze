## 1. Remembered layout

- [x] 1.1 Add `focus_mode` (`bool`, default false, no field-level `serde(default)`) to `WorkspaceLayout` in `crates/uze-workspace/src/client_layout.rs`, with `Additive` in its doc; add it to its manual `Default`, to `shape()` in `orchestrator.rs` and to the round-trip test's literal
- [x] 1.2 Tests: a layout without the field opens with the sidebar at its saved width; the value round-trips; a file with an unknown extra field keeps width, folds and route; `tests/architecture/earlier.rs` stays green
- [x] 1.3 Carry it through `WorkspaceModel` so a quit saves it; `menu_open` stays model-only and is never written; derive the layout with a single method
- [x] 1.4 Correct the stale comments that say the management modal has a menu column

## 2. The action and its symbols

- [x] 2.1 `uze-keys`: `Action::ToggleFocus` (`toggle-focus`), no default binding; pushed in `offered_without_a_key`; added with its reason to `every_action_is_either_bound_or_deliberately_unbound`; its `affordances()` entry
- [x] 2.2 `uze-theme`: symbols for entering and leaving the focused layout in the dark and ascii themes and the schema; update `Symbol::Manage`'s doc; no inline glyphs

## 3. Geometry

- [x] 3.1 `sidebar_and_column` takes the layout (sidebar as today, focused 0); `Reserved` names it and the menu's rows; `compute_layout` answers the menu's rectangle as `layout.sidebar` while it is open
- [x] 3.2 Its callers share one layout: the render, the per-frame PTY resize, `agent_room`, and the attach handshake, which builds `Reserved { bar: true, .. }` and the persisted layout from `layout.workspace` itself
- [x] 3.3 Tests: the pane widens by the sidebar's columns in the focused layout; the menu floats and moves nothing; the handshake and the frame agree

## 4. The manage door moves to the bar

- [x] 4.1 `has_bar()` returns true; the bar draws `≡ uze` at its right end in the accent, ahead of the release notice (hit `OpenManage`, colour-only hover); `≡` leaves the header
- [x] 4.2 Rewrite the tests that assert no bar, and those that click `≡` in the header
- [x] 4.3 Update the journeys that click `≡` in the sidebar to click it in the bar
- [x] 4.4 Add: no plugin items still draws the bar; the PTY size agrees in the handshake, per frame and in `agent_room`

## 5. The focused layout and its menu

- [x] 5.1 Header ends `+ space │ «`; `«` enters the focused layout; its click equals `toggle-focus` (`affordances.rs`)
- [x] 5.2 Top strip, in the focused layout: `»` first, then the space in front, then the agent in front with a chevron, laid out before everything else; the attention mark when another agent tab (never a shell) is `Completed`
- [x] 5.3 `draw_spaces` extracted from `render_sidebar`; `render/menu.rs` draws it in a card under the strip with `+ space` at its foot, hits registered ahead of every other and its ground a hit of nothing
- [x] 5.4 The menu closes on choosing another agent, on its control, and on a press the workspace answers outside it (after every popup, picker, menu, dialog, modal and drawer); choosing the agent in front keeps it; it binds no scope and no key
- [x] 5.5 Recent opens in the menu in the focused layout and closes it on leaving; entering the focused layout closes Recent; renaming opens the menu for the edit; errors are toasts; the new-agent popup anchors beside the strip's control
- [x] 5.6 The bar offers the action index as a `HintAction` left of `≡ uze` in the focused layout, by its name and never its chord
- [x] 5.7 Tests: enter and leave and what is remembered; the control names the space and follows the agent; the mark appears, clears, and a finishing shell never raises it; open, choose, click away, press again; a popup opened from the menu keeps it; `Esc` reaches the pane; the menu is not remembered; Recent, rename and errors; the index hint's click equals its key; the divider drags with no snap

## 6. Design system, docs, journey

- [x] 6.1 `.agents/skills/design-system/SKILL.md`: the bar's rules (always drawn; `≡ uze` in the accent first from the right) and the two layouts
- [x] 6.2 `docs/architecture/invariants.md`: the way back, the menu never remembered and keyless, the pane sized by what is drawn, the manage door in the bar, each tied to its test
- [ ] 6.3 A journey scene that enters the focused layout, opens the menu and returns, checked against the saved layout (written; not run here)

## 7. Verify

- [ ] 7.1 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`, `uze agent rules check`, `openspec validate --all --strict`
- [ ] 7.2 Run the real client by hand in both layouts, with a plugin bar and without one, in a narrow terminal, with a pane selection active while the menu opens, renaming and creating a space from the menu
