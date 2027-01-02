---
name: design-system
description: The design system for everything UZE draws or prints - the workspace TUI (src/ui/), the CLI's output and help (src/progress.rs, src/cli/), and the words in both. Use before changing anything a person sees - a screen, a widget, a hint bar, a dialog, a toast, a drawer, an empty state, a command's report, help text, an error message, a label - and when reviewing such a change, when the operator reports something visually off, inconsistent, misaligned, not clickable or too verbose, or says "padrão", "inconsistente", "desalinhado", "já pedi isso". Covers the operator's standing rules (each one asked for more than once), the vocabulary that already implements them, the gestures every surface must answer, and the check before handing back. Also says how to keep this skill current.
---

# UZE's design system

Every rule here was asked for by the operator, most of them more than once.
A change that breaks one comes back as a correction, so check against the
rules **before** handing back, not after.

The rules are in two places, and they do not overlap:

- **The code enforces the structure.** Chrome comes from `src/ui/widget/`,
  colour from `theme` tokens, glyphs from `Symbol`s, keys from the keymap.
  `tests/architecture/layering.rs` and `affordances.rs` fail the build when
  that is broken. [vocabulary.md](references/vocabulary.md) lists what exists and
  where it lives.
- **This file holds the judgement.** It covers what the tests cannot see:
  how a surface should behave, how it should look and what it should say.

## Before you touch a screen or an output

1. Find the nearest surface that already does what you need: another
   overview section, another drawer, another manage screen, another
   command's report. Copy its structure. "No padrão das outras views" is the
   operator's most common correction.
2. If the vocabulary has no widget or constructor for your case, add one to
   `src/ui/widget/` (or a helper to `src/progress.rs`). Never build it at the
   call site.
3. Asking a person for a value (a setting, a preference, an option, a
   list to tick) is a form: build it from the components of `widget::form`
   (see **Forms are components**), and grow them there when they lack
   the input you need.
4. Read the sections below that apply to your change. When the rule you need
   isn't here, ask the operator once, then write the answer down here.

## Interaction (TUI)

**A hint is the action it names.** Every key a hint bar, footer, header or
question shows is clickable and does exactly what the key does, in the scope
that is live at that moment. That includes while typing or filtering: a click
on "cancel" must not save first.

- `Hints::render` is `#[must_use]`, so register every target it returns as
  a hit. In the workspace that is `WorkspaceHit::HintAction(action)`,
  pushed directly or through `hint_targets` in `orchestrator.rs`; in manage
  it is `TuiModel::hint_targets`. `let _ =` is
  right only when a target already registered covers the same rect (the
  manage modal's close mark, Recents' show-all toggle), and the comment
  above it says which.
- A key is never written loose in a body as text with no target: it stands
  in the surface's own hint bar or footer, where it is one.
- A `run` (↑↓, 1–9) is read, never clicked.
- What a click can press in a view, the keyboard reaches: ←→ move over the
  controls in the order drawn, both ways, and enter or space does what the
  click does. The focused one is drawn in place, with no cell moved: a
  button filled with the accent, as a question's focused answer is, a
  toggle bright on `SurfaceSelected`. The hint bar names those keys only
  while they answer, after what the surface itself offers. A surface beside a live pane takes none of the
  agent's keys for it (`drawer_answers`): Tab and enter are what it has.
  A header's button stays out of it, having a key of its own.
- While a field is typed into, its bar says "esc stop typing", never "close":
  a key is named by what it does now. A field that shows a caret takes what
  is typed, and one that does not takes nothing.
- Focus and typing are true of what is on screen now, never remembered: when
  the control goes, its surface is put away or the keys go elsewhere, they
  end, and only a click or a key of the person's starts them again. A click on
  a button leaves no control focused. Enter presses the control drawn
  focused, and nothing when that one just went.
- What the person typed for a field that went on its own (an answer, a
  resize) is for nothing else: no letter of it is an action's key or the
  agent's, and its Enter presses nothing, until they show they saw it go (an
  arrow, a click, Esc, a second of no key).
- A value longer than its box shows its end while it is typed into, where the
  caret is.
- A dialog's bottom border is a hint bar too: its keys answer a click as
  its buttons do.
- Prove a new hint bar with a click == key test. See
  `clicking_an_overview_foot_hint_is_pressing_its_key` and
  `clicking_a_surface_footer_hint_is_pressing_its_key`.

**Clicks:**
- The first click acts. Opening or closing a popover, menu or Recents must
  never swallow the next click.
- The whole row, chip, card or button is the target, not just the arrow or
  one word. The one exception is a list of choices (rows marked `◉`/`○`):
  a click on the row marks it, and only a click on its mark switches it,
  as space does from the keyboard.
- Never leave a dead region, and never open anything on a double click:
  Enter opens.
- A click that does nothing must not *look* like it acted. For example, a
  drawer must not close as if it ran something.
- Nor may a button offered as available answer a click with nothing. When
  what it would do cannot happen here, it is offered as waiting
  (`Availability::Waiting`): drawn muted in its own place, never left out
  for what stands after it to lead, and a click or its key says what to do
  first. For example, an extension's Enable with no agent in front, whose
  card and drawer say "Needs an agent", never quietly flips a switch that is
  already on. An agent in any folder
  is enough: a project is never asked for.
- What cannot answer where the agent stands, and is no fault anyone can
  fix there, is absent: it draws nothing and counts in no warning. The
  screen that describes it says what it needs. For example, a bar item fed
  by a file outside a checkout. What the operator pressed is never absent:
  it fails, with the reason alone in the toast, whose detail is one line of
  48 columns: "this folder is not a Git checkout", with no path before it.
  The sentence with the path is the Marketplace's and the CLI's.

**Moving between agents:**
- A surface belongs to the agent it was opened on: its own tab and the
  shells beside it are one place, as the sidebar marks the agent whichever
  of them is in front. Going to another agent, however it got there (a
  click, a key, another space's header, an extension asking for an agent),
  puts it away for that agent, and the agent coming back, on whichever of
  its tabs, has it standing again *as it was left*: the same half, the
  same selection, the same scroll, whatever the extension. A return is not
  a door; a door still decides the half on a fresh opening.
- The space overview opened over a surface puts it away the same way, and
  putting the overview away gives it back. A reattach does too.
- Only choosing the tab or space already in front, or another terminal of
  the agent in front (its tab from its shell, a shell from its tab), takes
  the pane back from it, and forgets it: an agent never keeps a surface
  waiting on one of its tabs while showing another. A shell is a terminal
  wherever it is chosen, the overview put away first. A shell the
  overview's own "+" opens is not chosen: the overview follows the agent
  to it, and putting it away gives back what it put away.
  `each_agent_keeps_its_own_surface`,
  `an_agent_and_its_shell_never_keep_two_surfaces`,
  `clicking_the_agents_shell_under_the_overview_shows_the_shell`,
  `moving_to_the_agents_shell_under_the_overview_lands_on_the_agent` and
  `returning_to_an_agent_shows_code_on_the_half_it_was_left_on` hold it.

**Hover:**
- Everything clickable has a hover, and nothing that isn't clickable does.
  A surface's chips (the content's modes, the bar's subjects: `viewed`,
  `files · search · map`, `all · uncommitted`) are lifted by the host under the
  pointer (`lines::lift_pointed_chip`), whatever surface draws them.
- Hover is a change of colour only (a "realce"): never underline, an arrow
  or a background overlay.
- The one exception: a line of text that opens something (a notice's
  "see what's new") is a link, in a secondary tone at rest and, under the
  pointer, bright and underlined.
- A text of an extension's that opens a page (`href`) is a link of that same
  kind: in the role its view gives it at rest, bright and underlined under
  the pointer or with the keys on it, and nothing else of it moving. Every
  row it wraps to is pressable, and the row's own action is not run.
- What would open is named before it is pressed, wherever something that
  opens a page is pointed at or focused, a button and a row as much as a
  link: `opens <address>` at the right end of the foot, or of a drawer's
  bottom edge (`extension_view::page`). The hints keep the left and give up
  the room it takes, and what the extension has to say stands there only
  while no page is named. The site is whole for as long as it fits, and is never the part cut; the path
  is elided in its middle, with the ellipsis. Beside it stands `copy`, with
  its key, which copies the whole address and opens nothing.
- What opened is said in a toast that goes on its own, its detail the
  address and the extension that asked, with `copy`. On a session over SSH it
  says no browser was started and offers the address the same way.
- A path a pane's program wrote is a link the terminal's way, whatever
  harness wrote it: ctrl+click opens it in the code surface, and under the
  pointer with ctrl held it is underlined in the colour its program gave
  it, never recoloured. Only a path that is there and inside a checkout
  on screen is one; a plain click stays the program's
  (`pane_link.rs`). On a Mac alt+click follows it too, since a terminal
  never passes cmd on and some keep ctrl+click for a secondary click;
  which keys follow links is `uze_platform::pointer`, never a `cfg!`.
- A file's text in the code surface is typed into where it is clicked,
  as in every editor: a click on a line opens it for typing with the
  caret there, no key first (`Content::Lines::editable`). Such a line is
  the one place hover is a ground, as in VS Code: the whole row is banded
  in `SurfaceHover` under the pointer and in `SurfaceSelected` where the
  caret is, its number lit (`lines::LineLight`); lines a click only
  marks, a diff's, never lift.
- The code surface's open files are tabs over its content, as an editor's
  are: a file passed over takes the tab the last one passed over had,
  drawn like any other (the operator found an italic tab off), a changed
  one keeps its tab with `mark.unsaved` where its close mark stands (the
  close mark again under the pointer). Moving away from unsaved work never
  refuses; the buffer is kept and the tree says `unsaved`.
- The code surface's search is a tab of its own beside the files and the
  map (`files · search · map`), as an editor's is, never a field over the
  tree: going to read the tree and back must not cost what it found. Its
  field (`Navigator::field`) is drawn as the new agent's directory filter
  is — `widget::Field::query`, one row, bold text, the caret alone saying
  it has the keys, over a faint `Rule` — never the accent-ruled form field.
  `ctrl+f` goes to it and into the field from anywhere. `Esc` goes down a
  level at a time, from the field to the results and from the results to
  the tree opened down to the selection, and empties nothing; only the
  field's own `×` (`mark::close_tone`) empties it, keeping the keys there.
  Changing tab or agent keeps the text and the cursor, and coming back asks
  again, so the results say what the files hold now. What it found is said under the
  field, its results grouped by file with a count, each file's lines
  hanging from a `tree.vertical` guide under its fold mark. A match is set
  apart in its own hue, bold, on its ground — a ground alone is a tint the
  eye misses — in the list and in the file.
- A list's row is hovered whole, every line of it, also while the pointer
  is on a button or anything else it holds: the row is still the one
  pointed at, and what it holds lights besides. The gap between two items
  belongs to neither: it never lights and a click on it does nothing.
- Hover keeps the word's weight. A word that is bold at rest stays bold; a
  word that is not never turns bold under the pointer or while pressed.
  Manage's version and health are the reference.
- Text-only affordances start muted and brighten.
- An extension's surface has at most one button in the accent, the one it
  means to be pressed next (`Button primary=#true`), as UZE's own buttons
  are for what builds; every other button stays neutral.
- What an extension draws follows the same rule, without it asking:
  every element of the catalog that answers a click lifts under the
  pointer in its own hue (`theme::lifted_ink`, `widget::lift`), and a
  whole region that answers one, such as a bar item that opens a drawer,
  rests held back like the bar's own doors (`widget::hold_back`). A
  coloured mark never turns accent on hover: it is a stronger version of
  itself.
- Every close `x` is faint at rest and turns to the danger hue under the
  pointer and while pressed: use `mark::close_tone(state)`, never a tone
  of your own.
- Anything that reveals itself on hover needs a hint saying what it means.

**The review:**
- Its door is the `+N -M` on the tab strip, and it stands only when the
  checkout has changes against its target: a clean checkout has no door
  (the operator asked for no `review` placeholder; its key still opens
  it). It counts the branch and nothing more: no drafts, answers or
  working mark ride it (the operator took the `◆n` off); what waits is
  read inside the review, on the threads' walk. The door is drawn from
  the extension's own `door_badge`, never from a read the host makes.
- A line is marked by its number: a press on the number column marks it,
  a drag down the numbers or a press with any key held, on a number or
  on the line's text, carries the mark (shift, ctrl or alt: Windows
  Terminal keeps shift+click for its own selection and never reports
  it); a plain press on the text still selects text. Only numbered text
  nobody types into marks from its text: in a file typed into, a press is
  the caret's. Under the marked run stands one line that
  opens a comment on it (`comment on 3 lines`), the affordance a
  pointer needs where the key is `c`. The marked run wears
  `state.diff-marked`, a draft comment's gold held faint, over the diff's
  red and green, across the whole line, its sign and number included; never the list's `SurfaceSelected`, which the operator
  could not tell from a line passed over.
- The comment mark `◆` stands where comments are and nowhere else: the
  gutter of a commented line and a comment card's first line. Never on the
  threads' walk, the list's rows, the affordance under a marked run, the
  foot or the door (the operator asked for it, more than once). What waits
  to be sent is the bar's item to say, never a count on the foot.
- A comment stands under the lines it is about on a card the host draws
  (`LineTone::Card(role)`), never a box the extension draws: its lines on
  `SurfaceRaised` with a row of air above and below, and `bar.medium`
  down its left in the hue of what waits on it (a draft `warning`, sent
  `info`, answered `success`, the one being written `accent`). The
  operator asked for that rule: read without it, a comment was lost among
  the code. A comment is prose: it folds between its words whatever stands
  beside it (`Breaks::for_line`), and a row that folds hangs under the
  line's own text, clear of that rule (`prose::hanging`), since the rule is
  drawn over each row's first cell. Its first line says where and what state
  (`◆ L52–56 · draft`), with its actions as words on that line
  (`edit`, `delete`, `resolve`). Words of a line that act are
  `Span::pressable`: the host makes each a target of its own and lifts it
  under the pointer in its own hue (`ViewHit::Press`), never text a press
  happens to land on, which has no hover. A fenced block in it is drawn as code,
  coloured as the file is, on a faint ground; a backticked span in the
  badge hue.
- The composer is a card in the content (`LineTone::Card`): its lines on
  `SurfaceRaised` in the text's column, the numbers beside it on the
  content's ground, with a row of air inside it top and bottom. It is
  typed into in the design system's way: bright text, the accent caret, a
  faint placeholder, and room for four lines before anything is typed: a
  field one line tall reads as a title. Its one control is a word on its
  first line, `{ } code block`, which inserts an empty block fenced in the
  file's language with the caret inside (never the marked lines, never a
  second control for inline code, which backticks type), and its foot holds `save`
  (the accent, the one meant next) and `discard`, which are `ctrl+s` and
  `esc`; never `ctrl+enter` alone, which only an enhanced keyboard
  sends.
- What waits in the review rides the bar beside the agent's pane (a
  bundled item stands only while the agent's own pane is in front; over a
  view the review says it its own way): the
  `comment` icon and a count, drafts in gold, else answers in green, else
  the sent ones held back, gone once nothing is open. It opens the
  comments drawer, by file, each comment opening the review on itself,
  and `send N drafts to the agent` (primary) at its foot: the one way to
  send, never a bare letter that sends what was not read again.
- The open threads are walked from chips beside `viewed`, GitLab's way:
  `‹`, `2/5` (current of total, `1/5` before any is gone to), `›`, the steps drawn
  by the host from `step.previous`/`step.next` (`RowIcon::Previous`,
  `Next`), a chip of a mark alone with no space after it; `n` and `p` are
  the same steps. A step crosses files, round the ends, and shows the
  thread with its lines marked; nothing is offered while no thread is
  open.
- A file read is marked viewed: the list's row carries the host's
  `mark.viewed` icon (success), `mark.unviewed` (dim) before it is read,
  and the warning hue once the file changed since; the chip over its diff
  says it in words. A mark whose file changed is not counted, on show or
  not.
- A file's actions open on its row (`Alt+.`, the foot's `Actions`, a
  right-click), never a dialog straight away, on every file, as the code
  tree's do: `Open file` (not on one the change deleted), `Copy path`,
  `Copy relative path`, and `Discard changes…` only where something is not
  committed. The question discarding asks says what it does to this file:
  deletes one the last commit lacks, takes a rename back, or puts the
  file back.

**Wheel:**
- The wheel scrolls the view, never the selection, and never toggles
  anything.
- The keyboard keeps its own selection model.
- A modal keeps the wheel: over it, it scrolls it or does nothing; what is
  behind never moves.

**Keys on a list:**
- A page key moves by the rows shown less one, and no scroll goes past the
  last row, so the first notch back always moves.
- Enter on the chosen row of a list does what a click on that row does, and
  only while that row is on screen whole: out of sight, Enter brings it back
  and the next one acts. A row chosen since the last frame acts at once, so
  keys pressed faster than the screen is drawn are never lost.
- An arrow scrolls just far enough to show the row it chose, in a view, a
  drawer and an overlay alike.
- With more than one list, the arrows and Enter act on the one a row was
  last chosen from while it has rows, and otherwise on the first that has.
  A table whose rows do something is a list in all of this.

**A head over what scrolls:**
- What steers a list (tabs, a filter) may stay at the top while the rest
  scrolls (`sticky=#true`); the wheel scrolls the rest from over it too,
  and the bar stands beside the rest alone.
- It gives way, and scrolls with everything, where it would take more than
  half the height or leave fewer than three rows (`tree::Head`). When it
  grows out of its room because of what was just pressed on it, the view
  goes to its top, so what was pressed is still in sight.
- A chosen row is brought under the head, never behind it.

**Scrollbars:**
- Every list that can overflow has the standard `Scrollbar`, which can be
  dragged.
- In a view or a drawer it sits **on** the separator or divider, not in a
  column of its own. In a modal there is no divider: it stands at the right
  end of the body, inside the modal's padding, one column clear of the
  content (`modal::scrolling`), never on the modal's border.
- A click on the bar never falls through to the list, nor closes the modal
  it is in: its track is a target, and a drag that starts on it follows
  the pointer until the release.
- Its handle is seen: a step brighter than the line it rides
  (`TextFaint`), accent while dragged. In the line's own tone it differed
  by weight alone, which nobody could see.

**Resize:**
- Every split and drawer is resizable, in the same way everywhere.
- The handle lights while it is dragged.
- Drawers on manage's screens share one width.
- Stacked sections push and pull each other.

**Popovers:**
- A popover opens anchored to its trigger, whatever opened it (click,
  shortcut, resume).
- A context menu opens at the cursor.
- A menu entry that opens a further menu, or a panel beside the menu,
  ends in an arrow against the menu's right edge (`Symbol::Submenu`,
  `menu::Entry { opens: true }`) and carries no ellipsis: `Rename ›`,
  `Restart in ›`. An ellipsis marks only an entry that asks before acting
  (`Discard…`). Two entries for one verb side by side (`Rename`, `Rename
  project`) become one that opens both; so do two entries reaching one
  state (`Restart in` is the switch of harness and the restart with new
  overrides, the panel opening on the current harness).
- A panel beside a menu is not a modal: it stands where the submenu would,
  anchored to its entry, and Esc goes back to the menu on that entry.
- A popover that holds more than one view of what it asks (the new
  agent's `new agent · overrides`) names them at the start of its first
  row (`widget::segmented`), standing for a title the popover then does
  not carry, with the row's field (`‹ Claude Code ›`, unlabelled) against
  its end; never on the border, where they read as part of what is
  behind. The views are parted by the separator glyph alone, the one in
  front in the accent and the rest held back and lit under the pointer:
  colour alone tells them apart, never a ground, a weight or a button's
  look. A click on one is the key that reaches it, through a target of
  its own (`WorkspaceHit::ViewAction`), so pointing at a view lights that
  view and never the foot's hint for the same key. The row is drawn
  alike on every view so nothing shifts when they switch, and its field
  is changeable on every view (what a view holds follows it); a rule
  closes it, then the view in front, every view in the same rows, so
  switching never resizes it. What a view holds that the other should
  know is one muted line at the body's foot, with a row of air over and
  under it so it rests against neither the list nor the keys (`3 flags ·
  2 vars`), said only once there is something to say: with none, the
  rows stay air. What the row marked or the word typed is (its summary,
  what it gives up, why it was refused) takes that same line while there
  is one, by the keys, never a row of its own in the middle of the list's
  room.
- A click on a popover's line typed into puts the keys back on it:
  nothing stays marked in the list under it.
- Every line typed into in one popover looks the same: the typed text
  bright, the accent caret, a faint placeholder and a plain rule under
  it. A view's line never wears a lit underline the other's does not.
- A popover is narrow and tall rather than wide: as wide as a
  directory's name and what is known about it need (52 columns for the
  new agent), with the room for its list given in height.
- Dropdowns float over content and never push it down.
- A breadcrumb names levels, short and generic (`Context › Containers ›
  Components ▾`), the step on show included. An item's own long name goes
  in the list that step opens and, muted and in its own case, on the row
  of the content's modes (`View::label`), never in the step itself.
- A modal keeps its height while you filter inside it.
- A popover with steps fixes its height when it opens, as the largest any
  of its steps needs: going into a step and back never resizes it.
- A popover's rows stand on its own ground: no raised band under the line
  typed into or under its list. The row Enter takes is the one marked.
- A list under a line typed into opens with nothing marked, so Enter acts
  on the line; `↓` marks the first row, and `↑` on it unmarks again.
  Hovering a row only lights it: the pointer resting there never changes
  what Enter does.
- A choice that rarely changes is a field prefilled with the last answer
  (`‹ Claude Code ›`, moved with `←` `→`), never a step of its own:
  the common case is the one question and Enter. Its arrows are its keys.
- A new agent's launch overrides open on the selection the last new
  agent on that harness launched with, checked, safety-weakening flags
  included: the operator manages what they use, and a flag used on every
  launch is never checked again by hand. Secret-looking variables stay
  out, and the foot counts what the launch carries before any view of
  the list is opened.
- That history is a list of choices, one row per value, never per
  bundle of them: the overrides list holds each flag or variable once
  (`◉ --model opus ✕`), the ones added first, then the ones used lately,
  `◉` when this launch carries it and `○` when not. Unchecking never
  takes a row off the list; only its close mark against the end does,
  leaving it out and forgetting one used before. Space
  switches the row marked (and is typed when none is), Delete is the
  close mark, Enter still answers the whole question (`new`), and the
  foot names space and Delete only while a row is marked (`space toggle
  · delete forget`, `remove` for one only added).
- A popover's foot names its keys and nothing else: the keys that act on
  what is in front at its start, two of them where there are three, and
  one against its end, the way out of it: `esc close`, or, in a popover
  with views, the way to the other view (`enter new · ←→ harness` …
  `alt+→ overrides`). What stands against the end gives way, whole, when
  the keys at the start need its room.
- A popover's views are walked with `alt` and the sideways arrows
  (`alt+→`, `alt+←`), as `alt+↑`/`alt+↓` walk the agents: the bare arrows
  keep their job in the view, and a key drawn with a modifier spells its
  arrow as a glyph (`alt+→`). A key whose job
  changes with the state is named by what it does now, from the same
  answer the key acts on (the overrides step's Enter: `new` on an empty
  line, `take` with a completion marked, `add` otherwise).
- `Tab` in a line typed into completes, as it does in a shell; it never
  takes another job there. What Enter acts on is already on screen, in the
  field and the row marked; a sentence repeating it crowds the keys out.
- A popover is as wide as its rows need and no wider.
- A listing row says what is known about its entry against its end
  (`space · main`, `git`), never in a column of its own.
- An agent's caption row leads with its project, by the operator's label
  for it when there is one, in every space, in the
  column's quiet hue, and ends with its harness in the
  trailing column. Only the harness takes the row's lit caption token
  (`caption_color`), never a fixed colour and never the whole line.
  The harness is drawn only in the space in front; a space behind says
  where its agents work and nothing more.
- A name too long for its row is cut at its end (`uze-audit-20…`), on
  every row of a list, the selected one included; a path is cut at its head
  (`…/projects/uze`). Never in the middle.
- A click anywhere inside a popover keeps it open; only a click outside it
  dismisses it.

**Closing:**
- Esc closes everything. A modal says so in one place: `esc close` at the
  end of its header row, a key like any other (lit under the pointer, a
  click on it is Esc), never a mark on its border and never a key in its
  footer. Every modal is `widget::modal::Modal`, the manage modal's shape:
  a header row (title, `esc close`) over a hairline, the body, and a
  footer row (the keys that act on the body, each a target) under a
  hairline. A modal that draws its own frame is the inconsistency this
  widget exists to end.
- A drawer says so nowhere: its closing is a bare `x` at the top right,
  with no label. An extension's drawer and overlay wear it too, drawn by the
  host on the card's top hairline against its corner (`─✕┐`), never a
  cell in from it, whatever it declares: no surface is closed by
  Esc alone.
- A step opened inside a dialog (everything a row asks for, in the list's
  place) goes back before it closes: its heading starts with `‹`
  (`Symbol::StepPrevious`) and is a target, and the bottom border names
  esc "back". Esc on the first step closes.
- A surface's own foot (the overview's) is different: it is the keys that
  act there, so it names Dismiss by what it does in that state, "back",
  "cancel", "clear" or "close", and that word is a click target like any
  other.
- A drawer closes only on a click outside it. The exception is an extension's
  `drawer` slot beside a live pane, which is not modal: a click outside
  gives the pane its keys back and leaves it open; its bar item, its key
  or Esc closes it. Esc never leaks to the agent behind a drawer it
  belongs to: a floating drawer (over the pane) closes on Esc wherever the
  keys are, and a docked one closes on Esc while it holds them. Only
  beside a docked drawer the pane holds the keys of is Esc the agent's,
  which interrupts its turn with it.
- A click in a drawer moves the focus to it: the navigation keys and Enter
  are the drawer's from then on, whatever the pane was typed before, since
  the client cannot know what its program did with it. A key the drawer does
  not answer, a paste, a click elsewhere (a toast included), or another
  agent, view or question in front gives them back.
- No control, no key: an action of an extension's drawer answers its key, and is
  in the index, only while the drawer holds a control for it, and what types,
  edits or moves is never one's key. The row chosen in its list is the
  control of an action on rows the view names nowhere; a form is never one,
  since a key has none of its fields.
- Whichever holds the keys is visible: a drawer's hairline is the accent
  while it does, and at rest while the pane does. One the terminal has no
  room to draw holds none, not even a floating one's Esc.
- A drawer that takes what is typed says so on its own edge, since it has no
  hint bar to name Esc on: the accent hairline turns heavy
  (`drawer::Hold::Typed`) while one of its fields is typed into, and thin
  again when that ends. The weight changes, never a cell. Only one thing on
  screen ever looks typed into, and it is where the next letter goes.
- A question takes every gesture until it is answered, one a view asks
  included: nothing under its scrim answers a click, the wheel or the
  pointer passing over it. While one of uze's stands nothing else opens, and
  a toast's offer waits for the answer. One that has just come answers
  nothing for 300 ms (`arrival.rs`): what was pressed was aimed at what stood
  there before.
- What is drawn on top is what answers. A new layer is one line of
  `front::Layer`, which is both what the frame draws by and who a key and a
  press are for; never an order of its own in either place. The index is over
  the popups, a question over everything that is not one.

**Shortcuts:**
- Keep them few: group actions behind a context menu (`alt+.`) rather than
  adding specific keys.
- One modifier per family: extensions all use `alt`. But a global chord an
  extension suggests competes with the system, GPU overlays (NVIDIA takes
  `alt+z`, `alt+r`, `alt+f1`, `alt+f9`, `alt+f10` before a terminal sees
  them) and the harness in the pane (Claude Code pastes an image on
  `alt+v`): an example opens what it shows from a control the person can
  see, and leaves the global key for the person to bind on the Keys
  screen.
- Keyboard users must never lose a path.

**What is UZE's and what is an extension's:**
- Placement follows hierarchy: the tab strip holds UZE's own surfaces and
  the bundled extensions'; the bar under the agent area (the tab strip's
  mirror at the content column's foot) takes what any extension adds, and
  is the only place an extension may stand: the doors to its views and
  drawers, the items it draws. A bundled extension may use both. The bar
  is always drawn, since UZE's own door stands at its right end (the
  management modal's, `<mark> uze`, in every form of the sidebar, as
  the bar's one button: filled in the accent at rest (`Button::solid`, one
  column of air each side), lifted a little under the pointer; the one item of the bar that is not muted);
  an extension that is told nothing (it needs consent or enabling) draws no item of its own, since its reason is the same sentence for every one: the bar counts them in one warning (`<attention mark> N issues`, in the warning hue) beside the door, and its click opens the Marketplace on the first; the management modal's header is its tabs alone, since its name stands in the bar's door; items are parted by one faint dot with a space on each side (`text.separator`
  in `text.faint`), never a rule or a bare gap; what an extension
  adds fills it, and a bundled item with nothing to say (the review's
  comments) still draws nothing in it, never an empty cell. An item is
  the door of what it opens only while it is drawn: withheld, empty or
  with no room, it gives the surface its door back. UZE's own parts take
  their room before any extension's: the door, then the warning, then the
  restart. The two notices say less where the row is short
  (`<attention mark> N`, `↑ restart`) and are left out, never cut, where
  even that does not fit. Extensions share what is left, and a surface
  never loses its way in to another's width: narrowing turns the last
  items into doors, then cuts the doors from the last one to four columns
  of name, and only then leaves surfaces out, one at a time from the end. A bundled
  drawer has no door; its item opens it. Items
  stand three columns apart, counted from the columns each keeps, without
  its inset (which doubled the air). An item keeps the columns its content
  is measured at, never what it shows this moment: the pointer resting on
  it and a time growing a digit move nothing on the bar, no item, door or
  target.
- The workspace has two layouts, and no form between them: the sidebar,
  and the focused layout, which keeps to the agent. The sidebar's header
  ends in `«`, which enters the focused layout; there the top strip begins
  with `»`, which returns, and then the space in front and the agent in
  front as one control with a chevron (`uze › ✦ agent ▾`, a `!` after the
  space while another agent has finished). Pressing it opens the menu of
  agents: the sidebar's own tree in a card under the strip (the space as a
  header, its agents under it, and `+ space` at its foot), so choosing,
  renaming and creating are exactly the sidebar's. The menu floats and
  moves nothing, has one fixed width (the sidebar's widest) and one fixed height
  whatever the tree holds (it never
  resizes as a space folds), is pointer-only and binds no key (Esc is the agent's), though walking
  the spaces or agents with their keys shows it and it closes 1.2 s after
  the last such key (a terminal reports no key release), unless a press
  made it the operator's, is
  never remembered, closes on choosing another agent and on any press the
  workspace answers outside it. In the focused layout every dropdown (the
  menu itself, the new-agent popup, a context menu, the status catalog)
  hangs over a light veil on the agent's column, its strip and bar
  included: dropdowns, veil, agent pane. Both layers share one ground, so
  the veil only tells them apart and is much lighter than a modal's scrim. In the focused layout an error is a
  toast; the bar gains no hint of UZE's own, only the shortcuts declared.
- An agent's name lights (text colour only, no weight) under the pointer in
  the tree, in the sidebar and in the menu of agents alike, since one
  component draws both: it is how a row says it can be clicked.
- An extension's list in a sidebar section reads as the sidebar's own rows: no
  ground on hover or selection, its text held back at rest and lit in its
  own hues under the pointer or once chosen, as the tasks section is.
- An extension's section in the sidebar is drawn flat, its header its own
  title, as the sidebar's own sections are: no strip naming its extension
  above it. A band has no mark naming it either: a muted name
  at its end reads as a button. Whose it is belongs to the Marketplace and the
  inspector; a clash between extensions is resolved by id, never shown. A
  view and an overlay are headed by the title their extension
  gave them, a drawer by that or by what its view's header holds, muted, on no strip of its own: never the extension's id or
  its marketplace, which belong to the Marketplace, a
  consent and a question about what it would do to an agent.
- A release is said at two moments, once each. Installed and not
  running: the restart at the right end of the bar under the agent area,
  in the success hue as text with no fill (`↑ v1.0.0 · restart`), next to
  the door and ahead of every extension's item. Running after the restart: the sidebar's notice, its version and
  "see what's new", which opens the release's notes. Never the notice
  before the restart, and never "restart" in the sidebar.
- An extension has no standing line to say it has nothing to say: no "no
  notice yet" row at the top of the sidebar. What it notifies is drawn in
  the sidebar's notice, where a new release is, one notice at a time with
  its mark to put it away, ahead of the release's; a status row that has
  nothing to show takes no row.
- A surface whose extension is withheld (it needs consent, enabling here,
  or its update is held) says why in one row inset as a list's rows are,
  with `review` at its far end, and the whole row opens the Marketplace
  on that extension. A state the person can act on is never a
  bare warning they have to go find the answer to.
- Who vouches and who controls are two seals, as an editor's
  marketplace keeps them: `Bundled` for what ships inside uze and is
  never installed or removed (the built-in extensions, the `uze`
  plugin, whose Marketplace status word is `bundled`), `Official` for
  what uze publishes in its marketplace and the operator installs and
  removes like any other. A third party's wears neither. Only a bundled
  plugin refuses removal, and says why.
- One screen answers what can be had and what runs: the Marketplace. An
  extension is installed, allowed, enabled, set up, updated and removed from
  the card it was found on, with no change of screen. A menu of kinds and, under
  `from`, of marketplaces stands beside the cards, and across over them where
  there is no room. Nothing folds: one marketplace chosen narrows the cards
  and is what the drawer describes, its source and its actions, and with all
  of them each is a heading over its own cards.
- Where a thing stands is one word, the same on its card and at its
  drawer's foot, from one function of its kind (`status`): the card says the
  word and the drawer adds what it means.
- A choice of one is no choice: with one marketplace the menu has no `from`.
- A card's foot says the one thing its kind is chosen by: a plugin's counts
  what it brings (`3 skills · 1 agent`, leaving out what it has none of), an
  extension's names the places it takes (`view · sidebar`), and its drawer
  lights those places on a small map of the workspace. A project's
  recommendation is a mark on the card (`Recommended`), installed or not.
- What something needs and this machine lacks is named in its drawer with
  the command that brings it, typed into a shell by a click. uze never installs
  it on its own.
- Nothing to update says so: `Everything is up to date`, in the cards' room.
- An extension never writes an icon glyph either: it names one with `Icon`
  and the host draws it in the operator's glyph set, as UZE's own chrome
  names a `Symbol`. The check refuses a Nerd Font codepoint or a
  pictograph written loose in a view (`extension-icons`).

**Confirmation:**
- A destructive action is confirmed in a centred dialog with a scrim and
  Confirm/Cancel buttons, chosen with the arrows and Enter. Never an
  inline question in a foot or a row.
- In the space overview the dialog is its one question
  (`overview_question.rs`): add a case to `Asked` rather than a dialog of
  your own.
- A refusal the operator can get past says how: a key pressed long ago
  never blocks a send with no word of what to do. When UZE cannot tell what
  is on an agent's line, a bundled extension's send says so in the question
  it already asks, what it could do included, and goes on the answer. Text
  known to be there stays the operator's, and an extension's prompt is refused
  with what clears the line without asking a question no answer could
  satisfy. A prompt allowed for a day is refused the same way, the question
  about the day still asked since its answer outlasts the line.
- Never ask for Y/N.
- Enter is the primary action.
- Several things waiting on the same answer are asked in one dialog, a
  list to choose from (`Scope::Choose`), never a queue of dialogs; one
  toast says what was done (`3 extensions enabled`), never one each.
- A consent names what it asks about in its title (`Allow Focus to
  run?`), whose it is muted under it (`focus@uze`), one line of
  where it runs, then what it asks for as the same two-column table
  the workspace's offer draws (`Dialog::table`): never a paragraph per
  grant.
- A question is 60 columns at most. A list to choose from takes what its
  rows need, up to 96, its rows take the height left (4 to 14, then it
  scrolls), and the marked row's detail keeps a fixed height, so moving
  the cursor never resizes the dialog.
- Putting a question away answers nothing unless the question says so: an
  offer put away is made again the next time, never refused for good. What a
  project recommends is the one exception, and its dialog says so: what a
  confirmed answer leaves off is not offered there again, and the Marketplace
  still marks it. Cancel, the dismissing key and a click outside confirm
  nothing, and a step inside a question goes back to the one before.

**Skip choices with one answer:**
- With one harness, launch it directly.
- Open setup automatically when nothing is set up.

**Defaults and state:**
- Lists start on a sensible selection, such as the first file or the parent.
- When a child is selected, its parent keeps the accent.
- UI state (collapsed sections, navigation, widths) survives navigation and
  restarts.

**Forms are components.** Every value a person sets, on any screen, is
drawn from `widget::form`, the way a web app draws its inputs from one
component library: same anatomy, same states, same spacing everywhere.
Before drawing an input, find its component; when none fits, add a
`form::Control` (or a sibling component) there and use it, never a
control assembled at the call site. `form_inputs_are_drawn_from_the_form_components`
fails the build on an input's glyph named outside it.

- The components:
  - `form::Layout`: the label column, a control's width, a box's width
    and the row's room. `Layout::fit` sizes it to the labels; a screen
    with a fixed column states its own.
  - `form::key(label, state, Control, layout, lit)`: one key, its label
    with the keys' `❯` while they are on it, then its control. It answers
    with its line and each `form::Part` (`Decrease`, `Value`, `Increase`,
    `Option(n)`); the caller maps parts to its own hits.
  - `form::Control`: `Stepper` (a number between raised `−` `+`),
    `Choice` (a few options side by side, the chosen one in the accent;
    in a box when they do not fit), `Boxed` (a typed value in a recessed
    box), `Combo` (a box with the mark that says a list opens: only when
    one does), `Typing` (the box being typed into, its caret), `Add`
    (`+ add`, where a list's first entry would stand).
  - `form::check(on, lit)`: a row's mark in a list of choices, `◉` in the
    accent or `○` quiet, stronger under the pointer.
  - `form::heading`, `form::GROUP_AIR`, `form::KEY_AIR`: a group stands
    apart the settings way, never with a bar down its side: two blank
    lines above it, a ruled heading (`Preferences ───`), a blank line,
    then its keys with a line of air between each.
- Two inputs take text and they are not the same: a key's value is typed
  in its own recessed box (`Control::Typing`); a line typed into at the
  head of a list or a popover (a search, a path, a prompt) is
  `widget::Field`, with its underline that lights on focus. Both show a
  caret before anything is typed.
- Controls start from the label column, never right-aligned against the
  edge.
- What an extension's view declares to be set is the form too, drawn by the
  host: a `Select` is a `Choice` (a press on an option chooses it, through
  `NodeAct::Choose`), a `Field` its box, and the inputs of a `Form` share
  one label column.
- Numbers are steppers sized for two digits; a few fixed choices stand
  side by side, more go in a combo with its list; a list where several
  rows can be on is a list of `check`s.
- Files and branches come from a picker of real options.
- Settings autosave, and the save shows no toast.
- An extension's preferences are the form in its drawer, never a dialog
  of their own: every part a click target from the start (a click on an
  option chooses it). A click on a row, or `edit-preferences` in the
  action index, puts the keys on them; the drawer draws no Preferences
  button, which would only repeat its rows; a detail of fixed height at the body's
  foot, under a rule and out of the scroll, says the row's kind, range and default (`A number from 1 to 90 ·
  default 25`), or where a secret is kept, and the footer names their
  keys. ←→ step and save at once; Enter types in the row's own box or
  flips; Esc, or a click anywhere else, gives the keys back to the cards. 

## Feedback, state and timing

**The header says what is happening; a toast says what happened.**

The header:
- Shows work in flight only: one line, with a spinner and no clock.
- Shows *what* the work is doing, not only a spinner.
- Updates the moment state changes.

Toasts:
- Sit top-right, opaque, above everything, closable with `x`.
- Need a title **and** a detail: short, never truncated, never wider than
  their maximum.
- Appear only for something that happened. Never raise a toast for a
  no-op, a save, or an error flood at startup.
- Never for what the person already sees happen: a prompt typed into the
  agent in front stands in its pane, so "sent to agent" is said only of
  one typed into an agent out of sight.
- What an extension's action says while it waits ("Start a session…") is gone
  the moment its extension answers, on a view, a drawer or an overlay
  alike: it never stays on a foot after the action ran.
- A gesture with nothing to act on runs nothing and says so in a toast
  that names what is missing (`Copy hash did not run` · `select a row
  first`). It never acts on emptiness: a copy of empty text never reaches
  the clipboard.

**Problems with what a surface draws:**
- What is wrong with an extension's compile or save is `widget::banner`:
  a danger rule down its left, a `⚠` title that counts the errors (`the
  last save has 2 errors`), each error under it in a secondary tone. Never
  loose lines of red text.
- Over an extension's own surface it is cut to fit and takes at most half the
  room. On a screen that exists to say what is wrong (an extension's
  detail) it is `render_folded`: every error whole, folded across rows,
  in all the room its other content leaves.

**Timing:**
- The first frame is right. Nothing visibly settles, flickers, or shows one
  status and then corrects it a second later.
- Slow work runs off the render thread and survives navigation.
- Agent status never flaps.

**Notifications:**
- One discreet beep on completion, and it can be configured.

## Visual (TUI)

**Colour:**
- Every colour is a `Token`; content colour goes through `theme::content`.
- Colour carries meaning. Don't colour names for decoration, and don't
  spray the accent everywhere.
- A quantity is drawn in the heat ramp (`Heat0`…`Heat4`, `heat-0`…`heat-4`
  for an extension): one hue, brighter for more. Never stand the state hues
  in for amounts: info, success and warning in a row read as three kinds,
  not as less and more.
- The default theme (`dark`) is monochrome: a near-black ground, off-white
  text, a white accent, and hue spent only where it means something (the
  `State*` tokens, of which the warning gold is the workspace's own).
  Markdown is "clean, not a rainbow".
- Ground overlays are neutral grey, **never green-tinted**.
- What weakens safety or switches something off (a flag that skips
  permissions, one that turns delivery off) is drawn in
  `Token::StateWarning` on every row that carries it, its words in that
  hue and no glyph beside them: where a row has only two states, the
  default and the warning, the hue says it alone. Its detail says what it
  gives up in the catalog's own words. Those words are what is lost, a
  noun phrase the detail's verb completes (`-c turns off uze's own value
  for this key`), never a sentence of their own.
- A table's status column: the danger and warning hues for what is
  wrong, a held-back tone for what nobody uses, and the success hue for
  every row that is sound (the operator kept the green over a neutral
  tone). Each status says one thing (`in use` for a resource used and
  sound, `ok` only where uses are not counted), never one word answering
  two questions.
- A focused or selected container gets a subtle, slightly darker overlay.
- The sidebar is transparent: only the space in front is lifted onto the
  panel, every other space stands on the column itself, and the row in
  front wears `SurfaceSelected` like every other list, never a trace of
  the accent.
  A drawer or card must stand out from the base ground.
- Light mode and adaptive themes must colour everything, extensions and
  harness panes included.

**Emphasis:**
- Show emphasis by colour (accent or light text): no bold, underline,
  arrows or vertical bars unless asked.
- At most one item in the sidebar is white and bold.

**Alignment:**
- Content's left edge lines up with its title.
- A selection container is inset one column on each side and centred on
  its parent.
- Never double an indent. Columns line up across rows.
- A column of marks and words (a status) stands against its left edge,
  so every mark lines up whatever the word's length; a figure stands
  against its right. The two never touch: a status column keeps two
  cells of air after a figure.
- Check every edge before handing back: "desalinhado" is the most frequent
  visual correction.

**Spacing.** One cell of air is the norm: nothing cramped ("colado"),
nothing loose. The settled specifics:
- No empty line at the top of a surface. An extension's drawer is headed by
  its header, one row or none, and what it draws starts on the next,
  snapshots included; a header with nothing in it has no row. Its foot
  keeps one row of air.
- A rule under a section or menu title, then one blank line before its
  items.
- A blank line between column headers and rows, and above a drawer's
  buttons.
- Lists are tight. Label and value are never squeezed together.
- In a form whose keys have a blank line between them (Settings), a
  group heading has two above it, so the groups read apart.
- Add space only where it was asked for. Padding the whole drawer when the
  top was meant is a regression.

Whether options get blank lines between them has gone both ways. Show the
operator rather than assume.

**Chrome:**
- Dividers are thin, dim and one colour. Use few separators: inside a line
  separate with ` · `, not more bars.
- No heavy frames. No small caps: never for a title, a label, a badge or
  a hint.
- Glyphs say something and are all the same size. Nerd-only icons appear
  only under the nerd scheme.
- The default set keeps the glyphs it shipped, icons and status marks
  alike, even where a default terminal font lacks one and the terminal
  draws it from a fallback font (Cascadia Mono, Noto Sans Mono and
  Consolas lack `✓ ↗ ⇧ ⎇ ⧗` and most pictorial icons; Geometric Shapes
  `● ○ ◉ ▲ □ ◷…` is the one block all of them carry at one size). The
  operator tried a stricter set, blanking what the fonts lack, and took it
  back as too large a change for no complaint: a change to a default glyph
  waits for one, and is measured in those fonts when it comes. The one
  exception is `review.comments`, blank in the Unicode and ascii sets: the
  review's bar count names what it counts (`1 draft`, `2 answered`), and
  only the Nerd Font set leads it with a mark. It is UZE's own symbol, so
  the icons an extension names (`icon.*`) each draw in every set. A task
  state still gets a `Symbol` of its own (`task.published`,
  `task.delivering`, `task.delivered`, `task.shelved`), so its glyph can
  change without repainting an arrow, the ellipsis or the menu.
- A blank icon (a name nothing knows, a theme that leaves one empty)
  takes no cell and no gap, in a row, a box or a stack, unless it was
  given room of its own (`min-width`, `grow`).
- The spinner is `Symbol::StatusWorking`, whose frames the theme declares
  (a small star pulsing, in the default theme); the CLI's is
  `progress::spinner`. Never hand-pick frames.
- The creatures are the `bits` built-in extension, on by default and
  switched like any built-in (the Marketplace, `uze config
  extension bits off`, `[extensions] bits = false`). What a
  creature does (its poses, stories and greetings, a pure function of
  seed, mood and tick) is the extension's, in
  `uze_extensions::bits::story`; how it looks is the host's renderer,
  `widget::avatar`. Switched off, an agent row is exactly the row before
  the creatures: the status dot, then the name and the caption in their
  old columns, padded with `row::pad_to`, and no clock turning for a
  greeting or an unseen completion, whose status dot says it still. The
  switch is live: a greeting in flight ends with it, and switching back
  on greets nobody for a selection already made.
- An agent in the sidebar's tree is a creature (`widget::avatar`), five
  columns by two rows, standing between the tree's status dot and the
  agent's name: the tree's own columns (gutter, branch, dot) are exactly
  where they were, and the creature only pushes the name along. The first
  row beside it is the name, the second the project and harness. It is
  composed from quadrant glyphs (`▘▝▀▖▌▞▛▗▚▐▜▄▙▟█`), each cell two by two
  pixels, so the item is a ten-by-four picture whose pixels are half a
  column by half a row: fine enough for rounded corners, ears, claws,
  legs and arms, where whole-cell half blocks read as coarse rectangles.
  The silhouette fills the top three pixel rows and the fourth is always
  air, so a creature never touches the agent below. A cell holds two
  colours, so the cells the eyes move through (pixel columns 2 to 7 of
  the top cell row) are whole body in every shape, and the shapes differ
  in their corner columns and their bottom row; a test holds every pose
  of every shape to two colours a cell. A cell's ground is its own
  background and an eye cell's ground is the body, so the row is padded
  with `row::pad_under`, which keeps a span's own ground; `row::pad_to`
  would erase the body around every eye. The id picks the hue (the
  theme's bright ANSI colours) and the shape.
- The eyes take the ink that shows on the body: cream (`text.primary`)
  on a dark one, a dark shade of the body's own hue (`DARK_EYES`) on a
  light one, chosen after the idle veil. Never the sidebar's one bright
  ink (`text.bright`) and never flat black, which the operator rejected;
  a test holds the contrast on every body. Brows share the eye colour; a
  blush flushes the whole body toward a pink (`theme::leaned`).
- The creature's face has two styles (`bits::Face`). The quadrant face
  (`Face::Blocks`) is the look and the default. An expressive beat that
  stays legible in dots (the tantrum's blush, the hop's beam, a wink, a
  stare, a smiling greeting) may show a braille face (`Face::Dots`): the
  three middle cells of the top row keep the body as their background and
  carry braille dots in the eyes' ink, a block six dots by four, with a
  grin, a smile behind shut eyes, a shy mouth or none. The dots are few
  on purpose: a scowl with brows and a clenched mouth, and a surprise
  with a round "o", were an unreadable crowd, so those two stay in
  quadrants. It is rare so that it stays a surprise: a story asks for it
  per beat in its data, and a window grants it on one roll in three,
  never in two stories running. Crouched, the face is hidden and the
  blocks stay. The first cell of the top row is never a face cell, so a
  creature's first column always reads as a block glyph.
- The creature's motion is the working agent's, because only a turning
  clock can move it: a working creature runs short micro-stories (a
  sneaky glance, a double take, a tantrum that deflates into a blush, a
  wink it pretends never happened, a think looking up) at random on the
  activity clock, a pure function of its id and the tick, with long
  neutral stretches between so the gags stay rare enough to be funny and
  no two creatures move in step. The stories are dealt like a shuffled
  deck, so the same one never runs twice in a row, and a side a story
  played to is seldom drawn twice running: repetition reads as robotic.
  One that finished unseen hops and flutters its eyes on the same clock.
  A resting creature (selected) is still and open-eyed and an idle one
  asleep with its eyes shut: nothing redraws an agent at rest. The one
  exception is the greeting when an agent becomes the selected one, and
  only when the selection changes to it: it greets for a few beats while
  the clock turns for that greeting alone, then rests open-eyed. Each
  selection greets differently (a serial on the model, hashed with the
  id, picks one of many variants, its beat lengths and its side), always
  within `GREETING_TICKS`, and every variant closes on a neutral
  open-eyed tick.
- The animated star is the agents' alone. A shell running a program wears
  `Symbol::StatusRunning` (`▸`, still) in `state.success`, selected or
  not: the runtime knows a shell runs something, not that it is producing
  output, so nothing about it pulses. When that program ends in a tab the
  operator is not on, the tab wears `Symbol::StatusCompleted` in
  `state.success` until it is on screen, as an agent's finished turn does.

**Drawers.**
- A drawer's title is the name the list shows (`Linked files`), never
  the key it is stored under; the kind line above it is one word
  (`setting`, `memory`).
- A setting's drawer teaches: what it decides, each option with what it
  does (the default marked `· default` on its option, not a row of its
  own), and an `example` of how a project writes it.
- A manage drawer is a key/value grid, never a label over each value:
  keys in the shared column (`view::FIELD_KEY_WIDTH`), muted, values
  beside them hanging under their own first row. A list of named things
  (grants, programs) is a table under a section label, names in
  `TextCode` in a column as wide as the longest, what each means beside
  it. It reads what the extension is, what it may reach (grants,
  programs), then what is set: its preferences, drawn as the form
  (**Forms are components**). A body longer than the drawer scrolls under
  the wheel with the standard scrollbar in the drawer's margin, and while
  the keys are on the preferences it moves only as far as the row they
  are on needs, never under a pointer at rest. What the foot
  already says (enabled everywhere) is not said again in the body, and
  the foot's note is left empty when the headline says it all.
- A path beside a label stays on one line, cut at its head.
- A section's status line is short and in a quiet tone
  (`worktree copy · applies once delivered`); the accent hues are for
  state that is changing.

**Declutter.**
- Nothing redundant: a hint the footer already shows, a branch the
  timeline already shows, a label repeated in three places.
- The space overview has no title row: the agent's name is already its
  tab's, the sidebar's and the first section's (the operator took the
  `Agent <name> <path>` line off). Where the agent works is the one thing
  only it says, muted at the section bar's far end, cut at its head and
  left out before a section loses room.
- Details go in the drawer, on selection.
- Counts are minimal (`1/5`). There are no raw logs in the UI.

**Empty states:**
- A list inside a popover that has nothing to show (no directory
  matches, no overrides used before) says so centred in the list's own
  room, across and down (`message::render_message`), never on its first
  row.
- The same holds while a line typed into wants a free value and so has
  nothing to list: what is said about it (the flag's summary, and under
  it, held back, that other users can read flag values) stands centred in
  the list's room, never floating on a detail row with empty rows around
  it (`message::render_statement`). A description keeps its length and
  wraps, centred, inside the message's measure with air at both edges,
  a part between ` · ` never split while it fits; a title stays short.
- Minimal: one centred short title, with an optional muted line.
- No hint bar, no stray esc, no empty sidebar slot.
- The drawer goes away.
- The same shape in every extension and section.
- A part that cannot be read empties its own section, never the screen:
  the section bar stays, and each section is gated on what it needs alone.
- A section that cannot apply where the agent stands is not on the bar,
  rather than on it and marked: outside a Git repository the overview is
  the agent's prompts and memory alone.

**Narrow widths:**
- Nothing clips the header, the footer or the first line.
- Text that is too long marquees (slowly, after a pause) or elides. It
  never cuts mid-word in a hint. An extension's cut line (`Text truncate`)
  slides only while the pointer rests on it, never on its own; at rest it
  ends in an ellipsis. Inside something the pointer presses (a list's
  row), the press wins and the line stays cut. `marquee=#false` keeps a
  line cut for good.
- Drop unimportant columns first and keep the drawer.
- No button is cut or left out for want of columns: a drawer's go on under
  themselves (`button_row`). A card that could not say its state in full
  takes the whole row, and a dialog's border drops its first keys, the moves
  over the list, before those that answer.
- Footers stay on one line, with the two key actions, the rest behind F1.

**Layout:**
- Reuse the shared shapes: a list with a drawer beside it, the integrations
  grid, the slotted top bar.
- A surface's header shows its capitalised name, muted, or what its author
  puts in the header's regions (a drawer's `title` and `trailing`), and
  nothing else of UZE's: never a strip, a second heading style or a
  statement about who made it, which the consent and the Marketplace
  say. Paths and branches go in the bottom decoration.
- On a header's row the control is the segmented one (`widget::segmented`):
  the row stands on the raised card, whose ground is the chosen chip's own.
  In a body, tabs are chips. Its first letter stands under the title's, its
  last node ends at the row's inset, no button there is the accent one, and
  each has a key, since it can leave.
- What does not fit leaves a header in one order, whole: the title's end
  down to 12 cells, the quiet nodes from the last, the tabs around the
  chosen one (`+N` says how many), the title, the buttons from the last, and
  only then the chosen tab's end. What fits the room a wide one gave up
  comes back by rank (the buttons, the title, the other tabs and their `+N`,
  the quiet nodes), so no blank run is left that something could fill. Which stand is read from the row at rest: the pointer and the clock
  move nothing on it, and a clock past its cells (`9:59:59`, `99d23h`) is
  said by its hours or days instead of growing.
- A screen's figures about all it holds (the Overview's tokens per session,
  sessions, since when, last sync) stand at the foot of its menu's column
  on `SurfaceRecessed` with a `Rule` down its left and a row of air over
  and under them, never a framed box: a name and a figure per row, the names under the menu's labels
  and the figures under its counts: never a sentence beside the title,
  which narrower screens cut. The title keeps the short description every
  screen has (`Route::subtitle`), so no screen's heading stands bare. With too little height its rows give
  way from its head, the sections and the freshness staying.

## CLI output

**Minimal and structured, like bun, with one pattern for every command.**
Use the `src/progress.rs` helpers and never hand-format:
- `change_report`
- `change`
- `aligned_rows` / `aligned_groups`
- `key_value`
- `report_title`
- `success` / `warn` / `error`
- `next_step`

**Framing:**
- One blank line after the command and one at the end, never two.
- A notice gets a left rule with air above and below.

**Lists:**
- Anything that grows with the number of harnesses, skills or plugins is
  listed **vertically and aligned**, never in columns that overflow.
- Harness names are highlighted the same way in every command.
- A table of figures (sizes, percentages, counts) right-aligns its numbers
  under their headings, and every block of one report shares the same
  columns: `progress::figure_groups`. Two blocks aligned apart, numbers
  flush left, read as lists rather than a table (`uze usage`).

**Scope** is always reported (ADR 054).

**Errors:**
- `error:` plus a message a person understands, plus `→` a next step.
- No repeated warnings, and no internal vocabulary such as "shadowed" or
  "installed, but not delivered".

**Exit and progress:**
- Commands exit when they finish; nothing hangs waiting for ctrl+c.
- A long step shows what it is doing.

**Help:**
- Flat, grouped only by spacing and the `Command*` colours. Never add
  category titles.
- The root help's rows are named verbs. The shorthand `uze
  <plugin>@<market>` is `add` without its verb and appears only under
  Examples, never as a row of its own.
- Docs URL at the end. `uze` alone prints help.
- Examples show the command and its output, with room between them.

## Words

- Every UI and CLI message is in English.
- Write short and direct, not robotic, not literal, not poetic.
- Name the thing, not the mechanism. User-facing status is never technical.
- A project resource that reaches a harness says only who delivers it:
  `Native` (the harness reads it) or `Delivered` (uze brings it, through
  the shim, the rules engine or its plugin), never the mechanism ("Inside
  the workspace", "Rules engine", "Plugin") nor the brand ("Via uze"). The
  drawer's own groups already say where it is. One that does not reach it
  says why in one word a person can act on: `Run uze setup`, or `Blocked`
  when a file of the operator's holds the path uze would use (`uze doctor`
  names the file).
- A status shows the state, not the history that produced it: provisioning
  reads `Verified`, never `Verified (Update)`, which reads as an update
  waiting beside a version.
- Use the present tense for actions ("send", "install"), lowercase labels,
  and punctuate status words the same way everywhere. An extension's clickable
  controls follow the core: its buttons, tabs, switches, a form's submit and
  the doors to its surfaces are drawn lowercase by the host, whatever the
  extension wrote. Everything else it draws (text, headings, badges, a
  choice's value, its data) keeps the case the extension gave it.
- "uze" is lowercase, and a sentence shouldn't start with it.
- Don't claim more than the product does, and don't repeat a claim
  everywhere.
- Prompts UZE writes into a project are generic and never mention uze.
- Don't show the plumbing: no briefing paths or migration chatter.

## Before handing back

Answer each of these. A "no" is a fix, not a note in the report:

1. Does every hint, button, chip and row I drew answer a click exactly as
   its key does, in every state, typing included? Is there a click == key
   test for it?
2. Does everything clickable have a hover? Does the hover change only the
   colour, keeping the word's weight?
3. Does it match the nearest sibling surface's structure, spacing and
   alignment? Did I check edges against the title?
4. Is every colour a token, every glyph a `Symbol`, every piece of chrome a
   widget, every input a `widget::form` component?
5. Did I check it at a narrow width, in an empty state, in light mode, and
   with long text?
6. Does each toast have a title and a detail, and is it about something
   that actually happened?
7. CLI: does it use the progress helpers, list vertically, frame with
   single blank lines, and report scope?
8. Is every word short, in English, and not technical?

`TestBackend` tests (`src/ui/**/tests`) prove what a screen says. Exercising
a change by hand in the real TUI (`make install`, then `uze workspace`) is the
operator's job before they validate it. Don't claim it works from tests
alone: "faça um teste real na TUI, teste input por input". When a change
touches a recorded flow, the GIFs need recording again (`tui:record`).

## Keeping this skill current

This skill is only useful if it holds every rule the operator has settled.

- **When the operator corrects anything visual, UX, DX or wording,** add the
  rule here in the same change as the fix. Write it as a directive, in the
  section it belongs to, and replace the old rule if it contradicts one.
  Don't log it as an anecdote.
- **When a rule becomes enforceable,** move it into code: a widget, a
  `#[must_use]`, a layering rule, an affordance test. Leave a one-line
  pointer here. A rule the build enforces cannot regress.
- **When you add a widget, token, symbol or progress helper,** update
  [vocabulary.md](references/vocabulary.md).
- Don't leave a rule here that the code no longer agrees with. Fix one or
  the other.
