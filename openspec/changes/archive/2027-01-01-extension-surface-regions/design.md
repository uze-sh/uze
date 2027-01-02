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
section's caption, the chips of the built-in surfaces
(`lines.rs::render_modes`) and a popover whose segmented control stands for
its title. A drawer's is the one that holds nothing.

Constraints: an extension describes and the host draws; `uze-extensions`
depends on `uze-contract` alone; a view is static text a check reads whole;
a `CompiledView` is cached by release, so a field added to it migrates
nothing. A person on the keyboard never loses a path.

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
- Adopting a header in the shipped extensions: no `.snap` of theirs changes
  here. `gsd` alone may follow in a change of its own, judged on screen.

## Decisions

### D1. A surface is a body and regions; the word is region

React gives a component `children` and named props that take nodes. A view
file maps onto that as it stands: what is at its top level is `children`,
the body, and a region is the named prop. Slot is taken: `slot="drawer"`
says where a surface stands, in the manifest and in `uze_contract::Slot`, so
"the drawer slot's title slot" would be unreadable. In prose: a surface
*stands in* a slot and *has* regions.

The whole model, with the version each part arrives in (D10):

| Region | drawer | view | overlay | section | Default | Holds |
| --- | --- | --- | --- | --- | --- | --- |
| `header` / `leading` | later | later | later | never: the chevron there is the host's | nothing | compact nodes |
| `header` / `title` | this change | later | later | later, text only | the manifest's title | literal text, one `Tabs`, or `#false` |
| `header` / `trailing` | this change | later | later | later, in the caption's place, quiet nodes only | nothing; in a section, the caption | compact nodes |
| `foot` / `leading`, `trailing` | later | later, beside the host's keys | later, beside the host's keys | none | nothing | compact nodes |
| body | always | always | always | always | | any node |

A section's whole header folds it and drags it, so a target inside it would
take cells from that gesture: quiet nodes only, and no `#false`, since a
section with no header cannot be unfolded.

A status row, a band and a bar item have no regions in this model: they have
no head to fill, and a name on a band was removed at the operator's request.
A bar item that cannot be drawn is stood for by its door, which is the same
rule of a default and what replaces it, and may join the table later.

### D2. The author writes a directive in the view

```kdl
header {
    title "Milestone"
    trailing {
        Badge "{waiting} waiting" when="waiting"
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
| `title "text"` | the text. Fixed ink (`TextMuted`), cut at its end, cleaned as the manifest's title is |
| `title { Tabs … }` | the control where the title stood, its left edge on the title's |
| `title #false` | nothing |
| `trailing { … }` | the nodes, at the right end |

`title` takes no free nodes: a title with a colour or an icon of its own
would be a second heading style, and the design system has one. In this
version its text is literal: a reference in it is refused, which can be
relaxed without changing anything drawn (Open Questions).

Refused, each with what to write: `title` with nothing, `title ""`, a
`title` with both a text and a block, any property on `header`, `title` or
`trailing`, `trailing #false` (its default is nothing), an empty `trailing`,
and a second `Tabs` in the header, whose keys could reach only one. There is
no `header #false`: a header with nothing in it has no row, one way to say
one thing.

**The row is decided by the text of the view, never by its data.** A `when`
that removes every control leaves the row: a body that jumps one row as
answers arrive is worse than an empty end. Where the title is hidden too the
row itself may be empty, which the check warns about.

The header by the state of the surface:

| State | Header |
| --- | --- |
| waiting for the first answer | as written; literal `Tabs` draw and answer, since their state is the host's and not the data's; every other control is absent. `Tabs` with a `Tab each=` in the title's place give the manifest's title |
| bound | as written |
| needs review, does not apply here, or failed with nothing good to draw | the manifest's title and no control, whatever the view says: the reason under it needs a subject |
| a broken save | the last good header, banner under it |

An illustration on the real drawer `plugins/workspace/extensions/gsd`, not
part of this change:

```kdl
// before: the title row reads "GSD", and this is the body's first row
Row gap=1 {
    Text "{version}" strong=#true
    Text "{name}" role="secondary" truncate=#true grow=#true
    Text "{percent}%" role="secondary"
}

// after: one row fewer; "GSD" stays at the left
header {
    trailing {
        Text "{percent}%" role="secondary"
        Text "{version} {name}" role="secondary"
    }
}
```

### D4. The types, and what makes the next surface additive

In `uze-contract`, a module `region.rs`:

```rust
pub enum Region { HeaderTitle, HeaderTrailing }

pub enum Fill { Hidden, Text(String), Nodes(Vec<Item>) }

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
written anywhere else is the defect task 5.4 tests for. The painter's match
on a node is exhaustive, and a test draws every node the table allows, so one
it allows is never drawn as nothing. A `Region` also says the directive it is
written in, which the state key, the inspector and the editor read, so a
later `foot { trailing }` shares no name with the header's.

`compile_view` is handed the surfaces that name the file, and the manifest's
actions. A region is refused unless **every** one of those surfaces has it,
and what it may hold is what all of them take.
Accepting it where one has it and ignoring it elsewhere, as `sticky` does,
would change that other surface's drawing the day it gains the region; a
refusal can be relaxed without changing anything drawn. For the same reason
a header is refused where the source is composed (`output "view"`) or
resident: the answer replaces the view, and what heads an answer is that
later change's to decide.

What `trailing` holds, and what it refuses on it:

- **Quiet**: `Text`, `Badge`, `Icon`, `Pips`, `Elapsed`, `Activity`. They
  take `min-width`, up to the cap of D6, so a figure that changes does not
  move its neighbours. `Kbd` is out: a hint written by an author on the
  host's row would promise a key the host may have bound elsewhere.
- **Controls**: `Tabs` and `Button`.
- `Toggle` is out of this version: nothing on the keyboard flips one, in a
  body or here, so a toggle that left a narrow row would be unreachable.
- Refused: `each`, `grow` and `sticky` (how many nodes stand there and how
  they share the row are the host's), `truncate` and `marquee` (the host
  cuts, and nothing on this row slides), `primary` (a surface has at most
  one accent button, and it belongs to the body's task). `Tab each=` stays.
- `when`, `unless`, `show`, `show-any` and `use` work, and so do `{pref.x}`
  and `when="pref.x"`. A template is walked at the `use`.
- **A stateful node needs an `id`.** Without one a node keeps its state
  under where it sits, and a header's first is where the body's first is.
  The binder also prefixes that key by region (`#header.trailing.0`), so the
  two cannot meet even where the check was not run.
- **At most eight nodes**: the row is one line.
- **A `Button`'s action** is declared on the surface and has a `key` a
  drawer may answer: a function key, or a character with ctrl or alt (no
  symbol with both, which a console reports for AltGr), and none the
  workspace holds. What types or edits is the agent's, and the
  moves, Enter and Esc are the drawer's. One predicate in `uze-contract`
  says which, for the check, the workspace and a test that presses a key. `item` is refused:
  a key hands an action the row chosen in the surface, so a button handing
  it something else would do a second thing. A click on a header's button
  goes through the same call as the key.

### D5. Binding and the keyboard

The binder binds the header first and the body after, in one id space with
one set of acts. So with no new path: `ui.<id>` is shared, a hit is the same
`ViewHit::Node`, the inspector lists the header, and the first `Tabs` in
order, which the next and previous keys move, is the header's. A body's
`Tabs` under them therefore has no key, which the author Skill says.
Everything that walks a view's items (`expansion`, declared ids, tab
defaults, skeletons, the icon check, `NODE_CAP`) walks the regions too, by
one iterator on `CompiledView`. The place rule of `sticky` is the one walk
that stays on the body's items: a header is outside what scrolls.

`Content::Tree` gains the bound header. How many rows it takes depends on
the state (D3), so it is not in `SurfaceInfo`, which is captured once: the
`Extension` trait gains `header_rows(surface)`, which builds nothing.
`fitted()` asks it before the view, which is then asked once a frame at the
room it will be drawn in, and `CARD_CHROME_ROWS` becomes a function of it.
`SurfaceInfo.title` stays the manifest's, cleaned: no title an author writes
in a view has a way into a door, the index, a consent or a toast.

**A drawer that holds the keys is in front.** `declared_front` answers the
overlay, then the drawer holding the keys, then what stands in the pane. Its
surface's actions then resolve to their keys, stand in the action index, and
are pressed on the drawer's engine. Three things follow in the routing:

- a chord that resolves to one of its actions does not give the keys back,
  as `drawer_answers` already arranges for the moves; every other keystroke
  does, and a bare letter is never bound, so typing still reaches the agent;
- opening the index from a drawer keeps it in front until the index closes;
- with a view in the pane and a drawer holding the keys, the drawer's action
  answers, since its hairline is the one that is lit.

**No control, no key.** In a drawer an action answers, and is in the index,
only while a control for it is present in the view as bound: not one removed
by `when`, `unless` or `show`, and none while the surface waits, needs review,
does not apply or failed. One with no room on the row is present. A control
that hands over its own item (`Button item=`, a row's `action`) is one for the
key only while a row is chosen, since the key has nothing else to hand over.
**A chosen row is itself the control** of an action that acts on one (what it
does reads a `{field}`, or it is a `call` or a `run`, which are handed the
row) and that no node of the view names: a plain `List` with a keyed `copy`
needs no button. One the view does name is its control's to offer, so a
button hidden by `when` still takes its key along. A `Form` is no control for
a key, which has none of its fields; the form is sent through itself.
The engine answers it, and refuses a press that fails it, so the keyboard,
the index and a test cannot disagree.

This reaches every drawer, `focus` among them, whose `ctrl-s` and `ctrl-x`
were declared and answered nothing.

### D6. Measure and draw

One function in `src/ui/extension_view/header.rs` draws a header, answers
the room under it and the nodes it left out; with no header it is today's
`render_title`, cell for cell. The drawer and `extension_test.rs` both call
it; the view and the overlay keep reaching it with the default.

The row: `TRAILING_PAD` at both ends, two cells at least between title and
trailing, one between trailing nodes, none of it the author's. Nothing
stands on the close mark, which is on the hairline above.

**The layout is made from the rest state.** Which nodes stand, where each
starts and how wide it is are computed without the hover, without any slide,
and with a clock in cells that are its own: `Elapsed` takes the six of
`99d23h`, or seven counting down to `until` (`9:59:59`), right-aligned in
them, and a time past those cells is said by its coarser form, hours and
minutes, then days, rather than by growing. `Activity` takes its wider
symbol. Everything is measured in cells, never characters. Hits are those
rects, and hover only changes ink inside one. What a header animates is
OR-ed into what the drawer answers, so a clock ticks over a still body.

**`Tabs` in a header are the design system's segmented control**
(`widget::segmented`): the chosen one in the accent, the rest muted, parted
by the hint separator, no ground. A body's `Tabs` keep their chips. The
chips read by their ground, and the raised card's ground is the chosen
chip's own, so on this row the chosen one would be the one without a mark;
and a segmented control already stands for a title in a popover. Its leading
space is the row's inset, so its first letter is under the title's.
`segmented` counts characters today and has to count cells.

What a row costs is bounded by the row: a label is read as far as it could be
drawn, tabs are measured outward from the chosen one until the room is spent,
and a node wider than the row is not laid out.

When the row is short, in this order, stopping as soon as it fits. Before
it, a `Text` or a `Badge` longer than 24 cells is cut there at its end.

1. a text title is cut at its end, down to 12 cells;
2. quiet nodes go whole, the last written first;
3. `Tabs` keep the chosen one and the neighbours that fit whole, filled to
   the right and then to the left, and say how many left in a faint `+N`,
   which is no target and is drawn only in cells no tab could use;
4. a text title goes;
5. a `Button` goes whole, the last written first;
6. the chosen tab is cut at its end.

What a node too wide gave up is not left blank: **what still fits comes
back**, in the reverse of the order things leave. So the order is a rank
(chosen tab, buttons, title down to 12 cells, the other tabs and then the
`+N` that counts the rest, quiet nodes, the rest of the title), and each
takes its room if what ranks over it leaves that. A row one column narrower never ranks
higher: reading what stands in that order, the first difference is something
lost. Something lower may therefore return, and only where something over it
has just left.

Quiet nodes go before controls because they can be read elsewhere and a
control may be the one way to something. What leaves is still reachable: the
tabs by their keys, an action by its key and the index (D4, D5). A drawer on
a side is never under 44 columns, so steps 3 to 6 are for a top, bottom or
fitted one on a small terminal and for long labels. `plugin check`
notes what a size drops. The binder cannot know it, having no
width: the header's answer of what it left out is laid over the trace, and
"no room" becomes one more reason the inspector and
`expect-absent … because="no room"` can give.

**One rule for which tabs stand.** Step 3 is one function, and
`Painter::tabs` uses it too, `+N` included. Today a body draws the first
tabs that fit, so the chosen one may be nowhere. No snapshot in the
repository holds tabs that overflow (the one view with `Tabs`, `gsd-band`'s
board, is drawn at 112 columns), and the test that draws them overflowing
has the first chosen and no cell for `+N`, so neither changes. Task 4.6
proves it. Should a snapshot change after all, the body keeps its rule, this
paragraph says the two diverge, and `extension-tabs-overflow` is the named
follow-up that unites them.

Alternatives: wrapping to a second row (loses nothing, but the height would
follow the width and the labels' length, and the row saved is the point); a
`…` menu of what did not fit (a popup the keyboard has no path to open).

### D7. With what is already there

- **Scroll and `sticky`**: the header is outside the scrolled room. `sticky`
  keeps the top of the body, and its `h*2 <= room` is measured on the room
  under the header. A header is for what identifies or switches the surface,
  one row; `sticky` is for a filter, a form or column names.
- **`size="fit"`**: the card's rows are its two edges, the header's row or
  none, and the body's. It changes by one row when a surface that hides its
  title is allowed, which is a gesture of the operator's.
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
| the error banner | a fault is the host's to say |
| the withheld row: `needs review` and its `review` | the extension is not the one to say whether it may run |
| a question, its scrim, a `confirm=` dialog and whose it is | a consent is worth what its author's name is worth |
| the inspector | it explains the extension, so it cannot be told by it |
| the door's name, the action index, the Extensions screen, toasts | they are where a person decides to open something, so they use the manifest's title, which ships with the release and data cannot change |
| the host's keys in a footer | they are the host's promise, not content |
| ink of a title, paddings, minimum sizes | one look across plugins |

Nothing of the host's identity is written on the header row today, so a
title an author chooses can imitate no host statement there. That is also a
constraint on the host: a trust or review statement never goes on that row.

### D9. Two chains, and the operator's

Customising is two questions, each with its own order:

- **What is in the surface** (regions): *author over host*, except D8.
- **How the surface stands** (side, floating, size): *operator over the
  manifest*.

The operator's lever over the first exists: an extension's declared
`preferences`. An author writes `when="pref.totals"` on a header's badge and
the person decides, by a name the author keeps. This change proves it works
in a region and documents it as the way.

The second chain is the next change, scheduled right after this one:
`extension-surface-arrangement`. It touches another model (authored
configuration, its screen, the layout record) and none of these types:

- authored in `config.toml`, one table per extension, edited from the
  Extensions screen too; an absent key is the manifest's choice:

  ```toml
  [surfaces."workspace@uze/gsd"]
  phases.side = "right"     # left, right, top, bottom
  phases.float = false
  ```

- remembered, not authored: each drawer's dragged width and rows, kept when
  it closes and across a restart, as an additive field of `ClientLayout`.
  The design system already asks that widths survive both; a drawer's are
  kept for the run and shared by all drawers.

Argued out, and why:

- **An operator's `header = false`**: it would hide a control the surface
  may need, and where the header is only a title the gain is one row that
  its author can give.
- **Overriding a region in configuration**: a region's name is the host's
  and stable, so nothing would break; what is missing is a reason. What to
  put there instead is content, and what to leave out is a preference.
- **Hiding a node**: its author's next release may rename or move it, and
  the setting would then hide something else or nothing.
- **Density**: the paddings in question are one cell. There is no smaller
  one, and a larger one is a theme-wide decision for the whole workspace.
- **Replacing a surface's content**: that is a fork, and a linked
  marketplace is how one is made.

### D10. The order of the changes

1. The drawer's header: this change, one pull request.
2. `extension-surface-arrangement` (D9).
3. The header of a view, an overlay and a section: lines in `REGIONS`, the
   same function. The section's caption becomes its `trailing` default, and
   the heading rows that use `lines.rs::render_modes` move onto the header's
   drawing, so their chips become the segmented control; those snapshots
   change there, on purpose. The built-in board's menu row stays on
   `render_modes`: it is a row of its own, not a heading.
4. `foot` on a drawer, a view and an overlay, beside the host's keys and
   notice, which keep their cells first.
5. Regions in a composed or resident answer: `{ "header": …, "view": … }`,
   validated by the same table.

### D11. Compatibility and proof

- No `header`, no difference but for tabs that overflow (D6) and a focused
  drawer's declared keys (D5): every `.snap` in the repository passes
  unwritten, and the head is compared cell for cell with today's title.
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
- [A focused drawer takes chords such as `ctrl-x` from the agent] → only
  those whose control it shows, only while its hairline is lit, and typing
  puts it out.
- [A suggested key already in use is left unbound] → the index still lists
  the action, which is why both paths are built here.
- [A `Button` takes no keyboard focus, in a body or a header] → not solved
  here; its key and the index reach it.
- [`extension-view-layout` is in flight and edits the same files] → this is
  implemented after it lands, and task 6.3 corrects its superseded line.

## Migration Plan

Additive. Reverting the pull request leaves views that write `header`
refused by the check, and nothing else.

## Open Questions

- For the owner: may a title read data (`title "GSD {version}"`)? Refused in
  this version, not rejected. It would make the name over a surface change
  by itself, which is useful for a version and wrong for a name. Allowing it
  later changes nothing drawn; a missing field would fall back to the
  manifest's title.
