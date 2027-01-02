## Context

See proposal.md for the motivation. What the code does today:

- A view is one tree drawn by two walks over the same rules, `height` and
  `Painter::node` (`src/ui/extension_view/tree.rs`). `Painter` counts rows
  from the top of the tree and draws the ones inside its window (`area`,
  `scroll`, `rows`); hits, grounds and borders are clipped by the same
  question.
- The scroll of a surface is one number, the engine's
  (`DeclaredExtension::scroll`). The host reports each frame's rows through
  `Extension::measured` as `ContentRows { first, visible, total,
  chosen_hidden }`; the wheel, the page keys (`visible - 1`), a drag and the
  far end (`total - visible`) are all derived from it (#436).
- `sight` names the list the keys act on. `chosen_row` finds the rows its
  chosen item takes, and `nearest_showing` the least scroll that shows them.
- `Painter::list` already grounds all the rows of an item and keeps it lit
  while the pointer is on a control it holds (#436, after the release the
  report was written on). It packs the items: two neighbours, one chosen
  and one pointed, touch, and a multi-line item has no visible end.
- `Table` is drawn by `Painter::table` with no target. The binder already
  collects the item of each row (`Builder::rows`) and throws it away.
- `Icon` with a literal name that is neither the host's nor the manifest's
  is already refused (`icons_are_named`), with no suggestion. `Icon
  "{table:field}"` is not looked at, though every value of a lookup table
  is a literal of the view. A name that arrives as data draws nothing and
  is said nowhere.
- `icon.comment` is blank in the Unicode and ASCII sets on purpose: the
  design system records it as the one exception, for UZE's own review
  count. The extension vocabulary lists it, so an author gets a clean check
  and an empty cell. `merge` exists; `git-merge` never did.
- `docs/extensions/reference.md` is generated and holds the icon list. The
  author Skill points to it by that path, which only UZE's repository has.

## Goals / Non-Goals

**Goals:**

- One property for the head, one scroll per surface, and no new concept in
  the engine's keys, wheel and scrollbar.
- One mechanism for rows to choose, whichever node draws them.
- A view that names none of the new properties draws the same cells.

**Non-Goals:**

- Two scrolling regions in one view, nested scrolling, or a list with a
  height of its own.
- Section headings that take turns sticking, and a table's column headings
  staying in sight. The second is worth its own request: it needs a pinned
  part in the middle of the tree.
- `gap` and `filter` on `Table`, `padding-y` on `Stack` (a `Box` has it).
- Controls in the drawer's title and `header=#false`: decided against here.
  Superseded by `extension-surface-regions`, which gives a drawer's header
  a `title` and a `trailing` region.

## Decisions

### D1 — `sticky=#true` on what opens the view, and nothing else scrolls apart

```kdl
Stack gap=1 {
    Tabs id="tab" sticky=#true {
        Tab "open" value="open"
        Tab "merged" value="merged"
    }
    List id="mrs" each="mrs" gap=1 action="open" { use "mr" }
}
```

The head is the leading run of drawn children of the root carrying
`sticky`, plus the root `Stack`'s gap after them. It is a common property
because a head is a `Tabs`, a `Row` or a `Stack` alike.

Its height `h` is defined once: the row at which `Painter::stacked` lays
the first drawn child of the root without `sticky`. It is 0 when the root
is not a `Stack` or every drawn child of it is sticky, and a `sticky`
anywhere but in that leading run is ignored when drawing, never an error.

Rejected: **a `Header` node**, a container that means something in one
place, wrapping what is already one node, with a catalog entry, a schema
definition and a doc for it. **A list that scrolls on its own under
`grow=#true`**: `grow` shares a row's width today, a second scroll needs a
focus of its own for the page keys, two bars in one drawer, and a rule for
the wheel over each; and every existing `List grow=#true` would change.
**CSS's sticky anywhere**: heads that push each other, a chosen row hidden
behind whichever is on top, and a check that can refuse nothing.

### D2 — Two windows on one layout, not two trees

The tree is laid out once, as today. With a head of `h` rows kept, the
frame paints the root twice: once into the rows under the head from row
`scroll + h`, once into the head's rows from row 0. No child is moved or
rebuilt, so ids, the gauges' shared label column, gaps and hits are the
ones of the whole tree, and clipping is what `Painter` already does. The
head's hits and the body's never overlap, since each is cut to its window.

`ContentRows` is reported for the window that scrolls: `visible = room - h`,
`total = height - h`, `first = scroll`. `total - visible` is `height -
room` with or without a head, so the engine's number means the same in
both, and a page is the rows under the head less one. 
What one frame answers with is merged from the two paints, field by field:

| Answer | With a head kept |
|---|---|
| `at_end` | the body's |
| `animates` | the body's, whose walk passes over the head's nodes |
| `chosen_hidden` | the body's, and false when the chosen row starts in the head |
| `bar` | `Scrollbar::measure(rows beside the body window, room - h, total - h)` |

so the handle and a drag are honest about what moves.

`chosen_row` answers in rows of the whole tree. A row that starts in the head
is in sight, also one a box of a fixed height lets run on under it: it neither
scrolls the view nor counts as hidden. Otherwise `h` is taken off before `nearest_showing`, with the
window's rows as the room. That is what keeps an arrow going up from
landing a row behind the head.

Rejected: splitting the tree in two in the binder. `size="fit"`, the fold,
the trace and the gauges' columns would each have to put it back together.

### D3 — The head gives way whole

The head is kept while `h * 2 <= room` and `room - h >= 3`. Otherwise
nothing is, and the frame is today's. Two rows of head keep three rows of
list from five rows of content up.

Two things take a kept head past the threshold, and they end differently.

- **The room shrinks.** Because `total - visible` does not move, the same
  scroll shows the same last row on both sides: dragging a drawer shorter
  covers or uncovers the rows at its top and nothing jumps.
- **The head itself grows**: a tab of it shows a second row of filters, an
  answer brings a longer notice. At the same scroll, the control just
  pressed would leave the screen with the head. So the view goes to its
  top, where the whole head is, and scrolls as one block from there.

The host reports the head's rows and whether they were kept in
`ContentRows`; `measured` compares them with the frame before, and only a
head that was kept, is not any more and is taller than it was sends the
view to the top. It is the one line of the engine a head costs.

A test of the author's that draws a view whose head is not kept says so in
`plugin check`: "head of 6 rows not kept at 46x8 (kept while ≤ half of 8
rows and ≥ 3 left)". It is a note, never a failure: giving way is the
right answer at that size, and the author may have meant to test it.

Rejected: cutting the head to what fits (half a row of tabs, or a filter
nobody can reach, since the head does not scroll); a threshold the author
sets (they do not know the operator's terminal).

### D4 — `sticky` is checked by place, once, in the contract

The rule is a function over a `CompiledView` in `uze-contract`, answering
each misplaced node by its path, span and reason: `view.rs` says it with a
line and column, `compose.rs` with the node's path in the answer. A node
may carry it at the top of the view, or directly inside the one top-level
`Stack` when that `Stack` is the whole view and has no `each`: the two
shapes `Builder::root` turns into the root's children. Every sibling
before it must carry it too, a sibling that does not must follow it, and a
`use` counts as one that does not. A node repeated by `each` may not carry
it, since its height would be the data's: the check says to wrap them in one
`Row sticky=#true`. A `List` and a `Table` are one node whose rows `each`
repeats, so they may. It is written as a literal, since where
a view scrolls must not depend on data; `when` and `show` on a sticky node
work, and a head whose nodes are all absent is no head.

In a slot that never scrolls it is accepted and does nothing, because one
component may be drawn by a drawer and a section. Those slots are drawn
from row 0, where a head already stands.

`sticky` joins `COMPOSED_PROPS`, so a resident's or a program's answer may
keep a head. An answer that misplaces it is refused whole, as one with any
other mistake is.

### D5 — `gap` is between items and belongs to none

```kdl
List each="mrs" gap=1 { … }
```

`NodeKind::List` gains `gap`. `height` adds `gap * (n - 1)`; `list` steps
over it. No ground is painted there and no hit registered, so a click falls
to what is behind (a drawer's body: it takes the keys, as any click in it
does). The chosen item's rows exclude it, so bringing an item into sight
never spends a row on air, and the keys go from item to item since they
count items, not rows. The fold of a section counts gaps as rows, and its
mark stands where the gap would start, not under a blank row. The paint
stops at the first item past the window, so a list pays for what it shows
and not for `gap=65535` times its items. A list
has no separators of its own; a `Rule` inside an item is the item's, on its
ground, and with a gap it stands on the item's last row.

Rejected: giving half of the gap to each neighbour, so that no cell is dead.
The gap exists to end the block; painted, it is the `Text ""` workaround
again. Rejected: `padding-y` on items, for the same reason.

### D6 — The ground is one rectangle, and stays under what paints its own

The rule of D5 gives a multi-line item its end; its extent is already the
rectangle `Painter::list` fills. What this change adds is the proof, drawn
through the client: a blank row of the item's own `gap`, a line shorter
than its neighbours, a cut line that would slide, an item cut by either
edge and by the head. A `Box ground=` inside an item covers the item's
ground where it stands. It stays covered: its hue is data and its ink was
picked to read on it, so lifting either would lie or fade. The inset a
list keeps at both sides shows the item's ground along the whole height of
the card.

Rejected: tinting the box toward the hover ground. Two heats of a heat map
would become each other under the pointer.

### D7 — A table's rows are a list's rows

```kdl
Table "Branch" "State" id="runs" each="runs" action="open" {
    Row { Text "{branch}" truncate=#true; Badge "{state}" role="{tone:state}" }
}
```

Naming `action` or `id` is what makes a `Table` choosable. The binder then
registers the act a `List` registers (key, rows, chosen, action, items),
which is what `perform`, `list_of_the_keys`, `selected_item`, Enter, the
re-layout guard, `confirm=` and `key=` read: none of them learns about
tables, and the act is renamed for what it is, rows to choose. The host
draws the state, the ground and the target of a row through the one helper
`list` and `table` share. An overlay opens with row 0 of every list
selected, and so of every table that chooses; anywhere else nothing is
until a row is chosen.

`confirm=` is inherited as `ask_first` does it today and nothing about it
changes. What `ask_first` does when the action belongs to a surface whose
view is already open is a defect of its own, not fixed here, so the promise
is made for a `view` and for a drawer whose view is closed.

The arrows never cross from one chooser to another: at the last row of a
list they stay there, whatever stands under it. Choosing a row with the
pointer is what moves the keys to another `List` or `Table`.

A choosable table is inset as a list is, headings with it, through
`list_inner` in the three places a table is measured or drawn (`natural`,
`height`, `table`), so its text does not touch the edge of the ground and
its columns still stand under their headings. The gaps between columns are the row's: ground and target. A
control in a cell answers before the row, as in a list.

An inert `Table` registers nothing. Otherwise a table drawn above a list
would become "the first list" and take its keys, in extensions nobody
touched.

Where the reference says "that surface's first `List`" it now says the
first `List` or `Table` that chooses, which is what `key=` takes.

Rejected: an `action` on `Row`. It would be a second way to be clicked,
with no selection, no key and no item of its own. Rejected: making every
table choosable, for the reason above.

### D8 — One list of icons, held by a test to the glyphs

`uze_contract::icons::ICONS` stays the list: the check, the binder, the
language server and the generated reference read it already. The glyphs stay
symbols of the theme, so an operator's theme may redraw one. What was
missing is that nothing held the two together: a test in the root crate,
which sees both leaves, walks `ICONS` and the `icon.*` symbols in both
directions and draws each in every set the host ships.

`icon.comment` becomes `◆` in the Unicode set, the mark the host already
stands where comments are (`view::COMMENT_MARK`), in the one block every
default terminal font carries at one size. In the ASCII set it is `"`. That
set maps the mark nowhere today: the review's gutter draws `◆` itself, and a
theme's ASCII set may hold only ASCII; `"` is one cell and is no other
icon's.

UZE's own review count (`1 draft`) stays exactly as it is, mark in a Nerd
Font and words alone elsewhere, which is the operator's exception. It was
drawn with `icon.comment`, a name that meant two things, so it takes a
symbol of its own: `Symbol::ReviewComments`, `review.comments`, with
`icon.comment`'s glyph in the Nerd set and blank in the others. The
exception in `load.rs` and in the design-system skill names it instead.
`IconGlyph::Own` carries a host symbol by its whole name; the binder never
makes one, so no extension can reach it.

Rejected: dropping `comment` from the list (decided). Rejected: generating
the symbols from `ICONS`, or a dependency between the two leaves, to replace
one test. Rejected: giving the review count the mark too: the operator asked
for words there.

### D9 — The check is strict, the workspace forgives

- A literal in `Icon` is refused by every compile, as today. No name that
  passed starts to fail there.
- A lookup table an `Icon` reads (`{table:field}`, `{table::key}`) is new
  to the check. It is judged in the decoder, the one place that still has
  the KDL spans of an entry, once the file is read and every `Icon` is
  known. `compile_view` takes how strict to be, and only `uze agent plugin
  check` and the language server ask for this; loading an installed
  extension does not. For `{table:field}` every entry of every table of that
  name is judged, one per locale included, and each `default=`; for
  `{table::key}` that key's entry in each of them, and the `default=` of one
  without it. An extension already on a machine compiles,
  loads and draws as it did; its author hears of the name at the next check.
  The check already asks more than loading does (tests, fixtures), so what
  passes it still installs.
- A name in data is looked at where it is bound: it draws nothing, the
  trace keeps `UnknownIcon` with the name, the inspector says it, and the
  check warns when a fixture is what gave it, as it does for a field a
  fixture lacks.

A suggestion is, in order: the nearest spelling (`nearest`, the one every
other name uses), then up to three names sharing a word split at `-`, a name
that is that whole word first; then, with neither, where the list is. The
manifest's own icons are among the candidates. A name longer than the
longest candidate by more than two is compared with none, and nothing is
suggested while binding, which happens on every answer.

No `earlier.rs` entry is involved. The `earlier-releases` rule covers what
an earlier UZE left on a machine and support that can be retired with a
floor. The files here are a third party's, nothing is rewritten, and drawing
nothing for an unknown name is the permanent rule for data. The compile
cache is keyed by the release, and a refusal is never cached.

Rejected: refusing the table on load too. An update of UZE would take a
drawer that works off the operator's screen over one missing mark, and the
person who sees it is not the one who can fix it. Rejected: aliases
(`git-merge` for `merge`): a second name for an idea, forever.

### D10 — The reference is written twice from one generator

`make extension-docs` writes the same bytes to `docs/extensions/reference.md`
and to `plugins/uze/skills/author/references/reference.md`, and
`generated_docs.rs` fails when either drifts. `extension.md` links its
sibling.

Rejected: moving the file into the Skill (the web page links the one under
`docs/`), and copying only the icons, since the same author would next miss
a property table.

### D11 — Compatibility

Every property is new and off by default, the three shapes that change
(`Node`, `NodeKind::List`, `NodeKind::Table`) live in memory only, and the
snapshots of the extensions in this repository are the proof: none is
written again, and the implementation says so if one has to be.

A UZE older than this refuses an extension that uses a new property, naming
it, and installs the rest of the plugin: what the catalog's earlier growth
did, with no new protocol number.

## Risks / Trade-offs

- [Painting the root twice when a head is kept] → A frame measures the tree
  once, for its total, and hands that to both paints; `stacked`, `list` and
  `table` stop at the first child past the window, and a stack measures a
  child only to place the next. So a head costs its own rows, counted in
  nodes measured rather than in time. What is left is the one measure of the
  whole tree, which every frame paid before this change too: a view of
  `NODE_CAP` texts that each wrap to a dozen lines takes some 16 ms of a
  release build with or without a head. Wrapping was that dear before, and
  this change does not make it cheap. The once holds for content in a
  `Stack`, a `List` or a `Table`: a `Box` and a `Grid` still measure what
  they hold again at each level, past the window too, and bringing the
  chosen row into sight measures the tree once more. Both were so before
  this change and are left to their own.
- [A sticky head taller than half the drawer looks as if `sticky` were
  ignored] → The reference says when a head is kept, and `plugin check`
  notes each test whose size does not keep it.
- [Inset on a table that gains an `action` narrows its columns by two
  cells] → It is the author's edit, and what makes the row read as one of a
  list.
- [A theme of the operator's that redraws `icon.comment` no longer redraws
  the review count] → The count has a name of its own, which a theme may
  give a glyph.
- [A lookup table read both by an `Icon` and by a `Text`] → Its entries are
  held to icon names, since the `Icon` would draw nothing for the others.

## Open Questions

None.
