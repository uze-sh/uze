## Context

See findings.md for the finding. The approach was decided in
`extension-view-keyboard` (design D10), which needed one answer to "what is in
front" to give an extension's controls the keyboard. This is the part of it that
closes INPUT-1.

## Goals / Non-Goals

**Goals:** one order, which drawing and input cannot disagree about; no answer to
a question the person has not had on screen.

**Non-Goals:** proving the person read what was on screen; keeping two layers
from standing at once, since a question may arrive over an open popup.

## Decisions

- **The order is declared once, as `front::Layer`.** One macro produces the enum
  and `Layer::DRAWN`. `render` iterates it from the bottom up, and
  `WorkspaceModel::front` iterates the same list from the top down for the first
  layer that stands. Aligning the separate guards with the drawing was the
  alternative; it fixes the cases known and leaves the next layer to be added in
  several places.
- **Everything asks `front`.** The scopes of a key, who performs an action, where
  text and a paste go, whether the pane answers, and who takes a press are read
  from it, rather than each listing what may be open.
- **The pointer sees only the front layer's targets.** A frame counts how many of
  its targets are the front layer's and the toasts', and `answering_hits` stops
  there. A press that misses them is that layer's own and reaches nothing under
  it. What the button held when another layer came over it is let go of.
- **Nothing opens while a question stands** (`a_question_stands`). Opening under
  it would hide the new thing, and opening over it would leave the question
  unanswered behind. A toast's offer stays for afterwards. This narrows
  `input-keymap`, which let the index and the management screen open over any
  modal surface. Leaving and the brake on extensions' writes still resolve.
- **A question waits to be seen** (`arrival.rs`). One that has just come to the
  front, and whatever a question leaves in front over the workspace, answers no
  key, paste or press until a frame has drawn it and 300 ms have passed, the
  guard a composed answer already had (`RELAYOUT_GUARD`). What the person opened
  that is no question answers at once, and so does the workspace, where letters
  typed on to the agent would be lost.

No container, component or dependency changes, so no diagram does.

## Risks / Trade-offs

- [A key pressed within 300 ms of a question is dropped] → It answers nothing,
  and the same key pressed again does.
- [A new layer could be drawn outside the list] → `render` matches every `Layer`
  and has no other way to draw one; `docs/architecture/invariants.md` ("What is
  drawn on top is what answers") names the tests that hold it.
