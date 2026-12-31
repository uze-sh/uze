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
- decided:  A program source outside a checkout is `NotHere`; an action's program and an action's script both fail with the reason first (A14 leaves out the "needs a checkout:") and without the script's position, since a toast's detail is one line.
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
- decided:  A map from each agent's directory to its place, by `Extensions::place_here`, asked again every 10 s (A16). Until it answers, bands, the bar and status rows are laid out by the session's project, and the runner still judges every answer; the agent bridge takes only a place that was found, or a project's own root.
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

## A12 — One question says where an extension stands

- status:   pending
- task:     8.1
- commit:   (this change)
- trigger:  The rule was written five times (the runner, the report, the workspace's own answers, the bands and bar, the bridge) and they disagreed: the report judged the agent's directory, the workspace's answers ignored D18.
- decided:  `ExtensionPlace` answers the place and the checkout an extension may use there, or the typed reason (`NotACheckout`) there is none, D18 included. `Extensions::place_here` makes it; every caller asks it with its own reading of what is enabled, so the workspace can ask while drawing. "needs a checkout" is spelled in `checkout.rs` alone.
- rejected: A shared helper per half (place, checkout): two answers can disagree again.
- blast:    `extensions/place.rs`, `checkout.rs`, `runner.rs`, `report.rs`, `watch.rs`, `extension_host.rs`, `declared/place.rs`, `declared/events.rs`, `worker.rs`, `src/cli/`.

## A13 — A place is an accepted root, a declared one, or the directory

- status:   pending
- task:     8.2
- commit:   (this change)
- trigger:  The rule looked at the agent's own checkout and not at the root it answered: a slot of a home-directory repository, or any repository beside `~/marketplace.json`, got the place `~`.
- decided:  An `agents.yaml` declares a root whatever it is. Otherwise the project's root is taken where the checkout rules accept it, then the repository the slot was made from, then the checkout, then the directory itself. A marketplace anchor alone declares nothing.
- rejected: Refusing every place under such a root: an agent there would have no place to enable in.
- blast:    `extensions/place.rs`.

## A14 — A toast says why without the path

- status:   pending
- task:     8.8
- commit:   (this change)
- trigger:  Drawn, the failed action's toast was cut before the reason, which came after "needs a checkout:" and a path; `open-path` led with the extension's attribution.
- decided:  Each refusal has a short form of at most 48 columns, the toast's room, said alone; the full sentence stays on the Extensions screen and in the CLI. A refused `open-path` is titled "<label> did not run", as its siblings are.
- rejected: Two-line toasts: every toast keeps one height.
- blast:    `checkout.rs` (`in_short`), `runner.rs`, `declared/place.rs`, `Outcome::OpenPath` (`label`).

## A15 — A band keeps its rows where its source does not apply

- status:   pending
- task:     8.7
- commit:   (this change)
- trigger:  Giving them back resized the agent's pane when the answer came, and again at every reload.
- decided:  A band stands by its switch, its enabling and its own `applies-when`; its source not applying blanks it. The rows are not given back at a later layout either: the next answer would take them again.
- rejected: Releasing the rows at the next relayout: the pane would then change size with what a source answers.
- blast:    `declared.rs` (`applies`).

## A16 — Every place is looked at again, and a change asks again

- status:   pending
- task:     8.6
- commit:   (this change)
- trigger:  Only a place without a checkout was looked at again, so one that stopped being a repository, or gained an `agents.yaml`, kept the old place while the runner judged the new.
- decided:  Every directory in use is looked at every 10 s, off the drawing thread, those of open and put-away surfaces included after their agent moved. A place that moved has the extensions about that directory ask again. A look that failed leaves what was known and says nothing.
- rejected: Watching the filesystem: a second mechanism for what a few `stat`s answer.
- blast:    `declared/place.rs`, `reads.rs`.

## A17 — A repository's remembered root is held to the `.git` that gave it

- status:   pending
- task:     8.6
- commit:   (this change)
- trigger:  `uze_git::repository::root` remembers an answer for the process, so a repository made inside another was never noticed.
- decided:  Each remembered answer keeps the nearest directory holding a `.git` when it was read, and stands only while that is still the first one at or above the path: `stat`s, and Git is asked again when it moved.
- rejected: A read that skips the memory for the relook alone: the runner would keep the old answer. An expiry: wrong until it passes, and a Git process per path afterwards.
- blast:    `crates/uze-git/src/repository.rs`, every caller of `root`.

## A18 — A running resident is also held to the lender of its checkout

- status:   pending
- task:     8.5
- commit:   (this change)
- trigger:  A session kept its place and not the project owning the checkout it was handed, so disabling it there did not stop it.
- decided:  A session keeps both, and each call but `stop` checks both. The record is read from disk at each call: 15 us with one extension recorded and 41 us with 25, in a render call of 108 to 132 us (release build), which at 30 renders a second is about 1 ms a second.
- rejected: Reading it once per reload: a disable from a shell would reach a running session late.
- blast:    `runner.rs` (`Stands`).

## A19 — A screen's reading is shown over what it was read for

- status:   pending
- task:     8.4
- commit:   (this change)
- trigger:  The reading made at launch was about the launch directory, and landing late over no agent it offered to enable an extension there.
- decided:  A reading carries its context: the machine's lists are always taken, and what is about a place only over that place. At launch there is no agent. The screen is read for the agent's own directory, since two checkouts of one place may differ.
- rejected: Dropping a reading about another place whole: the plugin lists would wait for the next.
- blast:    `worker.rs`, `model.rs`, `management.rs`, `session/manage.rs`.

## A20 — Words for where state is kept

- status:   pending
- task:     8.8
- commit:   (this change)
- trigger:  "this place" is our word, beside "this project" in one dialog.
- decided:  `store` keeps state "for this project or folder", `store:global` "for this machine". The offer's `where` stays "this project": it is made only where an `agents.yaml` declares the plugin (`Extensions::offers`), so there is no folder for it to name. One kept to the project after "everywhere" was answered is said as "acme alone, as it reaches agents".
- rejected: A `where` that reads "this folder": nothing reaches it.
- blast:    `report.rs` (`grant_meaning`), `extension_offer.rs`, journeys 22 and 29.

## A21 — A repository inside a project's directory is its own place

- status:   pending
- task:     8.11
- commit:   (this change)
- trigger:  The project around a checkout was taken for its place, and for the owner of its files, wherever that project was accepted, though it was another repository: a separate clone below a directory with only a `marketplace.json`, or at a path shaped like a slot's.
- decided:  An undeclared project is the place only of checkouts of its own repository, compared by Git common directory. A slot is one by its path and its repository both. An `agents.yaml` above still declares what is under it (D11), another repository included; the nearest one wins. `origin/main` answers the project in both cases, so this narrows it.
- rejected: Comparing the paths, which is what joined them.
- blast:    `place.rs`, `uze-git/repository.rs`.

## A22 — A nested project is the same place in every checkout

- status:   pending
- task:     8.12
- commit:   (this change)
- trigger:  A slot's path was cut to its primary before the project was looked for, so a nested `agents.yaml` was seen in the primary checkout and not in a slot, and D18 held in one alone.
- decided:  The project is looked for from the agent's directory, and one found below a slot's root is named by where it is in the primary. The checkout lent is still the slot's own, and its owner the repository's project.
- rejected: Naming it by the slot, which would ask the operator again for each slot.
- blast:    `place.rs`.

## A23 — A directory that is gone is no place

- status:   pending
- task:     8.13
- commit:   (this change)
- trigger:  The runner fell back to the path as a place and said it needed enabling, a warning nothing could clear, while the workspace went on drawing it as enabled.
- decided:  A question asked there does not apply, a resident running there ends the same way, and an action fails with the reason. The workspace draws nothing of an extension for it until it is back.
- rejected: Keeping the project the session had, which the runner does not judge by.
- blast:    `runner.rs`, `declared/place.rs`.

## A24 — What was not read for this place is said to be unread

- status:   pending
- task:     8.14
- commit:   (this change)
- trigger:  An opening over another agent drew the last place's standings, and with no project known its Disable was the machine's switch.
- decided:  Standings are dropped with the place they were read for. Until this one is read, a declared extension says so and offers neither switch; a reading that failed says that and the next opening asks again.
- rejected: Keeping the list as it was, dimmed: an old answer beside a live button.
- blast:    `management.rs`, `model.rs`, `offers.rs`, `view/extensions.rs`.

## A25 — A band is for the checkouts its source is for

- status:   pending
- task:     8.15
- commit:   (this change)
- trigger:  A band whose source names a missing `applies-when` took its rows and drew nothing, with no reason anywhere.
- decided:  The source's path is known without asking the source, so it decides the band with the band's own, before the pane is sized (amends A15, which stands for what only an answer tells).
- rejected: Drawing the reason in the band, which costs the agent rows to say nothing is there.
- blast:    `declared.rs`, `declared/applies.rs`.
