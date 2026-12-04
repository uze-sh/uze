# Decisions — workspace-sidebar-collapse

## D1 — The sidebar's form travels in `Reserved`, with Full as its default

- status:   pending
- task:     3.1, 3.2
- commit:   e29bdedd
- trigger:  `compute_layout` has four production callers and some twenty test callers; a new parameter on it would touch all of them.
- decided:  `Reserved` (what the layout takes from the agent area) gains `sidebar: SidebarForm`, Default `Full`. The model's `reserved()` fills it from `sidebar_form()`; the handshake and `agent_room` name it themselves; a test that passes `Reserved::default()` is still a full sidebar.
- rejected: A fourth parameter on `compute_layout`, which makes each caller derive the form separately and is how they disagree.
- blast:    `render.rs::Reserved`, `compute_layout`, `declared/band.rs::reserved`, `mouse.rs::agent_room`, `orchestrator.rs` handshake.

## D2 — Pressing the divider during a peek ends the peek and starts no drag

- status:   pending
- task:     5.3
- commit:
- trigger:  The spec says the peek ends and the drag proceeds as in the full form; a sidebar that is hidden again has no column left to drag, so a drag would move nothing the operator can see.
- decided:  `ResizeSidebar` ends the peek and sets `dragging_sidebar` only if the form is then not hidden. From a rail that peeked (rename, Recent), the drag proceeds on the full sidebar's divider as before.
- rejected: Pinning on a divider press (a peek that turns into a form without being asked); a drag against a column that is not drawn.
- blast:    `mouse.rs`, the `ResizeSidebar` arm.

## D3 — A peek can open a rail as well as a hidden sidebar

- status:   pending
- task:     5.6, 5.7
- commit:
- trigger:  Recent and renaming need the full column, and the spec has both return a rail to the rail.
- decided:  `peek_sidebar` opens any form that is not full; `recent_peek` and `rename_peek` record why, so leaving Recent or ending the rename ends only the peek they opened.
- rejected: Opening the rail permanently for these (it would forget the form).
- blast:    `orchestrator.rs` peek methods, `session/recent.rs`, `tabs.rs`.

## D4 — The bar's index hint sits just left of `≡ uze`, and the restart left of it

- status:   pending
- task:     5.8
- commit:
- trigger:  Both the spec's "left of `≡ uze`" and the release notice's old place at the right end want the same column.
- decided:  Right to left: `≡ uze`, the index hint (not full only), the restart, then a plugin's items.
- rejected: The hint left of the restart: the one thing in the bar that is news should stay nearest the door.
- blast:    `render/bar.rs`.

## D5 — The rail keeps the agent in front inside its window by overriding the wheel

- status:   pending
- task:     6.2
- commit:
- trigger:  "Scrolls and keeps the agent in front in view" admits a rail the wheel has moved away from the agent in front.
- decided:  The window is the wheel's offset (`tree_scroll`, shared with the full tree), moved the least that includes the agent in front. The wheel still scrolls among positions that include it.
- rejected: A remembered "follow" flag that releases the window to the wheel until the agent changes: state for a rail that rarely overflows.
- blast:    `render/rail.rs`.

## D6 — A wide initial takes the glyph's separating column

- status:   pending
- task:     6.1
- commit:
- trigger:  The rail has four columns: a gutter, the status glyph with the space that parts it from a name, and one column left for the initial. A two-cell initial has none.
- decided:  The glyph's trailing space is dropped for a wide initial, so the character is drawn whole.
- rejected: Cutting a wide initial to its first narrow character, which has none, or drawing half of it.
- blast:    `render/rail.rs::draw_agent`.

## D7 — A peek stays open while the operator is in the sidebar

- status:   pending
- task:     5.3
- commit:
- trigger:  After hand-testing, a peek that closed on choosing an agent or on pressing the divider made renaming, reordering and resizing impossible from a rail or hidden sidebar.
- decided:  Choosing an agent and pressing the divider keep the peek; it ends only on a press outside the sidebar (the pane), on `pin`, or on its own control. This supersedes the earlier "peek is for one choice" and D2's divider rule.
- rejected: Ending the peek on choosing (what shipped first): the sidebar disappears under the operator mid-gesture.
- blast:    `session/mouse.rs` (SelectTab, ResizeSidebar arms).
