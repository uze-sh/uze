## Why

The workspace sidebar is always there, at 28 to 40 columns, so an operator
who wants the agent's pane to have the room has no way to take it: the only
resize stops at `MIN_SIDEBAR_WIDTH`. The sidebar is navigation, not the
work, and a person focused on one agent pays for it in every row.

## What Changes

- The workspace gains a second **layout**, the **focused layout**, beside
  the sidebar it has today. Two layouts, no form between them (an earlier
  plan had a rail of initials and a peek; hand-testing showed neither
  earned its keys). The layout is remembered between runs.
- The sidebar header ends in `«`, which enters the focused layout. There the
  top strip begins with `»`, which returns, and then the space in front and
  the agent in front as one control with a chevron (`uze › ✦ agent ▾`, with
  an attention `!` while another agent has finished).
- Pressing that control opens a **menu of agents**: the sidebar's own tree,
  drawn in a card under the strip, with `+ space` at its foot. It floats, so
  the pane does not move, and it is pointer-only: it binds no key. Choosing
  another agent closes it; so does any press outside it. A new space opens
  its name for editing, as in the sidebar.
- The focused layout still tells when an agent needs the operator, shows
  runtime errors as toasts, and keeps the action index reachable from the
  bar.
- `≡` (the management modal's door) leaves the sidebar header and moves to
  the bar under the pane as `≡ uze`, at its right end, in the accent, in
  both layouts. The bar is therefore always drawn, not only when a plugin
  declares an item.
- A `toggle-focus` action enters and leaves the focused layout. It ships
  with **no default chord**: `alt+b` was refused by the keymap on purpose (a
  shell in the pane uses it to move by word). It is in the action index and
  can be bound in the operator's keymap.

## Capabilities

### New Capabilities
- `workspace-layouts`: the sidebar and the focused layout, how each is
  entered and left, the menu of agents the focused layout reaches them by,
  and that the choice persists.

### Modified Capabilities
- `space-groups`: in the focused layout the new-agent popup is anchored beside the strip's control.
- `recent-work`: in the focused layout, recent opens in the menu of agents, and leaving it closes that menu.

## Impact

- `crates/uze-workspace/src/client_layout.rs`: one additive boolean
  (`focus_mode`) in the `workspace` section of the machine-scoped
  `ClientLayout` record.
- `crates/uze-keys`: one action (`toggle-focus`), unbound by default.
- `crates/uze-theme`: symbols for entering and leaving the focused layout,
  in every built-in theme and the schema; the `Manage` symbol's doc.
- `src/ui.rs`, `src/ui/orchestrator/render.rs`, `orchestrator.rs`,
  `session/mouse.rs`: layout learns the focused layout and the menu's
  rectangle; its four callers share one.
- `src/ui/orchestrator/render/`: the menu (`menu.rs`) over the sidebar's own
  tree (`draw_spaces`), the strip's controls, the manage door in the bar;
  `declared/bar.rs`'s `has_bar`.
- `.agents/skills/design-system/`: the bar's rule and the two layouts, in the
  same change.
- Journeys and tests that click `≡` in the sidebar header move with it.
- No new dependency, no new container, so no diagram changes.
- Unchanged: the management modal (it has its own layout and no menu
  column), the sidebar itself, Recent.
