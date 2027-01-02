Audited commit: f8e7e1de · Date: 2027-01-01 · Found by: internal review of the `extension-view-keyboard` change · Advisory: GHSA-4g2m-8478-7pmp

## INPUT-1 - A key or a press reaches a layer of the workspace client drawn under another

- **Severity**: Medium. A person at the keyboard could approve a project's
  commands, which run with their permissions, while the screen showed
  something else. It takes their own keystrokes, and no remote trigger is
  known.
- **Status**: CONFIRMED by a PoC in the client's test harness, except the last
  case below, which was read and not run.
- **Threat actor**: none that drives it alone. A repository whose
  `agents.yaml` declares commands gains from it when the person errs; an
  extension chooses when its request to write to an agent is asked about.
- **Preconditions**: two layers stand at once. A toast is drawn over
  everything and answers first, so its "Review" opened a commands approval
  under a card or an offer already open.
- **Location**:
  - the order drawn: `src/ui/orchestrator/render.rs:541-645`;
  - the order keys were read in: `src/ui/orchestrator/session/keys.rs:13-39`
    (`scopes`) and `:368-408` (`perform`), with `session.rs:146` for the
    management screen;
  - the order presses were read in: `src/ui/orchestrator/session/mouse.rs`,
    `press`, and `:991-1051` (`open_context_menu`);
  - what counted as nothing open: `src/ui/orchestrator.rs:2713-2742`
    (`no_modal_open`), used by `session/mouse.rs:536,737` and
    `session/pane_input.rs:80`.
- **Attack**: each case is two layers and one gesture.
  - The space's "to check" card over an approval: Right moved the approval
    to its "yes" and Enter gave it.
  - The extensions offer over an approval: the same, with Right on its
    Programs step and with Tab on its list.
  - The action index with a menu or an approval drawn over it: what was typed
    went to the index. It also opened under an approval already standing.
  - An approval standing: a right-click on a sidebar row opened a context menu
    behind it.
  - The space overview open: a drag on a blank part of it selected and copied
    text of the agent's pane hidden behind it, and a paste was typed into that
    pane.
  - A question over the management screen: the screen took every key and press
    (read, not run).
- **Evidence**:
  ```
  POC card: without the card, commands readable=true
  POC card: approval's commands readable=false
  POC card: after Right, approval open, on_approve=true
  POC card: after Enter, approval gone, card open=true
  POC card: the project still awaits approval=false
  POC offer, List: after Enter, offer open=true, approval gone, the project still awaits approval=false
  POC offer, Programs: after Enter, offer open=true, approval gone, the project still awaits approval=false
  POC index: opened under the approval=true, typed into it=Some("z"), approval open, on_approve=false
  POC menu: opened behind the approval=true
  POC overview: program has the mouse=false: drag sent [Select { .. Begin .. }, Select { .. Release }, CopySelection { pane: PaneId(1) }]
  POC overview: program has the mouse=false: paste sent [Input { pane: PaneId(1), bytes: [112, 97, 115, 116, 101, 100] }]
  ```
  `the project still awaits approval=false` is read back from the home: the
  approval was recorded, not only taken off the screen.
- **Root cause**: what stands in front was written down several times, once as
  the order of drawing and again as the order of the guards for keys, for
  actions, for presses, for the context menu and for the pane. Nothing made
  them agree, so what the person saw on top was not always what answered.

## Defenses that held

- An approval opens with "no" chosen, so Enter alone approved nothing.
- A press was resolved to the topmost target drawn where it landed, so on a
  covered part of an approval it gave no "yes"; at most it put the approval away
  unanswered.
- A letter typed while a question stood alone reached neither the pane nor an
  answer.
- The wheel over the overview did not reach the pane behind it.
