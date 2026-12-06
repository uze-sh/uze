# Decisions — workspace-sidebar-collapse

## D1 — The layout travels in `Reserved`, with the sidebar as its default

- status:   accepted
- task:     3.1, 3.2
- commit:   092204a5
- trigger:  `compute_layout` has four production callers and some twenty test callers; a new parameter on it would touch all of them.
- decided:  `Reserved` (what the layout takes from the agent area) gains `sidebar: SidebarForm` (`Full` or `Focus`), Default `Full`, and `menu_rows`. The model's `reserved()` fills them; the handshake and `agent_room` name the layout themselves; a test that passes `Reserved::default()` is still the sidebar.
- rejected: A fourth parameter on `compute_layout`, which makes each caller derive the layout separately and is how they disagree.
- blast:    `render.rs::Reserved`, `compute_layout`, `declared/band.rs::reserved`, `mouse.rs::agent_room`, `orchestrator.rs` handshake.

## D2 — The rail, the peek and `pin` are dropped for one menu

- status:   accepted
- task:     5.x
- commit:   092204a5
- trigger:  Hand-testing the first plan (full, rail, hidden, with a peek) showed the peek closing under the operator mid-rename and mid-resize, the rail answering little a menu does not, and every form multiplying what hides, what returns and what survives.
- decided:  Two layouts, the sidebar and the focused one; the agents are reached from a menu on the strip. The persisted pair of booleans becomes `focus_mode`; the rail renderer, `Tip`, the snap and `SNAP_COLUMNS` leave.
- rejected: Keeping the rail "for later" (dead code and a second set of rules); a peek that stays until the pane is pressed (the operator's own correction, then dropped with the form).
- blast:    `ui.rs`, `render/rail.rs` (removed), `widget/tip.rs` (removed), `session/mouse.rs`, `client_layout.rs`, the design-system and the invariants.

## D3 — The menu's rectangle is the layout's `sidebar` while it is open

- status:   accepted
- task:     3.1, 5.3
- commit:   092204a5
- trigger:  The wheel over the tree, the drag of a space and the classification of a click on a row already resolve against `layout.sidebar`; a second rectangle would mean teaching each of them about it.
- decided:  `compute_layout` answers the menu's card as `layout.sidebar` (under the strip, at the sidebar's widest width, a fixed 28 rows, shortened to the room there is). The menu's hits are spliced in ahead of every other hit, since the first rect holding a press answers it, and its ground is a hit of nothing.
- rejected: A `menu` field beside `sidebar` that every site would have to check; registering the menu's hits last (the pane would answer first).
- blast:    `render.rs::compute_layout`, `render/menu.rs`, `FrameMetrics::menu_rows`.

## D4 — The menu is the sidebar's tree, not a copy of it

- status:   accepted
- task:     5.3
- commit:   092204a5
- trigger:  The operator asked that a new space open its name for editing in the menu as it does in the sidebar; rename, folds, drag and the wheel are the same ask.
- decided:  The spaces loop of `render_sidebar` becomes `draw_spaces`, called by the sidebar and by `render/menu.rs`; the menu adds only its frame, a rule and the `+ space` foot, and shows Recent where Recent is open.
- rejected: A flat list of agents drawn for the menu (loses rename, folds and drag, and drifts from the sidebar).
- blast:    `render/sidebar.rs`, `render/menu.rs`.

## D5 — The menu binds no key, so `Esc` does not close it

- status:   accepted
- task:     5.4
- commit:   092204a5
- trigger:  The prototype closed the menu on `Esc`; a scope that takes `Esc` takes it from the agent, and a scope that seals the keyboard must be leavable (`every_scope_that_seals_can_be_left`).
- decided:  The menu is pointer-only: it closes on choosing another agent, on its control, on `»` and on any press outside it. A keyboard-only operator has `toggle-focus`.
- rejected: A `menu` scope with `Esc` (it takes the agent's key while open).
- blast:    `session/mouse.rs`, `session/keys.rs`.

## D6 — Choosing the agent in front keeps the menu open

- status:   accepted
- task:     5.4
- commit:   092204a5
- trigger:  Renaming and reordering an agent start from a click on its row, and the agent in front is the one the operator is most likely to rename.
- decided:  Choosing any other agent closes the menu; choosing the one in front leaves it open, as the sidebar's own click on it renames or drags rather than moves.
- rejected: Closing on every row (the menu could not be used to rename the agent in front).
- blast:    `session/mouse.rs`, the `SelectTab` arm.

## D7 — The strip's chip is a prefix and a chevron, not a rebuilt tab

- status:   accepted
- task:     5.2
- commit:   092204a5
- trigger:  The strip already draws the agent in front as a tab with its own hits (select, rename, drag); the prototype showed `uze › ✦ agent ▾` as one chip.
- decided:  The space and `›` are a control drawn before the tabs, the chevron is a mark inside the agent's chip, and both open the menu; the tab's own hits stay beside them.
- rejected: Replacing the agent's tab with a new widget (it would lose rename and drag on the strip).
- blast:    `render/tab_strip.rs`.
