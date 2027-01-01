## Why

The host heads a plugin's drawer with one row, its title, and nothing else
may stand there: an author with three tabs pays a second row for them, in a
drawer that may be ten rows tall (#431). The same is true of every surface:
what the host draws around an extension's content is fixed, and each request
to change it would become one more property on one surface. What is missing
is the system: which parts a surface is made of, which of them an author may
fill, and which are the host's whatever anyone writes.

## What Changes

- Every surface kind gets a written **anatomy** and one model over it: a
  surface is a body and a closed set of named **regions**, each drawn with
  the host's default until the author fills, replaces or hides it. The word
  is region because `slot=` already says where a surface stands.
- One table in the contract says, per surface kind, which regions it has,
  what each may hold and whether it may be hidden. The check, the binder,
  the editor and the reference read that table, so a surface adopts a region
  by gaining a row in it, never by a new syntax.
- A view gains one directive, `header { … }`, beside `template` and
  `lookup`. What stands outside it is the body, as today.
- This change puts the model to its first use, the **drawer's header**:
  - `trailing { … }` holds compact nodes at the title's right: `Tabs`,
    `Button`, `Text`, `Badge`, `Icon`, `Pips`, `Elapsed`, `Activity`;
  - `title "Milestone"` replaces the title's text, `title { Tabs … }` puts a
    segmented control where the title stood, and `title #false` takes it
    away, giving the row back when nothing else is on it.
- When the row is too narrow, things leave it in a fixed order, whole, with
  the chosen tab last.
- A drawer that holds the keys offers its surface's own actions to their
  keys and to the action index, which today only a view and an overlay do.
  It is what keeps a button that did not fit within reach.
- A body's `Tabs` that do not all fit keep the chosen one in sight, by the
  same rule as a header's. Today the first ones are drawn, and the chosen
  one may not be among them.

An extension that writes no `header` draws as it does now, but for those
overflowing tabs.

Not in this change, and placed in order in the design: the operator's
arrangement of a drawer (the change after this one), the header of a view,
an overlay and a section, a foot, and regions filled by a composed or
resident answer. Density and hiding arbitrary parts of somebody else's
surface are argued out.

This supersedes one line of `extension-view-layout`: its non-goal "controls
in the drawer's title and `header=#false`: decided against". Its `sticky`
stands, and covers what a header does not: the top of the body.

## Capabilities

### New Capabilities

- `extension-surface-regions`: the named regions of an extension's surface,
  what an author may put in each, what stays the host's, and what gives way
  when there is no room.

### Modified Capabilities

- `extension-views`: "Surfaces occupy a view, a sidebar section or a drawer"
  still promises an attribution strip on every view and drawer. The host
  stopped drawing one; the requirement now says what heads a surface.

## Impact

- `crates/uze-contract`: the region table and types (`region.rs`), one
  additive field on `CompiledView`, the generated reference and schemas.
- `crates/uze-core/src/capability/extension/`: the `header` directive and
  its refusals, with line, column and what to write.
- `crates/uze-extensions/src/declared/`: a header bound in the view's own id
  space, before its body, and how many rows it takes as the surface stands.
- `src/ui/extension_view/`: one function that draws and measures a header,
  used by the drawer and by the author's harness.
- `src/ui/orchestrator/`: a focused drawer's actions.
- `src/cli/lsp/`: completion, hover and diagnostics inside `header`.
- The author Skill, `web/content/docs/workspace/extensions.mdx`, the
  design-system skill and `docs/architecture/invariants.md`.
- No new dependency, no persisted record, no change to the relations in
  `docs/architecture/*.mmd`.
