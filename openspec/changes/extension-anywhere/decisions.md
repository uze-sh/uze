<!-- Decisions taken while implementing, one entry each, judged at archive. -->

## A1 — A nested project does not hand over the checkout around it

- status:   pending
- task:     7.2
- commit:   (this change)
- trigger:  A project declared by an `agents.yaml` below a repository's root is its own place, and the checkout around it is another's.
- decided:  The checkout counts as absent there unless the extension is also enabled in the project that owns its root; written into the design as D18.
- rejected: Reading the enclosing repository once the nested project is enabled: an enabling by name would reach a project nobody named.
- blast:    `runner.rs` (`read_from`), `report.rs`.

## A2 — The first half's interim refusal is gone

- status:   pending
- task:     7.5
- commit:   (this change)
- trigger:  The runner first told "missed a checkout" by bookkeeping beside the reach, and said it as withheld.
- decided:  The reach refuses with a type, `ReachError::NeedsCheckout`. In the engine it is a thrown text carrying a tag, which a script can neither read nor set: caught, or caught and thrown again as the script's own text, it is no longer the refusal; thrown again as it came, it still is. Uncaught it is `ScriptError::NeedsCheckout`, the only thing the runner maps to `Answer::NotHere`.
- rejected: Matching the failure's text; a flag in the reach, which a script that caught the refusal and then failed for another reason would have set.
- blast:    `uze-script` (`reach.rs`, `primitives.rs`, `error.rs`), `runner.rs`.

## A3 — A source's program does not apply, an action's fails

- status:   pending
- task:     7.5
- commit:   (this change)
- trigger:  D3 and D13 speak of a program and of an action apart.
- decided:  A program source outside a checkout is `NotHere`; an action's program and an action's script both fail as "needs a checkout: <why>", with the reason first and without the script's position, since a toast's detail is one line.
- rejected: Keeping `board.uze: the script failed at 10:5: …` before the reason: drawn, the line was cut before it said why.
- blast:    `runner.rs`.

## A4 — What does not apply is remembered for ten seconds of being shown

- status:   pending
- task:     7.5
- commit:   (this change)
- trigger:  The answer is not to be asked every frame, and a folder may become a repository.
- decided:  It is kept per source and directory. The surface asks again when it is shown again after 10 s, and once when a `.git` appears in the directory itself; a reload or a change of consent forgets it. A folder below a new repository's root waits for the surface to be shown again.
- rejected: Asking again on a clock: a source with no `every` would gain one.
- blast:    `declared/applies.rs`.

## A5 — An unmet source `applies-when` is the same quiet state

- status:   pending
- task:     7.5
- commit:   (this change)
- trigger:  It was said as withheld, which the bar counts as a warning.
- decided:  It draws nothing and counts in no warning, as a source that needs a checkout does.
- rejected: Two states that mean the same to the operator.
- blast:    `declared/applies.rs`, `declared.rs`.

## A6 — Only an open view says it does not apply

- status:   pending
- task:     3.2
- commit:   (this change)
- trigger:  Every slot draws nothing, but a view the operator has open would be an empty pane.
- decided:  An open view says one muted sentence, the reason; its door on the bar is not drawn while it does not apply.
- rejected: Closing the view under the operator.
- blast:    `declared.rs` (`build`).

## A7 — `open-path` needs a checkout

- status:   pending
- task:     7.7
- commit:   (this change)
- trigger:  It opens a file inside the checkout, and the gate that refused it outside one is lifted.
- decided:  It is refused with the reason where the agent's directory is no checkout an extension may read, and for the moment that is still being found. The reports list it as needing a checkout. The bundled extensions are unaffected.
- rejected: Opening it: it would reach more than before this change.
- blast:    `src/ui/orchestrator/declared/place.rs` (`open_path_for`), `report.rs`.

## A8 — The workspace finds each agent's place on a thread

- status:   pending
- task:     7.7
- commit:   (this change)
- trigger:  The place rule asks Git, and nothing the client draws waits on a repository. The session's own map says a project, which for a folder under a home-directory repository is not the place.
- decided:  A map from each agent's directory to its place, by `Extensions::place_here`, asked again every 10 s where there is no checkout. Until it answers, bands, the bar and status rows are laid out by the session's project, and the runner still judges every answer; the agent bridge takes only a place that was found, or a project's own root.
- rejected: One map for tasks and extensions: a task's project is the repository, whatever may be read of it.
- blast:    `declared/place.rs`, `bar.rs`, `band.rs`, `status.rs`, `bridge.rs`.

## A9 — The Extensions screen is about the agent, not the project

- status:   pending
- task:     7.7
- commit:   (this change)
- trigger:  It was opened over a project and refused to enable without one.
- decided:  It is opened with the directory of the agent in front, or of the space's latest agent; Enable answers in any folder. Over no agent it says "Needs an agent". Its other screens keep the project they had.
- rejected: Falling back to the home directory over no agent: an extension wanting `agent:*` would be enabled there by a press that named nowhere.
- blast:    `agents.rs`, `session/manage.rs`, `management.rs`, `worker.rs`, `model.rs`.

## A10 — A running resident is held to where it started

- status:   pending
- task:     7.6
- commit:   (this change)
- trigger:  A resident outlives the answer that started it, and enabling may be taken back meanwhile.
- decided:  Sessions keep the key they had. Each call but `stop` checks that the extension is still enabled in the place the session started in, and that it comes from the same directory; otherwise the session is closed and the call withheld.
- rejected: Checking the consent digest on each call: a reload already closes the session.
- blast:    `runner.rs` (`call_resident`).

## A11 — What the reports say

- status:   pending
- task:     3.3
- commit:   (this change)
- trigger:  D16 asks for a static list and for the refusal's sentence.
- decided:  A report carries `needs_checkout`, the manifest's own spellings (`read:checkout`, `open-path`, `exec:…`, `run …`, `applies-when …`), and `checkout_refused` only when that list is not empty and there is none here. Neither blocks Enable nor hides an offer. `uze inspect` and the question after an install use the place the command runs in; `uze status` outside a project stays the machine's report.
- rejected: Turning `uze status` in a plain folder into a report about that folder: it is what `-m` means there today.
- blast:    `report.rs`, `offers.rs`, `doctor.rs`, `src/cli/extensions.rs`, `view/extensions.rs`.
