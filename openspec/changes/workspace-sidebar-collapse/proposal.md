## Why

The workspace sidebar is always there, at 28 to 40 columns, so an operator
who wants the agent's pane to have the room has no way to take it: the only
resize stops at `MIN_SIDEBAR_WIDTH`. The sidebar is navigation, not the
work, and a person focused on one agent pays for it in every row.

## What Changes

- The workspace sidebar gains three **forms**: **full** (today), **rail** (a
  narrow column of agent initials) and **hidden** (no column; the pane takes
  its width). The form is remembered between runs. ("Form", not "mode":
  `recent-work` already calls the tree and recent the sidebar's modes.)
- The sidebar header ends in `«`, which hides it. While hidden, the top
  bar's left edge carries `▸ <space in front>`, which **peeks**: it opens
  the sidebar at full width, and it stays while the operator works in it
  (choosing, renaming, resizing) until they press outside it, in the pane. While peeking, `pin` stands where
  `«` stood: pressing it keeps the sidebar open, full, and `«` returns.
- A peek is pointer-only and **takes no keys**: `Esc` and every other key
  stay the agent's.
- Dragging the sidebar's divider left past a snap threshold turns it into
  the rail (5 columns: state mark, initial, a blank row between spaces); dragging
  it right restores the full width the operator last had. Hovering a row of
  the rail names the agent beside it before the click.
- A hidden sidebar still tells when an agent needs the operator (the top
  bar's `▸` control carries a `!`), shows runtime errors as toasts, and
  keeps the action index and the new-agent popup reachable.
- `≡` (the management modal's door) leaves the sidebar header and moves to
  the bar under the pane as `≡ uze`, at its right end, in every form. The
  bar is therefore always drawn, not only when a plugin declares an item.
- A `toggle-sidebar` action hides and shows the sidebar. It ships with **no
  default chord**: `alt+b` was refused by the keymap on purpose (a shell in
  the pane uses it to move by word). It is in the action index and can be
  bound in the operator's keymap.

## Capabilities

### New Capabilities
- `sidebar-forms`: the workspace sidebar's full, rail and hidden forms, how
  each is entered and left, what each shows and gives up, and that the
  choice persists.

### Modified Capabilities
- `space-groups`: the new-agent popup is anchored beside the sidebar's control when the sidebar is not full.
- `recent-work`: while the sidebar is not full, recent peeks it, and leaving recent ends that peek.

## Impact

- `crates/uze-workspace/src/client_layout.rs`: two additive booleans in the
  `workspace` section of the machine-scoped `ClientLayout` record.
- `crates/uze-keys`: one action (`toggle-sidebar`), unbound by default.
- `crates/uze-theme`: symbols for hide and peek, in every built-in theme and
  the schema; the `Manage` symbol's doc.
- `src/ui.rs`, `src/ui/orchestrator/render.rs`, `orchestrator.rs`,
  `session/mouse.rs`: layout learns the form; its four callers share one
  effective sidebar.
- `src/ui/orchestrator/render/`: a rail renderer, the header and top-bar
  controls, the manage door in the bar; `declared/bar.rs`'s `has_bar`.
- `src/ui/widget/`: a `Tip` (text and a rect) for the rail's hover label.
- `.agents/skills/design-system/`: the bar's rule, the tip and the new
  controls, in the same change.
- Journeys and tests that click `≡` in the sidebar header move with it.
- No new dependency, no new container, so no diagram changes.
- Unchanged: the management modal (it has its own layout and no menu
  column), the full sidebar, Recent.
