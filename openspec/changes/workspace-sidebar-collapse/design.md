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

## Goals / Non-Goals

**Goals:**
- Hide the sidebar, or shrink it to a rail, with the agent's pane reflowed to
  the room, and always a visible way back.
- No key is taken from the pane or the agent by this change.
- Every gesture has a pointer affordance and is in the action index.
- The full sidebar and the management modal behave exactly as today.

**Non-Goals:**
- A floating sidebar: rejected by the operator; forms reflow the pane.
- Widths between the rail and 28 columns: the rows do not fit them.
- A default chord (see D7).
- Changing what the rows show, how spaces fold, or Recent.

## Decisions

### D1. Two additive booleans in the `workspace` section

`WorkspaceLayout` gains `sidebar_rail: bool` and `sidebar_hidden: bool`
(both default false; struct-level `#[serde(default)]` already applies, so no
field-level attribute, which `a_record_field_defaults_only_when_it_is_additive`
would count). The form is: hidden if `sidebar_hidden`, else rail if
`sidebar_rail`, else full. Hiding a rail sets only `sidebar_hidden`, so
showing it again returns the rail, across a restart too. The booleans (not an
enum) mean a newer build's unknown value cannot make an older build discard
the whole layout, which `or_default` would otherwise do. Additive by the
`earlier-releases` rule: no shape, no rung, no floor change. The width keeps
its meaning, so leaving the rail restores the last full width for free. Both
the manual `Default` impl and the two literal constructors (`shape()` and the
round-trip test) name the new fields. Machine-scoped, like everything in the
file.

### D2. Peek is model state, never persisted, and takes no keys

`WorkspaceModel.peeking: bool`. A peek is hidden plus the sidebar drawn full
while the operator is in it. Choosing an agent does not end it (rename,
reorder and resize all need it open). It ends on `pin`, on a press of its
own control, or on a press the workspace itself answers outside the sidebar
(the press then acts: "the first click acts"). "Outside" is decided after
every open popup, picker, menu, dialog, modal and drawer has had the press
(`mouse.rs` answers those first), so a popup opened from the peek, which
floats over the pane, does not end it; the peek ends when that popup's
choice is made. A press that ends a peek over the pane is delivered against
the layout it was made in, before the pane reflows. Pressing the divider
drags as in full and the peek stays. It binds
no scope and no key, so it cannot take `Esc` from the agent and cannot seal
the keyboard (which would also have failed
`every_scope_that_seals_can_be_left`). Keyboard-only operators use
`toggle-sidebar`, which never peeks.

### D3. One effective sidebar, computed once

The model derives the effective form (peeking means full) and the sidebar
`Rect`'s width from it, and all four `compute_layout` callers take that one
value, so none of them derives it separately. `sidebar_and_column` takes the
form: full is today's rule, rail is `RAIL_WIDTH = 5` (four content columns and
the divider), hidden is 0 and the column is the whole frame. The drag's
`ResizeSidebar` hit is not registered when hidden. A peek is in-flow, so the
pane's PTY resizes when it opens and closes; that is the existing cost of a
drawer opening, accepted over the overlay the operator rejected.

### D4. Dragging snaps and never overwrites the full width

In the drag branch: a pointer column under `SNAP_COLUMNS` (16) sets
`sidebar_rail` and leaves `sidebar_width` untouched; at or over it clears
`sidebar_rail` and writes `clamp_sidebar_width(column)` as today (always at
least 28, so a rail restores to a width that fits). Releasing in the rail
keeps it. The rail's divider registers `ResizeSidebar` so the same gesture
leaves it.

### D5. The rail is its own renderer, over the same data

`render/rail.rs`, not a branch inside the 1800-line `render_sidebar`. One row
per agent from `agents_in_drawing_order`: the row's status indicator
(`AgentTabStatus`'s glyph, the same one the full row draws) and the agent's
first grapheme as its initial; a `Rule` between spaces; the space in front
lifted; the agent in front marked as in full. Folds are ignored and empty
spaces omitted (the rail has no headers to fold or choose). It registers the
same per-agent hit the full rows register, so the "a surface belongs to the
agent" behaviour holds by construction, and it scrolls with the standard
`Scrollbar` rules when rows outnumber the column. Colours are `Token`s,
glyphs `Symbol`s.

### D6. The hover label is a widget; anchoring is the rail's

`widget::Tip` takes text and a rect and draws a label, nothing else (a widget
owns no hit-testing, state or layout). `render/rail.rs` chooses the rect
beside the hovered row and draws it after the pane; it registers no hit.
Precedent: `tab_strip.rs`'s `status_hint` already names what the pointer is
on, drawn in place; the tip floats because the rail's column cannot hold a
name. The design-system gets a rule in the same change.

### D7. One action, no default chord

`Action::ToggleSidebar` (`toggle-sidebar`) is registered with no default
binding. The index lists only actions with a binding in a reachable scope
(`Keymap::available`), so it is also pushed in `offered_without_a_key`, as
`DeliverAllTasks` is, and added with its reason to the list in
`every_action_is_either_bound_or_deliberately_unbound`. The Keys screen
builds its rows from bindings, so an unbound action is not listed there; it
is found in the index and bound in `keys.json`, in a scope live over the
pane and its surfaces (`surfaces`): a `workspace` binding is dead over every
sealing surface.
`alt+b` and its neighbours are refused by the keymap for the reason in
Context, so none is chosen here; a chord can be added later as one binding
plus its comment in `load.rs`. The pointer affordances are `WorkspaceHit`
variants for hide (`«`), peek (`▸`) and pin, each answering a click as the
action does.

### D8. `≡ uze` moves to the bar, and the bar is always drawn

`≡ uze` is a UZE item at the bar's right end, ahead of the release notice
(which keeps its place first among the plugin items), hit `OpenManage`,
colour-only hover. `has_bar()` itself returns true, so render, the per-frame PTY size and
`agent_room` agree. The attach handshake does not read it (it builds
`Reserved::default()` before any model exists), so it builds
`Reserved { bar: true, .. }` and the persisted form itself. Bundled items still
draw nothing when empty. Cost: two rows (a hairline and the row) in every
workspace that had no bar, and an amendment of the design-system's bar rules
("the only place a plugin may stand", "never for an empty bundled item") in
this change. Tests that assert there is no bar, and the journeys that click
`≡` in the sidebar, move with it. The header keeps `+ space │ «`.

Alternatives: `≡` beside `▸` on the top strip (zero rows, but back beside the
toggle the operator disliked); a bar drawn only in non-full forms (a door
that changes place with the form).

### D9. What leaves with the sidebar

- The attention mark on `▸` is `AgentTabStatus::Completed` for agent tabs
  other than the one in front (shell tabs also enter `completed_panes`, so
  the mark filters with `agent_tabs_of`), drawn with the theme's attention
  mark.
- Errors (`model.error`) become toasts while the sidebar is not full.
- The bar carries only the restart while a release waits; the notice after
  the restart, the extension notices, plugin sections, the spec summary,
  first steps and the timeline stay in full, reached by a peek.
- Renaming an agent (F2 draws over the row's label) peeks the sidebar for the
  edit and ends the peek with it.
- The action index, whose door is the first-steps header in the sidebar, is
  offered by a `HintAction` in the bar, left of `≡ uze`, while the sidebar is
  not full: click equals key, drawn as the action's name alone (no chord: the
  bar is for clicking, and the index lists every chord). Quit stays on its chord and in the index.
- The new-agent popup's anchor falls back to the top bar's control (hidden)
  or the rail's first row (rail) instead of `Rect::default()`.
- Opening Recent from a rail or hidden peeks the sidebar showing Recent;
  leaving Recent ends a peek Recent opened and no other; an action that ends
  a peek closes Recent (today a click in the pane hands Recent's keys back
  and leaves it drawn, which would leave it open in a column not drawn);
  hiding closes Recent.

### D10. Symbols and themes

New symbols for hide (`«`) and peek (`▸`), added to the dark, ascii and nerd
themes and the theme schema; `ChevronCollapsed` is not reused (it means a
folded section). `Symbol::Manage`'s doc stops saying "a column's header ends
in". The `pin` and `uze` words are labels, not glyphs.

## Risks / Trade-offs

- [Everything anchored to `layout.sidebar` assumes width above zero:
  `render.rs`'s resize hit, wheel handling in `mouse.rs`, Recent's hit-test,
  `SelectTab` classification in `mouse.rs` and `tabs.rs`, the extension size
  fallback, `gestures.rs` `space_blocks`, `new_agent_anchor`] → each is a
  task with a test at width 0 and 5.
- [The bar always drawn costs two rows and rewrites a design-system rule] →
  operator chose it; the rule is amended in the change.
- [Peek resizes the PTY and may disturb a pane selection] → same as a
  drawer; to be checked by hand (task 9.2).
- [The snap threshold feels wrong] → one constant, tuned by hand with the
  rail on screen before merge.
- [Without a chord, hiding is pointer or index only] → deliberate; a binding
  is one line later.
- [A `Tip` is new chrome] → one widget, one rule, a test that it registers no
  hit.
- [Many agents sharing an initial] → the tip names them for the pointer; the
  full sidebar is one peek away.

## Migration Plan

Additive. A layout without the booleans opens full; an older build reading a
newer file ignores them (and, writing it back, drops them: alternating two
builds on one machine forgets the form, which is acceptable for a
preference). No rung, no floor change. Rollback is ignoring the
fields.

## Open Questions

- The exact snap column (16 is a first value).
- The bar hint's wording for the index.

Diagrams: no container, dependency or relationship changes, so nothing under
`docs/architecture/` changes.
