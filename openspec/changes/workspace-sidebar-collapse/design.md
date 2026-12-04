## Context

Read from the code (a first version of this plan was reviewed against it
and corrected; what follows is what the code says):

- Geometry is one function: `compute_layout` (`src/ui/orchestrator/render.rs`)
  calls `ui::sidebar_and_column`, which splits the frame into a sidebar of
  `clamp_sidebar_width` columns (28 to 40; `MIN_SIDEBAR_WIDTH` exists because
  an agent's detail row needs its cwd and its alias on one line) and the
  column. `sidebar_and_column` has one production caller. The management
  modal has its **own** `compute_layout` and no menu column (the sidebar was
  replaced by tabs), so it is untouched; comments in `src/ui.rs` (`:15`,
  `:388`) and `client_layout.rs` (`:32`) that say otherwise are stale and are
  corrected here.
- `compute_layout` itself has four production callers: the render
  (`render.rs`), the attach handshake (`orchestrator.rs`, which passes
  `Reserved::default()`), the per-frame resize that sizes the PTY
  (`orchestrator.rs`), and `agent_room` in `mouse.rs`. Each computes
  `reserved` its own way today.
- The width is persisted: `ClientLayout.sidebar.width`, machine-scoped, one
  file (`client_layout.rs`), read through `uze_document` with
  `or_default`, so any parse error opens the whole file's defaults.
- The divider is already draggable (`WorkspaceHit::ResizeSidebar`,
  `dragging_sidebar`; the handler writes `sidebar_width` on every move).
- The header today ends `+ space │ ≡`; `≡` is `Symbol::Manage`, hit
  `OpenManage`, the modal's only pointer entry; `ctrl+o` is its key.
- The bar (`render/bar.rs`) is reserved when `has_bar()` (`declared/bar.rs`)
  says something stands in it: the release notice, a plugin door, or a plugin
  or drawing bundled item. The design-system says never for an empty bundled
  item.
- `Esc` is the agent's key, and the keymap refuses chords a shell uses:
  `load.rs` says of `alt+b` and its neighbours that "a shell in the pane
  capitalises, deletes and moves by word on those, and the workspace scope
  takes a chord before the pane ever sees it".
- `AgentTabStatus` is `Working | Completed | Selected | Idle`; `Completed`
  is "finished while the user was looking elsewhere".
- Recent seals the keyboard and is drawn inside the sidebar column.
- The sidebar's tree (spaces, their agents, rename, create) is drawn by one block of `render_sidebar`; the menu reuses it by that block being a function (`draw_spaces`).

## Goals / Non-Goals

**Goals:**
- Take the sidebar's columns for the agent's pane, with every agent still
  one control away and always a visible way back.
- No key is taken from the pane or the agent by this change.
- Every gesture has a pointer affordance and is in the action index.
- The sidebar and the management modal behave exactly as today.

**Non-Goals:**
- A rail of initials, or a sidebar that peeks open: both were built and
  hand-tested, and dropped. A second form is a second set of rules (what
  hides, what returns, what survives a peek) for a gain the menu gives
  more simply.
- Widths between the focused layout and 28 columns: the rows do not fit.
- A default chord (see D5).
- Changing what the rows show, how spaces fold, or Recent.

## Decisions

### D1. One additive boolean in the `workspace` section

`WorkspaceLayout` gains `focus_mode: bool` (default false; struct-level
`#[serde(default)]` already applies, so no field-level attribute, which
`a_record_field_defaults_only_when_it_is_additive` would count). A boolean
rather than an enum means a newer build's unknown layout cannot make an
older build discard the whole layout, which `or_default` would otherwise
do. Additive by the `earlier-releases` rule: no shape, no rung, no floor
change. The sidebar's width keeps its meaning, so leaving the focused
layout restores it. Both the manual `Default` impl and the literal
constructors name the field. Machine-scoped, like everything in the file.

### D2. The menu is model state, floats, and takes no keys

`WorkspaceModel.menu_open: bool`, never persisted. The menu is the sidebar's
tree in a card under the strip, at the sidebar's width, so it floats over
the pane and the PTY is never resized by it. It binds no scope and no key,
so it cannot take `Esc` from the agent and cannot seal the keyboard (which
would also have failed `every_scope_that_seals_can_be_left`). It closes on
choosing another agent, on a press of its own control, and on a press the
workspace itself answers outside it (the press then acts: "the first click
acts"). "Outside" is decided after every open popup, picker, menu, dialog,
modal and drawer has had the press, so a rename or the new-agent popup
opened from the menu does not close it. Choosing the agent already in front
keeps it open, which is how the operator stays to rename or reorder.
Keyboard-only operators use `toggle-focus`.

### D3. One layout, computed once; the menu's rectangle is the layout's

`sidebar_and_column` takes the layout: sidebar is today's rule, focused is
width 0 and the column is the frame. `Reserved` names the layout and, while
the menu is open, the rows it keeps (a fixed height, where the tree measures its own overflow, as
`tree_overflow` is); `compute_layout` then answers the menu's rectangle as
`layout.sidebar`, so the wheel, the drag of a space and the click
classification, which already resolve against that rectangle, work in the
menu unchanged. The menu's hits are registered ahead of every other hit,
since the first rect holding a press answers it, and its own ground is a hit
of nothing so a press on a blank row never reaches the pane.

### D4. The menu reuses the sidebar's tree, not a copy of it

`draw_spaces` (extracted from `render_sidebar`) draws the spaces and their
agents into any `Rows`; the sidebar and `render/menu.rs` both call it. A
rename, a new space's name field, drag-to-reorder, folds and the wheel are
therefore the sidebar's, by construction. The menu adds only its frame, a
rule and the `+ space` foot, and shows Recent where Recent is open.

### D5. One action, no default chord

`Action::ToggleFocus` (`toggle-focus`) is registered with no default
binding. The index lists only actions with a binding in a reachable scope
(`Keymap::available`), so it is also pushed in `offered_without_a_key`, as
`DeliverAllTasks` is, and added with its reason to the list in
`every_action_is_either_bound_or_deliberately_unbound`. It is found in the
index and bound in `keys.json`, in a scope live over the pane and its
surfaces (`surfaces`). `alt+b` and its neighbours are refused by the keymap
for the reason in Context, so none is chosen here.

### D6. `≡ uze` moves to the bar, and the bar is always drawn

`≡ uze` is a UZE item at the bar's right end, in the accent, ahead of the
release notice (which keeps its place first among the plugin items), hit
`OpenManage`, colour-only hover. `has_bar()` itself returns true, so
render, the per-frame PTY size and `agent_room` agree. The attach handshake
does not read it (it builds before any model exists), so it builds
`Reserved { bar: true, .. }` and the persisted layout itself. Bundled items
still draw nothing when empty. Cost: two rows (a hairline and the row) in
every workspace that had no bar, and an amendment of the design-system's bar
rules in this change.

### D7. What leaves with the sidebar

- The attention mark on the strip's control is `AgentTabStatus::Completed`
  for agent tabs other than the one in front (shell tabs also enter
  `completed_panes`, so the mark filters with `agent_tabs_of`).
- Errors (`model.error`) become toasts in the focused layout.
- The bar draws no hint of UZE's own in either layout: it carries `≡ uze` and
  the shortcuts declared, and the action index is reached by its key.
- Renaming an agent opens the menu for the edit and closes it with it.
- The new-agent popup's anchor falls back to the strip's control instead of
  `Rect::default()`.
- Opening Recent in the focused layout opens the menu showing Recent;
  leaving Recent closes a menu Recent opened and no other; entering the
  focused layout closes Recent.

### D8. Symbols and themes

New symbols for entering (`«`) and leaving (`»`) the focused layout, added
to the dark and ascii themes and the theme schema; the chevron is the
existing `Dropdown`. `ChevronCollapsed` is not reused (it means a folded
section). `Symbol::Manage`'s doc stops saying "a column's header ends in".

## Risks / Trade-offs

- [Everything anchored to `layout.sidebar` assumes it is the column: the
  menu's rectangle takes its place while open, and is empty otherwise] →
  the menu's rectangle is what those sites already resolve against, and the
  focused layout's tests cover each.
- [The bar always drawn costs two rows and rewrites a design-system rule] →
  operator chose it; the rule is amended in the change.
- [The menu covers part of the pane while open] → it is a menu: pointer-only,
  closed by any press outside it, and the strip stays visible over it.
- [Without a chord, entering the focused layout is pointer or index only] →
  deliberate; a binding is one line later.
- [A menu sized by its tree moves under the pointer as a space folds] →
  the card has one fixed height (28 rows, shortened to the room there is);
  the tree scrolls inside it.

## Migration Plan

Additive. A layout without the boolean opens with the sidebar; an older
build reading a newer file ignores it (and, writing it back, drops it:
alternating two builds on one machine forgets the layout, which is
acceptable for a preference). No rung, no floor change. Rollback is
ignoring the field.

## Open Questions

Diagrams: no container, dependency or relationship changes, so nothing under
`docs/architecture/` changes.
