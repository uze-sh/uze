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
  closed, on a thread. It names them bare, so `PATH` decides what runs, and
  splits a `BROWSER` entry at every space. The loop lives in the presentation; only the list of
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
- Moving `fetch` onto the new validator. It has its own (`host_of`), stricter
  in places and with another limit; one judge would be better, in a change of
  its own.

## Decisions

### D1. One grant per host, `open-url:<host>`, in the family of `net:<host>`

`Grant::OpenUrl(String)`, listed, recorded, compared and re-asked by the code
that does it for `net:`. No scheme, port, path or wildcard, as there. Its words
on the consent screen: "opens in your browser when you press; the address may
carry what it reads". The consent speaks of a script only where a source or an
action of the extension is one: an extension that only shows links runs none.

Its host passes `is_site_name`, used for the grant and for the address:
`is_host_name`, the rule of `net:`, and three parts more:

- **At least two labels.** A single label is completed by the machine's own
  search list, so the name a person allowed would be one machine on one network
  and another on the next.
- **Not `localhost`, nor a name under it, nor an IP address.** What answers
  there depends on the machine and the network the person is on, so there is no
  site to agree to, and what listens there was not written with strangers' links
  in mind.
- **A last label that is not all digits and does not begin with `0x`.** The
  browser standard reads such a name as an IPv4 address.

A company's own host with a full name is granted like any other. `net:`
keeps taking `localhost`, a single label and an IPv4 address, which are
legitimate to request. It gains one part: a name that is a number in every
label is taken only as four decimal parts (`127.0.0.1`), since any other
spelling of an address (`127.1`, `0x7f.0.0.1`, `2130706433`) is not the word
the host is reached by.

An `xn--` name is granted in that spelling, and the consent says beside it "a
name in another script", without drawing it decoded. Two names that look alike
within ASCII are not told apart: the name is shown as it is, and reading it is
the person's.

Argued out:

- **One `open-url` with the hosts listed elsewhere**: the consent record
  compares words, so a host outside the word could change without asking.
- **`net:<host>` covering both**: reading an API and showing a page are
  different hosts in practice (`api.github.com`, `github.com`) and different
  things to agree to. `net:` lets a script send data unattended; `open-url:`
  acts only when pressed.
- **`*.example.org`**: on a host that lets its users name subdomains, the
  wildcard names nobody in particular. An author lists the hosts.

### D2. Two shapes of template: `https://` written out, or one lone reference

| Shape | Example | What the check can say |
| --- | --- | --- |
| a literal `https://` and what follows | `https://gitlab.com/{path}` | where the host is written out too, whether it is granted; where it holds a reference, that some `open-url:` is |
| exactly one reference | `{url}` | that some `open-url:` is granted, and what the extension's fixtures hold |

Nothing else: not `{scheme}://…`, not `{base}/x`, not a reference with a space
beside it. In those the author and the data each write part of what decides
where the address goes, and neither can be read alone.

The lone reference is there because an API answers a whole address (GitLab's
`web_url`, the issue's own example), and an author made to take `https://` off
in a script to write it back gains nothing: the finished address is judged by
D3 in either case. What is lost is the check's early answer about the host, so:

- the check says it in a **note** at that line ("the data chooses this address;
  only the sites granted open"). A note is reported and leaves the package
  clean, as the note on a head a size does not keep does;
- it still asks for at least one `open-url:` grant;
- it silences the warning about a grant nothing uses, since any may be;
- where the value comes from a fixture the extension ships, the fixture's
  addresses are judged by the real validator with the manifest's hosts
  (`declared/fixture_check.rs`, which already binds views to fixtures), and a
  refused one is reported with its rule.

**What remains**: among several granted hosts, the data picks which. The
person allowed each of them, and the notice names the one (D11).

A grant no `open-url` or `href` uses is a warning, not an error, and silent
when a source composes its view (D9).

A reference is filled as it is, with no percent-encoding. Encoding would break
a field that holds `a/b` on purpose, and the two cannot be told apart. A
script that needs a value encoded encodes it.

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
| does not begin with `https://` | the raw text |
| a port other than exactly `:443` | the raw authority: what stands between `https://` and the first `/`, `?` or `#` |
| credentials | the raw authority |
| not a site's full name (D1) | the raw authority, lower-cased, without `:443` |
| not a URL, or its host is not a `url::Host::Domain` | `url::Url::parse` |
| a host that reads another way once parsed | the parsed host against the raw one, byte for byte |
| not a granted host | that host against the grants |

The address opened, shown and written to the terminal is the parser's own
serialisation, never the raw text, so what was judged is what is used. The
parser percent-encodes what is outside ASCII, so a `WebAddress` is printable
ASCII throughout.

The rules on the raw text are not redundant. `url` follows the browser
standard, which repairs: it drops tabs and line breaks, trims spaces, reads
`\` as `/`, accepts `https:host` and `https:///host`, drops an empty user or
port, and in a host decodes escapes, folds characters to ASCII and reads
numbers as an address. Measured with `url` 2.5.9. So the raw authority must
already be the host name, and the parsed one must be the same bytes: whatever a
later version of the parser repairs, a difference is a refusal. A name in
another script is therefore written `xn--…` in the address as in the grant.

2,048 bytes because VTE and iTerm2 drop a hyperlink over 2,083 bytes, and one
limit for both uses is simpler to know than two.

`url` is the Servo project's and already in the shipped binary through
`uze-core`. Naming it in `uze-contract` adds no crate and no C. The crate stays
pure data and pure functions.

The property test over it uses a small seeded generator written in the test,
since the workspace has none and this change adds no dev-dependency.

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

**One judge.** Which sites stand accepted is the application's answer
(`Extensions::sites_accepted`), by the same weighing that decides whether the
extension runs at all: what was accepted against what is installed now, its
files included, and the confinement it was accepted under. The workspace gets it
with what each discovery reads and decides nothing of it; it only looks up where
the extension is enabled, as it does for every surface, and only in the place
found for the agent in front: while that is still being found, there are no
sites and nothing opens. An update held for a
reason that is no site's takes the links away too.

Then the record is asked once more when an address is about to open, on the
thread that opens it (`Extensions::may_open(identity, place, host)` in
`uze-application`), because the set the engine holds is some seconds old. It
is the same two-step as `fetch`, judged in the script's engine and again in
`extensions/fetch.rs`. Nothing that draws waits on it. An action that asked
first is asked about when it is accepted, not when it was pressed.

It **fails closed**. Its answer is one of: may open, not allowed, held, not
enabled here, undecided, could not be read. Only the first opens; each other is
a toast of its own. The wait is at most 500 ms, and a record that has not
answered by then could not be read: a page that opens seconds after the press
is one nobody is expecting.

Argued out: reading `manifest.wants` in the engine, as the clipboard's grant
effectively is today. What a file wants is not what a person accepted.

### D5. An opening can be built only from a gesture

- `uze_extensions::contract::Gesture` is a type with nothing to read, no
  `Clone`, `Copy` or `Default`.
- `contract::Opening` is made by `Opening::of(gesture, address)` alone, which
  consumes the gesture. It has `Debug` and `PartialEq` and no more.
  `Outcome::OpenUrl(Opening)` is the only way an address leaves an extension,
  and `Outcome` loses `Clone` (and `Eq`) for it: an outcome kept and followed
  twice would be one press and two pages. Nothing clones one today.
- An action that asks first keeps a `WebAddress` in `Pending`, never an
  `Opening`. The gesture that accepts makes the opening.
- `absorb`, `agent_events`, `agents`, `requests`, `pass`, `raw_input`, `view`
  and `section` are given no gesture, so they cannot return an opening though
  they share `Outcome`. `Envelope` gains no member.

**Where one comes from.** `src/ui/gesture.rs` has the one constructor,
`gesture::of(&crossterm::event::Event) -> Option<Gesture>`. It answers for the
left button going down and for a key going down, and `None` for everything
else: a movement, a drag, a wheel, a button coming up, another button, a key's
repeat or release, a paste, a focus, a resize. It stands in `src/` because
`uze-extensions` names no terminal library; the contract's own constructor
takes no event and is called from that one line. The type system does not stop
another caller, so the architecture suite does: no other non-test code of `src/`
**or of `crates/uze-extensions`** makes one. The author's harness builds real
terminal events and goes through the same function.

**How it travels.** The client makes it once for each event, keeps it on its
model while that event is routed and drops it after (`Attach::handle`). The
calls that reach an engine (`hit_surface`, the `tell_*`,
`press_declared_action`) take it from there, so the first one has it and no
other. `hit`, `command` and `press` take `Option<Gesture>`, since each is also
reached with no press behind it: a caret following a drag, a command told after
a wheel, an action answered by something that is not a key. A target that opens
an address, reached with `None`, does nothing.

Two presses are finished when the button comes up, because only then is it
known that they were not a drag: a board's and one on a surface's text. What
they hold places a caret or pans a picture and opens no page, so neither keeps
a gesture. The release makes none.

Since a gesture is consumed, one press makes at most one opening.

An action's second step (`then`) stays a prompt alone. A script that computes
an address answers it as data, for the view to draw as a link.

Argued out:

- **A flag on `Outcome::OpenUrl`, or a rule in the four `follow_*`**: a
  convention each new handler must remember.
- **Splitting `Outcome` into a gesture's and an answer's**: the same
  guarantee, but every built-in surface and every handler changes type to
  carry one new case.

### D6. One press, one page; `confirm` is the author's choice

A terminal that reports repeats says which key events are not presses, and no
gesture is made of those (D5). One that does not sends a held key as a run of
presses. So the client keeps the addresses being opened: one of them pressed again
while its opener is being waited on, or within a second of the **last** press on
it, does nothing, and each press so refused begins the second again. Opening
another in between changes nothing of that. It keeps the key that opened a page
too: while that same key keeps arriving, each within a second of the last,
nothing more opens, whatever address it comes to, since an answer may have
changed what it is on. A key held for a minute opens one page. Another address
pressed with the pointer, or after another key, is another intention and opens.

`confirm=` is accepted, as on any action, and gives the whole address, wrapped.
Where the frame has no room for all of it, the question is another one: it says
the address is too long to show, names its site, and offers a copy of it or the
way out, never the opening. What answers it is measured against the frame that
was drawn, so no answer opens an address that was not there whole. It is not
required, and not recommended for a plain link: the person allowed the
host by name, the host is said while the link is pointed at (D11), and the
press is theirs. A question on every link would be answered without being
read, which is worse than none. A `confirm=` in an extension with no view has
nowhere to ask, as for every action today.

What remains, stated plainly: within an allowed host, the page is the data's
choice. If that site acts on a plain visit, or sends visitors on to another
site, a press can lead there. The path and query may also carry what the extension
reads to that host, as any link can. The consent says both, so the person can
judge them; UZE does not. The invariants record the property as it is: to
allowed hosts alone, and only when pressed.

### D7. The opener is `uze_platform::desktop::open_web_page`

`open_in_browser`, the wait for a launcher and the guard on the scheme move
there, behind `mod imp` per platform, and `URL_OPENERS` stops being public.
`src/ui/worker.rs` keeps the thread. It answers what happened: opened by a
named program, no browser, or a remote session (D14).

| | First | Then |
| --- | --- | --- |
| all | `$BROWSER` | |
| Linux | `xdg-open` | `sensible-browser` |
| macOS | `open` | |
| Windows | `rundll32.exe url.dll,FileProtocolHandler` | |
| WSL | `rundll32.exe url.dll,FileProtocolHandler` | `xdg-open`, `sensible-browser` |

WSL is told from Linux at run time by `under_wsl()`, which the module already
has. Its Windows side goes first: a page for the person's desktop belongs in
the desktop's browser, and trying `xdg-open` first spends up to two seconds in
which the right to come to the front can be lost. D8 may change the first
column for Windows and WSL, and nothing else.

**What it takes.** `uze-platform` names no domain, so it cannot take a
`WebAddress`: it takes `&str`, keeps today's guard on the scheme, and judges
nothing else. The guard stays `http` or `https`, because UZE's own surfaces open
a marketplace's homepage, which may be `http://`; refusing those is not this
change's. That an extension's address is `https` is D3's, and that it gets here
only judged is held in `src/`: the worker has one function for an extension's
page, it takes an `Opening`, and the architecture suite names the two callers
of `open_web_page`, that one and the bundled surfaces' `open_link`.

**What counts as declined** is each opener's own rule, kept beside its name. A
Linux or macOS launcher declines by its exit code within two seconds. A
Windows-side program declines only by failing to start: `rundll32.exe` says
nothing of what the function it called came to, and read by the other rule a page
could open again in the next one. An entry of `$BROWSER` follows the launcher's rule, as today.

**Where a program is found.** The system's own by
`uze_platform::tools::system`, never by `PATH`. `rundll32.exe` stands in
`System32`, so `tools` learns where that is from either side: the system's answer
on Windows, and under WSL the drive where it is mounted by default, as `windows_setting()` already assumes. An interop that is off, or a
drive mounted elsewhere, is a failure to start, and the Linux side is next.
Only `$BROWSER` is looked up by `PATH`: it is the person's own words.

**Reading `$BROWSER`.** A list split by the platform's own path separator,
since `:` cuts a Windows path in two. An entry that is, whole, the path of a
file is that program, spaces and all; any other is a program and its arguments,
with `%s` standing for the address.

The address is always one argument. It begins with its scheme, so no program
reads it as a flag. An opener whose command line is read by an interpreter
(`cmd /C start`, `powershell -Command` with the address in the text) is not a
candidate.

Argued out: `wslview` (its project was archived in March 2025, as `worker.rs`
already records) and a crate such as `open` or `webbrowser`, which wrap the
same programs and choose their order for us.

### D8. Coming to the front is a matter of who asks, and is measured last

This is the last group of the tasks and may land as a pull request of its own.
It needs a real Windows desktop, which nobody sits at, and nothing else waits
for it: until it lands, pages open by D7's table and whether the browser comes
forward is whatever Windows decides. The change is archived only with it, since
its requirement is in the spec; if it is given up, the requirement is taken out.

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
not known from it and cannot be proven on Linux, so it is measured by a script,
in this order, and the first that passes is taken:

| | Windows | WSL |
| --- | --- | --- |
| 1 | `ShellExecuteExW` in the client: one parameter, no command line | `rundll32.exe url.dll,FileProtocolHandler <address>` from the client |
| 2 | `rundll32.exe url.dll,FileProtocolHandler <address>`, as D7 | `powershell.exe` with a fixed command that reads the address from its standard input and calls `Start-Process` |

- **How**: a script kept under `playground/`, with no person pressing. It opens
  Windows Terminal with the client in it, sends the press to that window as the
  input system would, and reads which process owns the foreground window until
  it is the browser's or ten seconds have passed. Input a script sends may not
  count as a person's for every rule of Windows, so the script first runs a
  control: a program known to come forward when it is started by hand.
- **Where**: `make playground-windows` (Windows Sandbox) for Windows, and a
  Windows desktop with the disposable distribution of `make playground-linux`
  for WSL, since the Sandbox world sets up no WSL.
- **What**: twenty presses each with the browser closed, open behind the
  terminal and minimised, with the system's default browser and one other. A
  way passes with 20 of 20 in each. The time each took is recorded.
- **Also**: each is given an address with `&`, `=`, `,`, `%`, `'`, `(` and
  `#`, and the address a local page received is compared with the one sent.
  This decides as much as the focus does.
- The result is written into this section.

Until then the opener is `rundll32.exe`, by its full path, and not the
`explorer.exe` UZE had. `explorer.exe` reads its own command line, where a comma
separates arguments; what an address with one comes to there is not measured, and
the address is the data's choice. `FileProtocolHandler` takes the rest of its
line as the address. Whether either brings the browser forward is what is left
to measure.

Argued out: `explorer.exe`, for that reason. A synthetic Alt key followed by `SetForegroundWindow` from a
resident PowerShell. It presses a key in whatever window has the focus, guesses
which window is the browser's, and keeps a process running. Windows' own
rules cover our case without it, as far as can be read. The script above does
press keys, in a world of its own; the product never does. If no way passes,
the best of them is taken and the requirement goes back to the owner; the
workaround is not adopted by default.

The terminal's own link (D12) needs none of this: there the process in front
is the one that opens the page.

### D9. `href` is a property of `Text`, in the body of three surfaces

`href="…"` on a `Text` **is** the declarative spelling of pressing an
`open-url` of the same template on that text. There is one path behind both:
the same `Gesture`, validator, `Opening`, notice, toast and stop in the ring.
It adds no second way to open a page, only a second way to write one.

Argued out: **`Text action="<name>"`**, a text that presses any action. It is
the more general property, and it answers more than was asked: it needs an
action declared in the manifest for each kind of link, it needs a rule for a
text whose action runs a program or asks a question, and what a link shows at
rest (that it goes to a site) would depend on what its action turns out to be.
An author who wants a link wants to write the address where the text is.
`href` does not preclude it: a later `action` on `Text` would be refused beside
`href`, as two meanings of one press, and change nothing written. Recorded as a
follow-up.

What an author may change, and what is the host's:

| The author's | The host's |
| --- | --- |
| the words, and all else `Text` takes (`truncate`, weight) | the underline, pointed at or focused |
| the tone at rest, by `role` | the look of focus and of the pointer |
| whether it asks first: an `open-url` action with `confirm` in place of `href` | the notice, its `copy`, the toasts, the OSC 8 |

A terminal that knows OSC 8 also decorates such cells in its own way, often a
dotted or a hover underline and a pointer shape. That is the terminal's, is not
drawn by UZE and cannot be taken off.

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
own, which a link has not. That is a **known follow-up**: a drawer's title is a
natural place for the page of the thing it shows, and needs a rule for its key.
A section, a status row and a band have no focus;
a bar item that `opens` is one target whole. There, a `Button` or an action
with a key does it. What is refused now may be accepted later and changes
nothing already written.

In the catalog it is `("href", PropKind::Address)`, a kind of its own, so the
check, the editor, the schema, the reference and the composed-tree validator
each learn the rule from the kind and another node can take it by one line.

A composed tree (`output="view"`) may hold `href`: its value is finished text,
so it is D2's lone reference by nature and D3 judges it. A resident script's tree may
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
named (D11) is what opens, even if an answer arrives between the two. Two rules
keep a press on what its person was looking at:

- **The address is part of what the ring knows a link by**, beside its node and
  its item, and part of what a view is compared by. A changed address is another
  link: focus on the old one ends as it does for a control that went, and by
  `extension-view-keyboard`'s own rule the Enter that comes next does nothing.
- **A link settles before it is pressed.** The host notes when each link's
  target was first drawn with its address. A press on one younger than 300 ms,
  by pointer or by key, does nothing: that is less than a person takes to read
  a thing and press it. The same holds for a button or a row whose action is
  `open-url`.

**What remains**: Enter on a list presses the row it has chosen, and a list
keeps that row by its position (`extension-view-keyboard` leaves this out of
its scope). A row's `open-url` therefore opens what the data put in that row.
The settling rule covers the moment of the change, the notice names the address
as it is then, and the ring's rule does not apply.

**What the rule leaves out**: an address that a form's own field is part of
changes because the person types, so that part alone is left out: the address
with its form's values blank, and its site, have to have settled. A
question that showed the whole address has its own 300 ms.

**A key with nothing drawn for it.** An action pressed by its key opens what it
names even where no control of it is drawn. So the host keeps, for each surface,
the page each such action (and Enter) would open now and since when, and the same
300 ms hold: a key pressed before the page it would open has been drawn and stood
opens nothing.

The wait is counted from when the data of a page was last drawn, not from when
the person chose it. So the host also keeps what the keys would open on each row
drawn, chosen or not, and since when. Where the person's own key or click moved
the choice to a row that had the same page for 300 ms, the action's key opens at
once: down and then the key is how a list is used. Where data put another item
under the choice (a refresh, a reorder, a removal), or the row was not drawn, or
its page changed meanwhile, the wait stands. It is the clock and the constant of
a question that arrives (`RELAYOUT_GUARD`), not one of its own.

How long a row was drawn is not how long the keys were on it. What was drawn
settles a key only on a control that has focus; on a row, Enter and the action's
key alike need the choice to have stood there, or the person to have moved it.
The same holds for a list the keys fall back to when their own is emptied.

A move is the person's only when it starts from the row the last frame drew as
chosen, or from one they moved to since. One that starts from a row data has just
put there was meant from elsewhere, and waits.

Time counts only for the surface that has the keys, and only for the rows
nothing covers: what changed behind a modal or a question was read by nobody, so
once that is gone the wait starts over.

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
notice says it while the link is pointed at or focused:

```
opens gitlab.com/a/b/…/1887  copy
```

- **The host is whole**, in its ASCII form. It has the room before anything
  else; if it alone is wider than the room, its end is kept, which is the part
  that says whose it is, behind a `…`.
- **The path and the query** take the room left, elided in the middle. An
  address that is not all there has a `…` in it, always.
- **`copy`** puts the whole address on the clipboard, by a click and by a key
  (`Action::CopyAddress`, bound in the keymap to a chord with a modifier, so it
  is no letter a plugin or a field has). It is a hint like any other: clickable,
  and equal to its key. So the whole address can be had before opening,
  however long it is. It is the last thing to give way, after the path.

That is the far end of the footer in a view and an overlay (`open_notice`), and
the bottom edge in a drawer (`dock_notice`), none of which an extension can
draw on. In a view and an overlay the footer also names the key, in the words
`extension-view-keyboard` gives a focused button (`Action::Activate`, "press"),
and a click on it does what Enter does. A drawer has no hint bar, by that
change's decision, so there **the notice on its edge is the only place** both
the site and `copy` are said; `CopyAddress` is live in a drawer while it holds
the keys or a link of it is pointed at.

The chord is `ctrl+y`, in a scope of its own (`Scope::Link`) live only while an
address is named. An extension may suggest the same chord, as some do for a
copy of their own, and keeps it the rest of the time: the host takes it only
where the last frame drew the notice, and only while nothing stands over that
surface. On a band, a section, a status row or the bar, and under a menu or the
action index, the key goes where it goes without a link. A link only pointed at is copied by the key, since
going to click `copy` leaves it; one that has the keys, by either.

A section, a band, a status row and the bar have no foot of the host's. What
they open is named by the toast alone, after the press.

No notice of the extension's takes its place, whether its action is running or an
answer of its holds one: what the extension says waits until no page is named. The same is said
of a button or a row whose action is `open-url`, since a label hides it as well.

After the press a toast says `opening in your browser` with the address by the
same rule, attributed to the extension, and offers `copy`, through the offer a
toast can already carry. Its detail is `<address> · <plugin>`, the site whole.
It goes on its own, and the same page opened again refreshes it rather than
stacking another.

Argued out: drawing the host after every link's text (`!1887 (gitlab.com)`),
which doubles the width of a list whose links all go to one place; only in the
toast, which is after the fact; and the host alone, without the path, which
does not tell two links of one site apart.

### D12. The sequence is written last, from three things

`src/ui/hyperlink.rs`, called right after `settle_controls` by the one function
that ends a frame (`settle_frame`, in `TerminalSession::draw` and the
drawn-screen tests), is the only writer of OSC 8. For each cell of a link it sets
the symbol to

```
ESC ] 8 ; id=<identifier> ; <address> ESC \  <glyph>  ESC ] 8 ; ; ESC \
```

and the cell's `ForcedWidth` to the glyph's width, which is what ratatui has it
for. Three things go in: constants, the identifier, and a `LinkAddress`. That
type is made only from a `WebAddress`, only when it holds no `;` and only up to
512 bytes. A `WebAddress` is printable ASCII (D3), so ESC, BEL, the C1 forms
and `;` are not among the values the type has. The glyph has just been through
`settle_controls`. Since the pass that strips controls runs first and over
every cell, nothing else can put a sequence there.

A link whose address holds `;` or is longer keeps its click, its key, its name
and its `copy`, and goes without the sequence. A `;` is left out because the
format uses it between its own parts and says nothing of one in the address;
few addresses have one, and no reading of it by a terminal has to be relied on.

The identifier is sixteen hexadecimal digits, a digest of what the link is
known by: the slot, the node, the item and the address. So it is the same from
frame to frame while the link is, whatever is drawn before it, and a frame that
changes nothing writes nothing. Two links to one address are two.

Each cell carries the whole sequence. ratatui writes only the cells that
changed, in any order, so a sequence opened in one cell and closed in another
would be left open by a partial update. The `id` is what tells the terminal
that the cells are one link. A link that changes only its address changes its
symbols, so it is written again; one that is gone is overwritten by plain
cells.

That makes the cost a cell's, so it is bounded twice. By the address: 512 bytes
and not the 2,048 that open. By the frame: sequences for at most 128 KiB,
counted over all the links drawn, in the order drawn, and not over what
changed, so which links have one does not flicker from one frame to the next. A
link past it goes without. Sixty links of ordinary length fit. Time follows
from that bound, and a guard test holds the pass over a full screen of links to
a small part of a frame; there is no clock at run time, which would make the
drawing depend on how busy the machine is.

Argued out: a wrapper around the backend holding a map of links beside the
buffer. It would write less, but ratatui would not see a link whose address
alone changed, and the map would have to be kept in step with the buffer.

### D13. Only what is still the link's own cell carries it

The painter **stamps** each cell of a link as it draws it: the stamp is part of
the cell's symbol, a zero-width mark after the glyph that no text of an
extension or a pane keeps (the sanitizer and the last pass both take it out),
and the painter notes the cell, its style and the link, for the drawing thread's
own last pass. Whatever
writes that cell later writes its whole symbol, so the stamp is gone, even where
the same glyph in the same colours was put there, or a blank over a blank. The
last pass gives the sequence to a noted cell whose stamp is still there and
whose colours and modifiers are still those noted, and takes every stamp out of
the frame.

A link drawn over another stamps the same cells again, perhaps with the same
glyphs: the last link stamped on a cell has it, and the one under writes
nothing there and spends nothing of the frame's budget on it.

So a menu, a toast or a drawer over a link takes the link away by being drawn,
and no surface has to know about links to cover one. The style is compared for
what covers without writing a symbol: a scrim only dims.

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

**In a remote session** an opener would look for a browser on the far machine,
where there is none or where nobody would see it. Whether the session is one is
a question to the operating system, so it is a concept of `uze-platform`,
answered from `SSH_CONNECTION` and `SSH_TTY` in the client's own environment.
When it is, no opener is started, `$BROWSER` included, and the toast says the
session is remote and offers the whole address to `copy`, which goes through
the terminal's own clipboard sequence and so reaches the machine the person
sits at. The terminal's own link works there too, as it runs there. The bundled
surfaces' links follow the same rule, since the opener is one.

A multiplexer keeps the environment of whoever started it, so a session begun
on the machine and joined over SSH is not known to be remote, and the other way
round. The first tries an opener as today, the second offers the address.

### D15. What an author sees, and how it is tested

- `plugin check` and the editor: D2's refusals and its note, D9's, and completion of
  `open-url` beside the other actions, of `href` on `Text`, and of the hosts
  already in `wants` after `https://`.
- The harness judges with the hosts of the manifest, as if the operator had
  accepted them, and starts no opener. A click or Enter on a link, and an
  `open-url` action, are recorded with the finished address, and the inspector
  shows a link's address or the reason it is text.
- In the journeys' world the opener is replaced by naming one: every world
  gets `BROWSER=journey-browser`, and not only one that asks for it, so that no
  journey can open a page on the desktop of whoever runs it. It is one more stand-in
  written by `uze-fake-harness` (`uze-testkit`), as the harnesses' are: a copy of
  that binary, so a real executable on Windows too. It appends its arguments to
  `{world}/opened.jsonl`, one JSON array a start. The journey reads that file.
  It uses the way a person names their browser, so the code under test has no
  branch for tests. It does not cover D8, which is measured by its own script.

### D16. The showcase gains a third extension, `links`

`showcase` and `surfaces` want nothing, and the catalog promises they draw as
soon as the plugin is installed. A grant would put both behind a consent. So
the pair lives in `plugins/showcase/extensions/links`: one drawer with a list
of references as links, and a button whose action opens the chosen one,
wanting `open-url:uze.sh` and nothing else. The page gains a **Links** section
with a recording for `href` and one for `open-url`, and says this one asks.

`tests/architecture/component_catalog.rs` counts nodes, and no node is added,
so it would not notice a missing link. It gains a test that every property of
kind `Address`, and the action that opens one, is shown and documented.

The two recordings need the extension allowed, and UZE takes that from a person
alone: an agent that runs the recorder is refused. They are made from a
person's terminal (`python3 .demo/components/record.py link open-url`).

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
- [Which opener brings the browser forward is unproven] → until D8 is measured
  it is not claimed: pages open, on Windows as they do today.
- [`rundll32.exe` is not measured with every address either] → it is handed the
  rest of its line as the address and splits nothing; D8's second measure
  settles it, and the toast's `copy` has the address.
- [Among several allowed hosts, a lone reference lets the data pick] → D2; the
  notice names it.
- [A row pressed by Enter is known by its position] → D10; the settling rule
  and the notice.
- [`Outcome` loses `Clone` and `Eq`] → nothing clones one; tests compare with
  `PartialEq`.
- [Every implementation of `hit` and `command` gains a parameter] → four
  built-ins and the engine, changed in one commit with no behaviour in it.
- [`extension-view-keyboard` is in flight] → the contract, the check, the
  platform and the last pass can start before it; the engine, the workspace and
  what follows are written on it. Without the ring, `href` would be a target
  with no key, and would not ship.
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

None that blocks. Decided in review: a lone reference is accepted (D2), and an
address with `;` goes without the sequence (D12).
