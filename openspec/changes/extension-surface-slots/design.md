## Context

See proposal.md for why. What the host draws today, read from
`src/ui/orchestrator/render/declared.rs`, `src/ui/extension_view/` and
`src/ui/widget/`:

| Surface | Head | Body | Edge and foot | Over it |
| --- | --- | --- | --- | --- |
| drawer | one row: the title, muted, inset `TRAILING_PAD` | scrolls, one blank row under it | hairline card; close mark on the top edge; notice on the bottom edge; scrollbar on the right edge; the edge towards the pane resizes | error banner over the foot of the body; questions |
| view | the same row | scrolls, `TEXT_PADDING` over and under | footer row: keys at the left, notice at the right; scrollbar; no frame, no close mark | error banner; question over a scrim; the inspector beside it |
| overlay | the same row | scrolls | hairline card over a scrim; close mark; footer row | its notice |
| section | chevron, title, the extension's caption at the right end; the whole row folds and drags | folds with `N more`, never scrolls | one blank row | the caption says an error |
| status | none | one row, cut | none | none |
| band | none (the operator had a name mark taken out: it read as a button) | 1 to 6 rows | none | none |
| bar item | none | one line, at most 32 cells, all of it one target when it `opens` | none | a door named by the title where the item cannot be drawn |

Three places already hold something at the end of a heading row: the
section's caption, the chips of the built-in code and spec surfaces
(`lines.rs::render_modes`) and a popover whose segmented control stands for
its title. A drawer's is the one that holds nothing.

Constraints: an extension describes and the host draws; `uze-extensions`
depends on `uze-contract` alone; a view is static text a check reads whole;
a `CompiledView` is cached by release, so a field added to it migrates
nothing.

## Goals / Non-Goals

**Goals:**

- One model, one syntax and one table for every surface, with the drawer's
  header as the first row of it.
- A later surface or region is additive: what this version accepts keeps its
  meaning, and what it refuses may be accepted later.
- Nothing reachable is lost at any width.

**Non-Goals:**

- Any region beyond the drawer's header (D10 orders them).
- New colours, symbols or paddings.
- Adopting a header in the shipped extensions. Their snapshots stay, which
  is this change's own proof of D9; adopting is a change of its own.

## Decisions

### D1. A surface is a body and regions; the word is region

React gives a component `children` and named props that take nodes. A view
file maps onto that as it stands: what is at its top level is `children`,
the body, and a region is the named prop. Slot is taken: `slot="drawer"`
says where a surface stands, in the manifest and in `uze_contract::Slot`, so
"the drawer slot's title slot" would be unreadable. In prose: a surface
*stands in* a slot and *has* regions.

The whole model, with the version each part arrives in (D10):

| Region | drawer | view | overlay | section | status, band, bar | Default | Holds |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `header` / `title` | this change | later | later | later, text only | none | the manifest's title | text, one `Tabs`, or `#false` |
| `header` / `trailing` | this change | later | later | later, in the caption's place, quiet nodes only | none | nothing; in a section, the caption | compact nodes |
| `foot` / `leading`, `trailing` | later | later, beside the host's keys | later, beside the host's keys | none | none | nothing | compact nodes |
| body | always | always | always | always | always | | any node |

A section's whole header folds it and drags it, so a target inside it would
take cells from that gesture: quiet nodes only, and no `#false`, since a
section with no header cannot be unfolded. A status row, a band and a bar
item are one region already: on one row the body *is* the trailing region,
and a name on a band was removed at the operator's request.

### D2. The author writes a directive in the view

```kdl
header {
    title "GSD {version}"
    trailing {
        Text "{percent}%" role="secondary"
        Tabs id="tab" {
            Tab "phases" value="phases"
            Tab "log" value="log"
        }
    }
}

Stack gap=1 show="ui.tab=phases" { … }
Log lines="lines" show="ui.tab=log"
```

`header` is lowercase and top-level, as `template` and `lookup` are: in a
view lowercase speaks to the host and PascalCase draws. `title` and
`trailing` exist only inside it. Written at most once each, in any order, at
any place in the top level. The same words on every surface that has the
region.

Alternatives:

- **Properties** (`surface … header-tabs="…"`, `header=#false`): a property
  holds a value, not nodes, so each control would need a property of its
  own, per surface. This is the ad-hoc path.
- **`Slot "trailing" { … }`**, as web components do: the name is a string,
  so a typo is found by comparing strings, completion has nothing to offer
  after the quote, and it reads as a catalog node with nothing to contain it.
- **A `Header` node in the catalog**: `extension-view-layout` refused one
  because a container would mean something in a single place, and the reason
  holds: a catalog node is allowed wherever its parent allows it, scrolls
  with the body and is measured with it. A region is none of these.
- **A wrapper per surface** (`Drawer { Header { … } Body { … } }`): repeats
  `slot=` in a second file that can disagree with it, indents every existing
  view, and ties a component to one surface.
- **In `extension.kdl`, under `surface`**: the header would be away from the
  `ui.<id>` its tabs set, its templates and its lookups.

### D3. Default, filled, replaced, hidden

One rule per region, the same everywhere:

| Written | Drawn |
| --- | --- |
| nothing | the host's default |
| `title "text {field}"` | the text. Fixed ink (muted, `TextMuted`), cut at its end, cleaned as the manifest's title is. If a field it reads is missing, the manifest's title |
| `title { Tabs … }` | the control where the title stood, left edge on the title's |
| `title #false` | nothing |
| `trailing { … }` | the nodes, at the right end |

`title` takes a text or `Tabs` and no free nodes: a title with a colour or an
icon of its own would be a second heading style, and the design system has
one. `#false` on `trailing` is refused, its default being nothing. There is
no `header #false`: a header with nothing in it has no row, one way to say
one thing.

**The row is decided by the text of the view, never by its data.** A `when`
that removes every control leaves the row: a body that jumps one row as
answers arrive is worse than an empty end. The one exception is the host's:
while an extension is withheld or has nothing good to draw, the manifest's
title heads the surface whatever the view says, because the reason under it
needs a subject. While it waits for its first answer the row is as written,
with no control, as nothing in a waiting body answers either, and the
manifest's title stands where `title` holds `Tabs`.

Before and after, on the real drawer `plugins/workspace/extensions/gsd`
(an illustration, not part of this change):

```kdl
// before: the title row reads "GSD", and this is the body's first row
Row gap=1 {
    Text "{version}" strong=#true
    Text "{name}" role="secondary" truncate=#true grow=#true
    Text "{percent}%" role="secondary"
}

// after: one row fewer, the same facts
header {
    title "{version} {name}"
    trailing { Text "{percent}%" role="secondary" }
}
```

### D4. The types, and what makes the next surface additive

In `uze-contract`, a module `region.rs`:

```rust
pub enum Region { HeaderTitle, HeaderTrailing }

pub enum Fill { Hidden, Text(Binding), Nodes(Vec<Item>) }

pub struct RegionSpec {
    pub region: Region,
    pub slot: Slot,
    pub text: bool,
    pub hides: bool,
    pub nodes: &'static [NodeName],
}
pub const REGIONS: &[RegionSpec];
```

and `CompiledView.regions: BTreeMap<Region, Fill>` with `#[serde(default)]`.
The table is keyed by region *and* slot, so the view's header is a new line,
and a section's may hold less than a drawer's. The decoder, the binder, the
language server and the generated reference read `REGIONS`; a list of nodes
written anywhere else is the defect D11 tests for.

`compile_view` is handed the surfaces that name the file. A region is refused
unless **every** one of them has it. Accepting it where one has it and
ignoring it elsewhere, as `sticky` does, would change that other surface's
drawing the day it gains the region; a refusal can be relaxed without
changing anything drawn. For the same reason a header is refused where the
source is composed (`output "view"`) or resident: the answer replaces the
view, and what heads an answer is that later change's to decide.

`trailing` refuses `each`, `grow`, `min-width` and `sticky`: how many nodes
stand there and how they share the row are the host's. `Tab each=` stays, as
in a body. `when`, `unless`, `show` and `use` work; a template is walked at
the `use`. `primary` is refused: a surface has at most one accent button and
it belongs to the body's task.

### D5. Binding

The binder binds the header first and the body after, in one id space with
one set of acts. So with no new path: `ui.<id>` is shared, a hit is the same
`ViewHit::Node`, the inspector lists the header, and the first `Tabs` in
order, which the next and previous keys move, is the header's. Everything
that walks a view's items (`expansion`, declared ids, tab defaults,
skeletons, the icon check, `NODE_CAP`) walks the regions too; one iterator on
`CompiledView` gives both, so none can be forgotten.

`Content::Tree` gains the bound header. `SurfaceInfo` gains the rows it
takes, known without data by D3, because a fitted drawer asks for its view
once and must know the room it asks at.

### D6. Measure and draw

One function in `src/ui/extension_view/header.rs` draws a header and answers
the room under it; with no header it is today's `render_title`, cell for
cell. The drawer and `extension_test.rs` both call it; the view and the
overlay keep reaching it with the default.

The row: `TRAILING_PAD` at both ends, two cells at least between title and
trailing, one between trailing nodes, none of it the author's. Chips, badges
and buttons are the catalog's own drawing at one row, with the hover they
have. Nothing stands on the close mark, which is on the hairline above.

When the row is short, in this order, stopping as soon as it fits:

1. a text title is cut at its end, down to 12 cells;
2. quiet nodes (`Text`, `Badge`, `Icon`, `Pips`, `Kbd`, `Elapsed`,
   `Activity`) go whole, the last written first;
3. `Tabs` keep the chosen one and the neighbours that fit whole, filled to
   the right and then to the left;
4. a text title goes;
5. `Button` and `Toggle` go whole, the last written first;
6. the chosen tab is cut at its end.

Quiet nodes go before controls because they can be read elsewhere and a
control may be the one way to something. What leaves is still reachable: the
tabs by their keys, an action by its key and the action index, as in a body
today. A drawer on a side is never under 44 columns, so steps 3 to 6 are for a
top, bottom or fitted one on a small terminal and for long labels. `plugin check` and
`plugin test` note what a size drops, as the sibling's head does.

Alternatives: wrapping to a second row (loses nothing, but the height would
follow the width and the labels' length, and the row saved is the point); a
`…` menu of what did not fit (a popup the keyboard has no path to open).

### D7. With what is already there

- **Scroll and `sticky`**: the header is outside the scrolled room. `sticky`
  keeps the top of the body, and its `h*2 <= room` is measured on the room
  under the header. A header is for what identifies or switches the surface,
  one row; `sticky` is for a filter, a form or column names.
- **`size="fit"`**: the card's rows are its two edges, the header's row or
  none, and the body's.
- **Error banner**: over the foot of the body, in the room under the header.
- **Hairline**: unchanged; the header is inside it.
- **Hits**: the close mark and the resize edge first, then the header's
  nodes, then the body's, then the drawer. The header's empty cells are the
  drawer's: a click there gives it the keys and the wheel scrolls the body.
- **Height**: in a card with one inner row the header has it and the body
  has none, as the title does now.

### D8. What nobody overrides

| Part | Why |
| --- | --- |
| the close mark and Esc | a surface a person cannot leave holds the workspace |
| the hairline, its accent, the resize edge | the accent says who the keys go to; typing into the wrong place is the cost of hiding it |
| the scrollbar | it is the one sign of content below |
| the error banner, `needs review`, its `review` | the extension is not the one to say whether it may run |
| a question and whose it is | a consent is worth what its author's name is worth |
| the door's name, the action index, the Extensions screen, toasts | they are where a person decides to open something, so they use the manifest's title, which ships with the release and data cannot change |
| the host's keys in a footer | they are the host's promise, not content |
| ink of a title, paddings, minimum sizes | one look across plugins |

Nothing of the host's identity is written on the header row today, so a
title an author chooses can imitate no host statement there. That is also a
constraint on the host: a trust or review statement never goes on that row.

### D9. The operator's level

Precedence, when it exists: **operator over author over host**, except D8.

What a person has now: enabling per place, keys, theme with colour and
symbol overrides, an extension's declared `preferences` (`{pref.x}`, which
`when="pref.x"` already follows), the order of status rows, a folded
section, and a drawer's dragged size, lost when the workspace closes and
shared by all drawers. What is missing is arrangement: where a drawer stands
and how big it stays.

It is not in this change because it touches another model (an authored
configuration section, its screen, the layout record) and none of this one's
types: a region answers *what is in the surface*, arrangement answers *how
the surface stands*. The follow-up is the next change, and this is its
shape, so that it needs no rethinking:

- Change `extension-surface-arrangement`.
- Authored, in `config.toml`, one table per extension, edited from the
  Extensions screen too:

  ```toml
  [surfaces."workspace@uze/gsd"]
  phases.side = "right"     # left, right, top, bottom
  phases.float = false
  phases.header = false     # hides a header that holds no control
  ```

  An absent key is the author's choice, and an unknown surface or value is
  the default with a note in `uze doctor`.
- Remembered, not authored: the dragged width and rows per surface, as an
  additive field of `ClientLayout`. Dragging is an answer to a screen, not a
  setting a person would copy to another machine.

Argued out, and why:

- **Density**: the paddings in question are one cell. There is no smaller
  one, and a larger one is a theme-wide decision for the whole workspace.
- **Hiding any region or node**: a person would be editing a view they did
  not write, by ids its next release may rename. What is optional in an
  extension is the author's to offer as a preference, which exists.
- **Replacing a region's content**: that is a fork, and a linked marketplace
  is how one is made.

### D10. The order of the changes

1. The drawer's header: this change, one pull request.
2. `extension-surface-arrangement` (D9).
3. The header of a view, an overlay and a section: lines in `REGIONS`, the
   same function, the caption as a section's default.
4. `foot` on a drawer, a view and an overlay, beside the host's keys and
   notice, which keep their cells first.
5. Regions in a composed or resident answer: `{ "header": …, "view": … }`,
   validated by the same table.

### D11. Compatibility and proof

- No `header`, no difference: every `.snap` in the repository passes
  unwritten, and a drawer is compared cell for cell with one drawn by the
  title alone.
- An older UZE refuses a view with `header` as an unknown node, with its
  line, as it does any node it lacks. The reference says the version.
- `CompiledView` is regenerated per release, so there is no entry in
  `earlier/`.
- The table is the single source: a test walks `REGIONS` and compares it with
  what the check accepts, what completion offers and what the reference
  prints.

## Candidate ADRs

- An extension's surface is a body and host-owned regions: every later
  surface, and every author's file, depends on this syntax and on the line
  between what is the author's and what is the host's.

## Risks / Trade-offs

- [A header crowded with controls] → one row, compact nodes only, no
  `primary`, a fixed order of leaving, and the check's note of what left.
- [A `Button` takes no keyboard focus, in a body or a header] → not solved
  here; its action's `key` and the action index reach it, and the author
  Skill says to give a header's action a `key`.
- [Inactive chips have the backdrop's ground, which on a raised card reads
  as a well] → it is how `Tabs` look in a drawer's body now. Task 7.2 looks
  at it on the title row in both themes; a change would be to the chips
  everywhere, so a change of its own.
- [`extension-view-layout` is in flight and edits the same files] → this is
  implemented after it lands; its non-goal line is superseded there by the
  proposal here.

## Migration Plan

Additive. Reverting the pull request leaves views that write `header`
refused by the check, and nothing else.

## Open Questions

- Whether the shipped `gsd`, `focus` and `contributions` adopt a header, and
  with which title. It changes their snapshots and is a matter of taste to
  be judged on screen, after this lands.
- Whether `phases.header = false` is wanted by the operator once authors can
  hide a title themselves. It belongs to change 2.
