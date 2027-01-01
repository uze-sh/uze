## Why

- **INPUT-1**: the workspace client kept the order it draws its layers in apart
  from the order it offers them keys and presses in, which breaks the property
  that a person answers only what they are looking at. For the question that
  lets a project's commands run, that property is the consent.

The property this change establishes: what is drawn on top is what answers, and
nothing under it does.

## What Changes

- The client's layers are one ordered list. A frame is drawn by it, and the last
  layer standing is the one a key, a paste and the pointer are for.
- A question under another waits for it and answers nothing meanwhile.
- While a question stands nothing else opens: not the action index, the
  management screen, a menu, an overlay, nor what a toast offers.
- A question that has just come to the front answers nothing until a frame has
  shown it for 300 ms.
- What stands where the pane is, a view or the space overview, covers the pane
  for the pointer and for a paste as it did for keys.

The fix was delivered with `extension-view-keyboard` (#447), whose spec states
the property for an extension's surfaces. This change records the finding and
states it for every layer of the client.

## Capabilities

### New Capabilities

### Modified Capabilities
- `input-keymap`: the scopes a key is read in follow what is drawn on top; the
  index and the management screen no longer open over a question.

## Impact

`src/ui/orchestrator`: `front.rs`, `arrival.rs`, `render.rs`, `session.rs`,
`session/{keys,mouse,pane_input}.rs`, `declared/overlay.rs` and their tests.
Whoever opened the action index or the management screen over a question now
answers the question first.
