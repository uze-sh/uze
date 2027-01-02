## Why

An author who built three real drawers (#431, "Views") could not keep a
drawer's tabs in sight over a long list, separate two list items without
putting the separator inside the hover, click a table's row, or tell from
the check which icons exist. Each has a workaround that draws worse than
the host would, and the four touch the same nodes and the same drawing
walk, so they are settled together.

## What Changes

- `sticky=#true` on the nodes that open a view keeps them in sight while
  the rest scrolls. It is one property, and a view still has one scroll:
  the wheel, the page keys, the scrollbar and "bring the chosen row into
  sight" act on what is under the head. On a surface too short for both,
  nothing is kept and the view scrolls as one block, as today.
- `List` takes `gap`: blank rows between items, never part of an item's
  hover, selection or click.
- A pointed or chosen item is one block: its ground covers every row of
  it, blank and short ones included, from edge to edge, and stops where
  the gap starts.
- `Table` takes `action` and `id`. A table naming either has rows to
  choose, by the mechanism a `List` already has: click, arrows, Enter,
  `confirm=` and `ui.<id>`. A table naming neither stays as it is.
- Icon names: an extension's `comment` gets a glyph in the Unicode and
  ASCII sets; every name of the list is proved to draw in every set; a name
  nobody declares is refused with the names it is close to, also where a
  lookup table gives it; and the generated reference, with the icon list,
  ships beside the author Skill's own page.

No existing view changes how it is drawn, but for `Icon "comment"`, which
drew nothing in two glyph sets. UZE's own review count stays as it is: it
takes a symbol of its own, still blank in those sets. Nothing persisted, no
protocol version and no manifest grammar changes.

Not in this change: controls in a drawer's title or a way to hide it
(decided against), a second scrolling region inside a view, headings that
stick midway down a list, a table's column headings staying in sight,
`gap` or `filter` on `Table`, opening a URL, hyperlinks, MCP and the
workspace bar.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `extension-icons`: how an unknown name is refused, that every listed icon
  draws, and that the list ships with the author Skill. The capability is
  created by the change `extension-icons`, not archived yet: archive this
  one after it.
- `extension-views`: a view's sticky head, `gap` between list items, an
  item's ground, and a table's rows to choose.

## Impact

- `crates/uze-contract`: `catalog.rs` (`sticky`, `List gap`, `Table id`
  and `action`, their docs), `docs.rs` (a second place the reference is
  written to).
- `crates/uze-core/src/capability/extension`: where `sticky` may stand,
  the names an icon is close to, and the lookup tables an icon reads,
  judged only when `plugin check` or the language server compiles.
- `crates/uze-extensions`: `view.rs` (`Node`, `NodeKind::List`,
  `NodeKind::Table`), `declared/{bind,compose,trace,fixture_check}.rs`.
- `src/ui/extension_view/tree.rs`: two windows on one layout, the gap and
  a choosable table. `src/ui/extension_test.rs` needs no new step, and
  notes a head a test's size does not keep.
- `crates/uze-theme`: `icon.comment` in `dark.json` and `ascii.json`, a
  `review.comments` symbol for UZE's own count, which takes over the blank
  exception in `load.rs`, and the generated `theme.schema.json`.
- `docs/extensions/`, the author Skill's references, the web page on
  extensions and the design-system skill.
- No new dependency, and no component or relationship changes, so no
  diagram does.
