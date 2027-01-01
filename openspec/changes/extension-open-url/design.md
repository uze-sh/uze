## Context

See proposal.md for why. What the code does today:

- **Grants.** `Grant::Net(host)` (`crates/uze-contract/src/manifest.rs`) is
  parsed by `is_host_name`: a lower-case DNS name, exact, with no scheme,
  port, path or wildcard. Consent keeps grants as the words a manifest spells
  (`crates/uze-workspace/src/extensions/consent.rs`), and `judge` holds an
  update whose words are not a subset of the accepted ones. A manifest that
  wants anything needs consent (`needs_consent`), but a **fixture** source is
  answered whether or not it was given (`runner.rs`, `answer_unnoted`), so an
  extension not allowed yet may still be drawn.
- **Actions.** `Does::Clipboard` and `Does::OpenPath` each need a fixed
  grant. A hit, a command or a key reaches `DeclaredExtension::act_with`
  (`declared/action.rs`), which resolves the template and answers an
  `Outcome`. The host follows it in four places: `follow_surface`,
  `follow_chrome`, `follow_drawer` and `follow_overlay`. What a script
  answers is an `Envelope`, which has no member that opens anything. But
  `Extension::absorb`, which takes an answer, returns the same `Outcome` a
  gesture does.
- **Cleaning.** `Clean::label` strips and cuts at 256 cells. Right for what is
  drawn, wrong for an address: a cut address is another address.
- **Opening a page.** UZE already does it for its own links:
  `open_in_browser` in `src/ui/worker.rs` tries `$BROWSER`, then
  `uze_platform::desktop::URL_OPENERS`, as one argument with every stream
  closed, on a thread. The loop lives in the presentation; only the list of
  names is the platform's. Under WSL it starts `xdg-open` first, which is
  often installed there, declines, and is waited on for up to two seconds
  before `explorer.exe` is tried.
- **The frame.** ratatui 0.30 writes each changed cell's `symbol()` as it is.
  Every frame passes `settle_controls` (`src/ui.rs`), which takes control
  characters out of every cell. There is no OSC 8 anywhere. A `Cell` may
  declare its width (`CellDiffOption::ForcedWidth`), made for a symbol that
  holds an escape sequence.
- **The mouse.** The client captures it (`EnableMouseCapture`), so a plain
  click reaches UZE and never the terminal's own links.
- **The keyboard.** `extension-view-keyboard` (in flight) gives views,
  drawers and overlays one ring of controls that the arrows walk and Enter
  presses. Headers, sections, status rows, bands and bar items are not in it.

## Goals / Non-Goals

**Goals:**

- One judge and one type for every address an extension leads to.
- What may open a page is decided by what the compiler lets be built, not by
  each handler remembering.
- A link works the same in every terminal; OSC 8 adds to it.

**Non-Goals:**

- Protecting a person from the content of a site they allowed.
- Knowing whether the browser showed the page: an opener is handed the
  address, and that is all that can be known.
- Moving `fetch` onto the new validator (Open questions).

## Decisions

### D1. One grant per host, `open-url:<host>`, spelled as `net:<host>`

`Grant::OpenUrl(String)`, parsed by the same `is_host_name`, listed, recorded,
compared and re-asked by the code that does it for `net:`. Its meaning on the
consent screen: "opens this site in your browser, when you press it". No port
and no wildcard, because `net:` has neither.

Argued out:

- **One `open-url` with the hosts listed elsewhere**: the consent record
  compares words, so a host outside the word could change without asking.
- **`net:<host>` covering both**: reading an API and showing a page are
  different hosts in practice (`api.github.com`, `github.com`) and different
  things to agree to. `net:` lets a script send data unattended; `open-url:`
  acts only when pressed.
- **`*.example.org`**: on a host that lets its users name subdomains, the
  wildcard names nobody in particular. An author lists the hosts.

### D2. The template begins with `https://`, and its literal host is checked

The scheme is written by the author, never filled. Where the host is written
out too (everything between `https://` and the first `/`, `?` or `#` holds no
reference), `plugin check` and the editor compare it with `wants` and name the
missing grant at that line. Where the host holds a reference, the check asks
for at least one `open-url:` grant and the rest is D3's, when the address is
finished.

A grant no `open-url` or `href` uses is a warning, not an error: a composed
tree (D9) may be what uses it.

A reference is filled as it is, with no percent-encoding. Encoding would break
a field that holds `a/b` on purpose, and the two cannot be told apart. A
script that needs a value encoded encodes it. So data chooses the path and the
query, within the host the person allowed.

### D3. One validator, on the finished string, giving the one type that opens

`uze_contract::WebAddress` has a private string and one constructor,
`WebAddress::read(text, hosts)`. It is not `Deserialize`, so no answer and no
compiled view can hold one. It refuses, in this order, each with its own
variant of `AddressRefused` and its own sentence:

| Rule | On |
| --- | --- |
| over 2,048 bytes | the raw text, and again what the parser gives back |
| whitespace, a control character, or anything `clean.rs` calls invisible or bidirectional | the raw text |
| a backslash | the raw text |
| does not begin with `https://` followed by a host | the raw text |
| `@` or `%` before the first `/`, `?` or `#` | the raw text |
| not a URL | `url::Url::parse` |
| a port | the parsed address; the default one, written, is accepted |
| not a granted host | the parsed host, lower case and in its ASCII form, against the grants |

The address opened, shown and written to the terminal is the parser's own
serialisation, never the raw text, so what was judged is what is used. The
parser percent-encodes what is outside ASCII, so a `WebAddress` is printable
ASCII throughout.

The rules on the raw text are not redundant. `url` follows the browser
standard, which repairs: it drops tabs and line breaks, trims spaces, reads
`\` as `/`, accepts `https:host` and `https:///host`, and decodes `%2e` in a
host. Measured with `url` 2.5.9. Each of those would let an address read one
way in the data and go another way, so they are refused, not repaired.

2,048 bytes because VTE and iTerm2 drop a hyperlink over 2,083 bytes, and one
limit for both uses is simpler to know than two.

`url` is the Servo project's and already in the shipped binary through
`uze-core`. Naming it in `uze-contract` adds no crate and no C. The crate stays
pure data and pure functions.

Argued out:

- **A parser by hand**, as `uze-script`'s `host_of` is: good enough when
  `curl` parses again behind it, but here what parses next is a browser, and
  two readings of one address is the thing to avoid. Punycode by hand is not
  reasonable either.
- **Cleaning first** with `Clean`, as `clipboard` and `open-path` do: it would
  turn a refused address into an accepted one, and cut a long one.

### D4. The hosts come from the consent, not from the manifest

The engine judges against the hosts the workspace hands it: those accepted in
the record, for the place the surface stands in, that the manifest still
wants. Until it is told, and whenever the extension is not allowed, not
enabled there or held, the set is empty and every `href` is text. That closes
the gap Context names, where a fixture is drawn before consent.

Then the record is asked once more when an address is about to open, on the
thread that opens it (`Extensions::may_open(identity, place, host)` in
`uze-application`), because the set the engine holds is some seconds old. It
is the same two-step as `fetch`, judged in the script's engine and again in
`extensions/fetch.rs`. Nothing that draws waits on it.

Argued out: reading `manifest.wants` in the engine, as the clipboard's grant
effectively is today. What a file wants is not what a person accepted.

### D5. An opening can be built only from a gesture

- `uze_extensions::contract::Gesture` is a type with no fields to read, no
  `Clone`, `Copy` or `Default`. `Extension::hit`, `Extension::command` and the
  engine's `press` (a key or the action index) take one by value.
- `contract::Opening` is made by `Opening::of(gesture, address)` alone, which
  consumes the gesture. `Outcome::OpenUrl(Opening)` is the only way an address
  leaves an extension.
- `absorb`, `agent_events`, `agents`, `requests`, `pass`, `raw_input`, `view`
  and `section` are given no gesture, so they cannot return an opening though
  they share `Outcome`. `Envelope` gains no member.
- A gesture is made in one place, where the client turns a crossterm press or
  key into a command or a hit. Nothing in the type system stops another file
  of `src/` from making one, so the architecture suite does, as it does for
  `submit_notice` and the program runner.
- An action that asks first holds the address in `Pending`; the gesture that
  runs it is the one that accepts.

Since a gesture is consumed, one press makes at most one opening. That is the
rate bound of D6, held by the same type.

An action's second step (`then`) stays a prompt alone. A script that computes
an address answers it as data, for the view to draw as a link.

Argued out:

- **A flag on `Outcome::OpenUrl`, or a rule in the four `follow_*`**: a
  convention each new handler must remember.
- **Splitting `Outcome` into a gesture's and an answer's**: the same
  guarantee, but every built-in surface and every handler changes type to
  carry one new case.

### D6. One press, one page; `confirm` is the author's choice

The client keeps the address being opened. The same address pressed while its
opener is being waited on, or within a second of the press that began it, does
nothing, so a held Enter does not open twenty tabs. Another address is
another intention and opens.

`confirm=` is accepted, as on any action, and shows the whole address. It is
not required, and not recommended for a plain link: the person allowed the
host by name, the host is said while the link is pointed at (D11), and the
press is theirs. A question on every link would be answered without being
read, which is worse than none. A `confirm=` in an extension with no view has
nowhere to ask, as for every action today.

What remains, stated plainly: within an allowed host, the page is the data's
choice. If that site acts on a plain visit, or sends visitors on to another
site, a press can lead there. The path and query may also carry values the
extension holds to that host, as any link can. The consent names the host so
the person can judge that; UZE does not.

### D7. The opener is `uze_platform::desktop::open_web_page`

`open_in_browser`, the wait for a launcher and the guard on the scheme move
there, behind `mod imp` per platform, and `URL_OPENERS` stops being public.
It answers the opener's name, as now. `src/ui/worker.rs` keeps the thread. The
bundled surfaces use it unchanged, `http://` homepages included; an
extension's address has been through D3 by then.

| | First | Then |
| --- | --- | --- |
| all | `$BROWSER` | |
| Linux | `xdg-open` | `sensible-browser` |
| macOS | `open` | |
| Windows | as measured, D8 | `explorer.exe` |
| WSL | as measured, D8 | `xdg-open`, `sensible-browser` |

WSL is told from Linux at run time by `under_wsl()`, which the module already
has. Its Windows side goes first: a page for the person's desktop belongs in
the desktop's browser, and trying `xdg-open` first spends up to two seconds in
which the right to come to the front can be lost.

The address is always one `Command` argument or one API parameter. It begins
with `https://`, so no program reads it as a flag. An opener whose command
line is read by an interpreter (`cmd /C start`, `powershell -Command` with the
address in the text) is not a candidate. `$BROWSER` is the person's own
setting and keeps its `%s`; its list is split by the platform's own path
separator, since `:` cuts a Windows path in two.

Argued out: `wslview` (its project was archived in March 2025, as `worker.rs`
already records) and a crate such as `open` or `webbrowser`, which wrap the
same programs and choose their order for us.

### D8. Coming to the front is a matter of who asks, and is measured

Windows lets a process bring a window forward when, among other conditions,
it is the foreground process, was started by it, or received the last input
(`SetForegroundWindow`, Microsoft Learn). A server started in the background
meets none, which is the case #431 describes. UZE's client is better placed:
it is the program attached to the console the person is typing in, and Windows
Terminal tells its console host when that console is focused so that programs
in it may come forward (microsoft/terminal #12526, #12799, #12899). So the
opener runs **from the client's own process**, at once on the press, never
from the terminal server or any other background process.

That much is reading. Which call carries the right through to the browser is
not known from it and cannot be proven on Linux, so it is measured, in this
order, and the first that passes is taken:

| | Windows | WSL |
| --- | --- | --- |
| 1 | `ShellExecuteExW` in the client: one parameter, no command line | `explorer.exe <address>` from the client |
| 2 | `explorer.exe <address>`, as today | `rundll32.exe url.dll,FileProtocolHandler <address>` |
| 3 | | `powershell.exe` with a fixed command that reads the address from its standard input and calls `Start-Process` |

- **Where**: `make playground-windows` (Windows Sandbox) for Windows. For WSL,
  `make playground-linux`, a disposable WSL distribution on a real Windows
  desktop, since the Sandbox world sets up no WSL.
- **What**: twenty presses each with the browser closed, open behind the
  terminal and minimised, with Edge, Chrome and Firefox as the default. A
  script on the Windows side records the process that owns the foreground
  window two seconds after each press. A way passes with 20 of 20 in each.
- **Also**: each is given an address with `&`, `=`, `,`, `%`, `'`, `(` and
  `#`, and the address the browser received is compared with the one sent.
  `explorer.exe` parses its own command line, where a comma separates, so this
  decides as much as the focus does.
- The result is written into this section before the code is merged.

Argued out: a synthetic Alt key followed by `SetForegroundWindow` from a
resident PowerShell. It presses a key in whatever window has the focus, guesses
which window is the browser's, and keeps a process running. Windows' own
rules cover our case without it, as far as can be read. If all three fail on
WSL, the change ships with the best of them and the requirement goes back to
the owner; the workaround is not adopted by default.

The terminal's own link (D12) needs none of this: there the process in front
is the one that opens the page.

### D9. `href` is a property of `Text`, in the body of three surfaces

| Node | `href` | Why |
| --- | --- | --- |
| `Text` | yes | The words are the link, in a row, a table's cell or a paragraph |
| `Badge` | no | It says a state. As a link it would need a hover that no other badge has, and `Text role="…"` in its place reads the same |
| `Button` | no | A button names an action, and `open-url` is one. Two ways to say what a press does would need a rule for both at once |
| a list's or table's row | no | A row has `action` for the same reason |
| `Icon`, `Kbd`, `Image` and the rest | no | No words to read; an `Icon` beside a linked `Text` says it |
| `Markdown` | not yet | Its links are written by whoever wrote the document; drawing them is a question of its own |

It is taken in the **body** of a `view`, a `drawer` and an `overlay`, where the
ring of controls gives it a key. A header's controls must have a key of their
own, which a link has not; a section, a status row and a band have no focus;
a bar item that `opens` is one target whole. There, a `Button` or an action
with a key does it. What is refused now may be accepted later and changes
nothing already written.

In the catalog it is `("href", PropKind::Address)`, a kind of its own, so the
check, the editor, the schema, the reference and the composed-tree validator
each learn the rule from the kind and another node can take it by one line.

A composed tree (`output="view"`) may hold `href`: its value is finished text,
so D2 has nothing to check and D3 judges it. A resident script's tree may
not: a focused resident takes the raw pointer and keys, so a link there would
have no press of its own.

### D10. UZE opens a link; the terminal may too

The issue asks for OSC 8 as the way a link is followed. With the mouse
captured, a plain click never reaches the terminal, so the sequence alone
would draw a link that does nothing when clicked. A link is therefore a target
like a button: `Act::Link { address }`, pressed through `NodeAct::Press`,
registered where it is drawn (one rectangle a row when it wraps) and before
its row's, so the click is the link's. It is a stop of the ring, known by its
node and its item, and Enter presses it.

The address is bound with the view and carried by the `Act`, so what was
named (D11) is what opens, even if an answer arrives between the two.

Over that, the terminal's own gesture works where it has one that passes a
captured mouse, commonly with Shift held, along with its preview and its "copy
link". It is the faster path, and the only one over SSH (D14).

An `open-url` action needs nothing new for the keyboard: its key, its button
in the ring and the action index are the ones every action has.

At rest a link is in the secondary tone, or the author's `role`; under the
pointer or with focus it is bright and underlined. That is the design system's
rule for a line that opens something, and the one place it allows an
underline. Nothing moves, so no width is taken by a mark.

### D11. The host names the site, where the host speaks

A link shows the author's words and hides where it goes, so the surface's
notice says it while the link is pointed at or focused: `opens gitlab.com`.
That is the far end of the footer in a view and an overlay, and the bottom
edge in a drawer (`open_notice`, `dock_notice`), none of which an extension
can draw on. It gives way to a notice already standing that a press raised.
The same is said of a button or a row whose action is `open-url`, since a
label hides it as well.

It is the parsed host in its ASCII form, so a name in another script reads as
`xn--…`. The path is left out: it is long, it is the data's, and the host is
what the person agreed to.

After the press a toast says `opening in your browser` with the whole address,
attributed to the extension, as a copy's does.

Argued out: drawing the host after every link's text (`!1887 (gitlab.com)`),
which doubles the width of a list whose links all go to one place; and only in
the toast, which is after the fact.

### D12. The sequence is written last, from three things

`src/ui/hyperlink.rs`, called by `TerminalSession::draw` after
`settle_controls`, is the only writer of OSC 8. For each cell of a link it sets
the symbol to

```
ESC ] 8 ; id=<number> ; <address> ESC \  <glyph>  ESC ] 8 ; ; ESC \
```

and the cell's `ForcedWidth` to the glyph's width, which is what ratatui has it
for. Three things go in: constants, a number the client counts, and a
`LinkAddress`. That type is made only from a `WebAddress` and only when it
holds no `;`. A `WebAddress` is printable ASCII (D3), so ESC, BEL, the C1 forms
and `;` are not among the values the type has. The glyph has just been through
`settle_controls`. Since the pass that strips controls runs first and over
every cell, nothing else can put a sequence there.

A link whose address holds `;` keeps its click, its key and its name, and goes
without the sequence.

Each cell carries the whole sequence. ratatui writes only the cells that
changed, in any order, so a sequence opened in one cell and closed in another
would be left open by a partial update. The `id` is what tells the terminal
that the cells are one link. A link that changes only its address changes its
symbols, so it is written again; one that is gone is overwritten by plain
cells. The cost is at most 2 KiB a cell, paid once when the link appears and
again when it changes; a test bounds a screen of sixty links.

Argued out: a wrapper around the backend holding a map of links beside the
buffer. It would write less, but ratatui would not see a link whose address
alone changed, and the map would have to be kept in step with the buffer.

### D13. Only what is still the link's own cell carries it

The painter notes each link's cells as it draws them, with what it drew, as
`graphics::Placement` does for pictures. The last pass keeps a cell only if its
glyph, colours and modifiers are still those. So a menu, a toast, a scrim or a
drawer over a link takes the link away with the text, and no surface has to
know about links to cover one.

- **A drawer over an agent's pane** is drawn into the same frame, so it needs
  nothing special: its link's cells are the client's.
- **The terminal server** never sees the sequence. It reads what the panes'
  programs write, and its `RenderCell` carries no hyperlink, so a link an
  agent prints is unchanged by this: text, as today.
- **UZE inside another multiplexer** passes, drops or ignores it according to
  that program; D14 covers each.
- **Copying** a selection asks the extension for its text, never the frame, and
  the sequence is added after everything that reads the frame.

### D14. No detection, and nothing lost without it

There is no way to ask a terminal whether it supports OSC 8, and one that does
not must ignore the sequence and show the text (the OSC 8 specification). A
list of terminals by name would be wrong the day after it was written. So it is
always written. The link does not depend on it: its look, its click and its key
are UZE's.

`TERM=dumb` and a redirected output never reach the workspace client, and
tests draw into a buffer.

Over SSH the opener would look for a browser on the far machine, which
usually has none: the toast gives the address and says so. There the
terminal's own link is the way through, as it runs where the person sits.

### D15. What an author sees, and how it is tested

- `plugin check` and the editor: D2's refusals, D9's, and completion of
  `open-url` beside the other actions, of `href` on `Text`, and of the hosts
  already in `wants` after `https://`.
- The harness judges with the hosts of the manifest, as if the operator had
  accepted them, and starts no opener. A click or Enter on a link, and an
  `open-url` action, are recorded with the finished address, and the inspector
  shows a link's address or the reason it is text.
- In the journeys' world the opener is replaced by naming one: a world that
  says `browser: recorded` gets `BROWSER=journey-browser`, a stand-in put on
  its `PATH` the way the harness stand-ins are, which appends its arguments to
  `{world}/opened.jsonl`, one JSON array a start. The journey reads that file.
  It uses the way a person names their browser, so the code under test has no
  branch for tests. It does not cover D8, which is measured by hand.

### D16. The showcase gains a third extension, `links`

`showcase` and `surfaces` want nothing, and the catalog promises they draw as
soon as the plugin is installed. A grant would put both behind a consent. So
the pair lives in `plugins/showcase/extensions/links`: one drawer with a list
of references as links, and a button whose action opens the chosen one,
wanting `open-url:uze.sh` and nothing else. The page gains a **Links** section
with a recording for `href` and one for `open-url`, and says this one asks.

`tests/architecture/component_catalog.rs` counts nodes, and no node is added,
so it would not notice a missing link. It gains a test that every kind of
action in `Does::NAMES` the showcase can run unattended, and every property of
kind `Address`, is shown and documented.

## Candidate ADRs

- What only a person may cause is carried by a type made from their gesture:
  the next effect of this kind, and every surface that answers one, follows
  the shape chosen here.

## Risks / Trade-offs

- [A site the person allowed sends them on, or acts on a visit] → stated in
  D6; the consent and the notice name the host.
- [The terminal's own link opens without asking the record again] → it is
  drawn only while the host stands accepted, so the gap is the age of the
  last frame.
- [Which opener brings the browser forward is unproven] → D8 measures before
  merging, and tells what happens if none does.
- [Every implementation of `hit` and `command` gains a parameter] → four
  built-ins and the engine, changed in one commit with no behaviour in it.
- [`Text` cells drawn identically by a surface over a link keep it] → the same
  glyph in the same colours reads as the link, and goes where the link goes.
- [`extension-view-keyboard` is in flight] → this lands after it. Without the
  ring, `href` would be a target with no key, and would not ship.
- [A `url` upgrade changes what it repairs] → the rules on the raw text do not
  depend on it, and the table test pins each.

## Migration Plan

Additive. An older UZE refuses a manifest wanting `open-url:<host>` as a grant
it does not know, and a view with `href` as an unknown property, each with its
line; the reference says the version. `CompiledView` is regenerated by
release, so nothing enters `earlier/`. Reverting leaves such extensions refused
by the check and nothing else.

`system-context.mmd` gains the browser and the relation to it
(`uze agent artifacts check` draws it).

## Open Questions

Each has an answer above that can be built; what is asked is whether to change
it. None blocks the tasks.

- **May a template be data alone, `href="{url}"`?** D2 refuses it, as decided:
  no scheme from data. The issue's own example is written that way, and an API
  such as GitLab's answers `web_url` whole, so those authors must take the
  scheme off in a script to write it back. The finished address is judged in
  either case and a composed tree already hands one over whole, so accepting a
  lone reference would weaken no rule of D3; it would only lose the check's
  early answer about the host. Recommended: accept it. It can be added later
  without changing anything written.
- **`;` in an address.** D12 leaves the sequence off, as decided. The format
  has two separators and then the address, and its specification does not
  forbid a `;` there, so terminals may well accept one. Measuring a few would
  let it be written; few addresses have one.
- **Should `fetch` use this validator?** It has its own (`host_of`), stricter
  in places and with another limit. One judge would be better, in a change of
  its own.
