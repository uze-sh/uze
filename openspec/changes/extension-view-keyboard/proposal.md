## Why

In a declared view a `Button` and a `Toggle` answered only a click: focus
stopped at `Select`, `Field` and `Form` alone, and moved only forward, ←
included. A question an action asks from a drawer was lost when the
extension's view was already open. Building the component catalog showed
all three.

## What Changes

- Focus stops at every `Button`, `Toggle`, `Select`, `Field` and `Form`, in
  the order drawn, a repeated one once per row. Enter or Space does what a
  click does. What has focus is drawn so, and brought into sight.
- ← and Shift+Tab go back. With no `Tabs` in the view, Tab and Shift+Tab
  move focus, which gives a drawer's controls a way from the keyboard with
  no key taken from the agent.
- The view's hint bar names the keys of its controls.
- A question is asked in the view that is already open, wherever the action
  was triggered.
- A `Field` of an overlay or a drawer takes what is typed. It was drawn with
  its caret and no letter reached it.
- While a field is typed into, the hint bar says what Esc does there, and a
  drawer, which has none, draws its edge heavy.
- A paste goes wherever a letter would.
- Focus and typing last while what they are on is drawn, and end for good
  with it. What was typed for a field that went is for nothing else until the
  person shows they saw it go.
- What stands in front of a surface, a card of the space's included, takes
  every key and press before it.

A view with no controls keeps every cell and key it had. Nothing persisted,
no protocol version and no manifest grammar changes.

Not in this change: focus on a `Cells` region, on a second `Tabs` or on a
second list of a view, which stay a pointer's.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `extension-views`: how a view's controls answer the keyboard, and where a
  question is asked.

## Impact

- `crates/uze-extensions`: `view.rs` (`Command::FocusPrevious`, `focused` on
  `Button` and `Toggle`, `Sight`), `declared/{bind,input,action}.rs`; Code,
  Review and Spec answer the new command.
- `crates/uze-keys`: Space on a declared surface, Shift+Tab while typing.
- `src/ui/extension_view/{tree,footer}.rs`, `src/ui/widget/{drawer,surface,form}.rs`.
- `src/ui/orchestrator/{front,cut_short}.rs`, which say what is in front and
  what is for nothing, and `declared.rs`, `declared/` and `session/`, which
  ask them.
- The component catalog, the author Skill's reference and a journey.
