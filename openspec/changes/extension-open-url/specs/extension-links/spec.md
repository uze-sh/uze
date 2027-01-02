## Purpose

Lets an extension offer a page of a site the person allowed it, opened in
their own browser when they press it, with the site named before the press.

## ADDED Requirements

### Requirement: The sites an extension opens are granted one host at a time
An extension SHALL open addresses only of hosts its manifest wants as
`open-url:<host>` and the operator accepted: one exact name in lower case, with
no scheme, port, path or wildcard. Neither it nor `net:<host>` SHALL imply the
other. The consent SHALL say that an address may carry what the extension
reads, and SHALL mark an `xn--` name as one in another script. A new host in
an update SHALL hold the update for consent.

#### Scenario: The person reads the host before allowing it
- **WHEN** an extension wanting `open-url:gitlab.com` asks to be allowed
- **THEN** the consent names `gitlab.com`, says its pages open in the browser when pressed, and says the address may carry what the extension reads

#### Scenario: An extension that runs no script
- **WHEN** an extension whose sources are fixtures and whose actions open pages asks to be allowed
- **THEN** the consent does not say that it runs a script

#### Scenario: A name in another script is marked
- **WHEN** an extension wants `open-url:xn--mnchen-3ya.de`
- **THEN** the consent shows that spelling and says it is a name in another script

#### Scenario: A host is exact
- **WHEN** the grant is `open-url:gitlab.com` and an address names `docs.gitlab.com`
- **THEN** it is refused

#### Scenario: Requesting and opening are two grants
- **WHEN** an extension wants `net:api.github.com` alone and one of its actions opens a page of that host
- **THEN** the check refuses it and names the grant it lacks

#### Scenario: An update that opens another site waits
- **WHEN** an update adds `open-url:example.org` to what was accepted
- **THEN** it is held until the operator accepts that host

### Requirement: A site is named by its full name
A host SHALL have at least two labels, and its last label SHALL NOT be all
digits or begin with `0x`. An IP address, `localhost` and any name under
`localhost` SHALL be refused. The rule SHALL be the same in a grant and in an
address.

#### Scenario: A grant for a single label
- **WHEN** a manifest wants `open-url:intranet`
- **THEN** the check refuses it at that line and asks for the site's full name

#### Scenario: An address literal
- **WHEN** an address or a grant names `127.0.0.1`, `[::1]` or `localhost`
- **THEN** it is refused

### Requirement: An address is written by its author or handed over whole
The template of an `open-url` action and of an `href` in a view file SHALL be
either text that begins with `https://`, written out, or exactly one reference
and nothing else. The check SHALL refuse any other shape and SHALL say what to
write. For a lone reference it SHALL note that the data chooses the address,
SHALL ask for at least one `open-url:` grant, and SHALL judge the addresses the
extension's own fixtures give it.

#### Scenario: A whole address from data
- **WHEN** a view holds `Text "{ref}" href="{url}"` and the extension wants `open-url:gitlab.com`
- **THEN** the check passes with a note at that line, and the text is a link where `url` is an address of `gitlab.com`

#### Scenario: A whole address with no site granted
- **WHEN** a view holds `href="{url}"` and the extension wants no `open-url:` grant
- **THEN** the check refuses it at that line

#### Scenario: A fixture's address that would be refused
- **WHEN** the value of `{url}` comes from a fixture of the extension that holds `http://gitlab.com/a`
- **THEN** the check reports that address and the rule it met

#### Scenario: A scheme or a beginning from data
- **WHEN** a template is `{scheme}://example.org/` or `{base}/x`
- **THEN** the check refuses it at that line

#### Scenario: Another scheme
- **WHEN** an action holds `open-url "http://example.org/{id}"`
- **THEN** the check refuses it at that line

### Requirement: The finished address is what is judged
The host SHALL judge an address after every reference is filled and before
anything is shown or opened. It SHALL be `https`, name a granted host, carry no
credentials and no port other than 443, be at most 2,048 bytes as opened, and
hold no whitespace, control, invisible or bidirectional character and no
backslash. It SHALL never be repaired, cut or cleaned into an address that
passes.

#### Scenario: A host from data is judged like any other
- **WHEN** a template is `https://{host}/x` and the data's host is not granted
- **THEN** nothing opens

#### Scenario: A value with a space
- **WHEN** a field filled into the path holds a space
- **THEN** nothing opens, and the host says the address holds a space

#### Scenario: An address that is too long
- **WHEN** the finished address is over 2,048 bytes
- **THEN** nothing opens, and no shorter address is tried

### Requirement: A host reads the same before and after it is parsed
What an address writes between `https://` and its path, lower-cased, SHALL be a
host name optionally followed by exactly `:443`, and that name SHALL equal the
parsed host byte for byte. A name in another script SHALL be accepted only in
its `xn--` form.

#### Scenario: A name written in another script
- **WHEN** an address writes its host as `münchen.de`, and `xn--mnchen-3ya.de` is granted
- **THEN** it is refused, and `https://xn--mnchen-3ya.de/` is accepted

#### Scenario: A host a parser would decode
- **WHEN** an address writes its host with an escape, a trailing dot or a number for a name
- **THEN** it is refused

### Requirement: A refused address is said in the host's words
A pressed action whose address is refused SHALL open nothing and SHALL say in
a toast which rule it met, in the host's words. A `Text` whose `href` is
refused SHALL be drawn as the text it is, with no link, no target and no
lift under the pointer.

#### Scenario: A pressed action says why
- **WHEN** the person presses an action whose address names a host that is not granted
- **THEN** a toast says the action did not run and that the extension may not open that host

#### Scenario: A link that fails is text
- **WHEN** one row of a list has an address that is refused
- **THEN** that row's text is drawn plain, and the links of the other rows are links

### Requirement: Only a press of the person opens an address
An address SHALL be opened only by a button press or a key press of the person
on a control the last frame drew, or on the answer to the question that control
asked. A movement, a wheel, a drag, a key's repeat or release, a paste, a
focus or a resize SHALL open none. No answer of a source, a script, a program or
an MCP tool, no event, timer, resident script or drawing of a view SHALL open
one.

#### Scenario: An answer that holds an address
- **WHEN** a source's or an action's answer holds a member named `open-url` with a granted address
- **THEN** it is data, and nothing opens

#### Scenario: A view redrawn on a clock
- **WHEN** a view holding links is drawn again by `every`, with nobody pressing anything
- **THEN** nothing opens

#### Scenario: The pointer passes and the wheel turns
- **WHEN** the pointer moves over a link, or the wheel turns over it
- **THEN** nothing opens

### Requirement: What opens is what was on screen
The address opened SHALL be the one bound to the control, or to the action of a
key, when the last frame drew the surface. A link whose address changed SHALL be another link: focus on the one
before it SHALL end, and the Enter that follows SHALL do nothing. A press or a
key for a page that appeared, or whose address changed, within the last 300 milliseconds
SHALL do nothing; of a form's address, what the person typed is no change.

#### Scenario: The address changes under the focus
- **WHEN** a link has focus, an answer changes its address, and the person presses Enter
- **THEN** nothing opens

#### Scenario: A link that has just appeared
- **WHEN** a link is drawn where there was none and is pressed 100 milliseconds later
- **THEN** nothing opens, and the same press a second later opens it

#### Scenario: An action's key with no control drawn
- **WHEN** an answer changes the address an action would open, no control shows it, and the action's key is pressed 100 milliseconds later
- **THEN** nothing opens

#### Scenario: The person moves to another row
- **WHEN** the person moves the choice to a row that has been drawn with the same page for 300 milliseconds, and presses the action's key at once
- **THEN** that row's page opens

#### Scenario: Data moves another row under the choice
- **WHEN** an answer removes the chosen row, the choice falls on another, and the action's key is pressed 100 milliseconds later
- **THEN** nothing opens

#### Scenario: A form whose address the data changes
- **WHEN** an answer changes the part of a form's address the person did not type, and the form is sent 100 milliseconds later
- **THEN** nothing opens, and what the person types into it meanwhile is waited for by nothing

### Requirement: One press opens one page
A press SHALL open at most one address. While an address is being opened, and
for one second after the last press on it, another press on it SHALL do nothing,
whatever was opened since. While the key that opened a page keeps arriving, each
time within a second of the last, it SHALL open no other. An `open-url` action
MAY ask first with `confirm`, which SHALL open only an address it showed whole.

#### Scenario: A key held down
- **WHEN** Enter is held on a link, in a terminal that reports repeats and in one that sends them as presses
- **THEN** the page opens once

#### Scenario: The page changes under a held key
- **WHEN** a key is held on what opens a page, and an answer gives it another address
- **THEN** nothing more opens until the key is let go for a second, or another is pressed

#### Scenario: An action that asks first
- **WHEN** an `open-url` action with `confirm` is pressed
- **THEN** the question gives the whole address, and it opens once the person accepts

#### Scenario: A question with no room for the address
- **WHEN** an action with `confirm` is pressed and its address is longer than the question can show
- **THEN** it says so, and offers to copy the address or to leave, and nothing it answers opens a page

### Requirement: Consent is asked of the record when an address is opened
The host SHALL draw a link only for hosts that stand accepted for the
extension where it is drawn, and SHALL ask the record again when an address is
about to open. An extension that is not allowed, is not enabled there or is
held SHALL open nothing. A record that cannot be read, or does not answer in
half a second, SHALL open nothing, and a toast SHALL say so.

#### Scenario: An extension not allowed yet
- **WHEN** a surface fed by a fixture belongs to an extension the operator has not allowed
- **THEN** its `href` texts are plain text

#### Scenario: An update is held
- **WHEN** an update of the extension is held, whatever it wants that is new
- **THEN** its `href` texts are plain text, and the terminal is told of no link

#### Scenario: Consent withdrawn while a link is on screen
- **WHEN** the operator withdraws consent in another window and presses a link still drawn
- **THEN** nothing opens, and a toast says the extension waits for a review

#### Scenario: Consent withdrawn while a question stands
- **WHEN** consent is withdrawn while an action's `confirm` is on screen, and the person accepts it
- **THEN** nothing opens, and a toast says the extension waits for a review

#### Scenario: A record that cannot be read
- **WHEN** the record is unreadable or held by another process when a link is pressed
- **THEN** nothing opens, and a toast says the permission could not be read

### Requirement: A text may be a link
`Text` SHALL take `href` in the body of a view, a drawer and an overlay. The
check SHALL refuse `href` on any other node and in any other place, naming what
to write instead. A tree answered by a resident script SHALL draw its `href`
texts plain.

#### Scenario: A link on a node that takes none
- **WHEN** a view holds `Button "Open" href="https://gitlab.com/"`
- **THEN** the check refuses it and says to name an `open-url` action

#### Scenario: A link in a band
- **WHEN** a view drawn by a `band` holds a `Text` with `href`
- **THEN** the check refuses it at that line

### Requirement: A link is opened by the pointer and by the keyboard
A click on a link SHALL open it, and SHALL NOT also press the row it stands
in. A link SHALL be one stop of the surface's ring of controls, and Enter on it
SHALL open it. At rest it SHALL be in the secondary tone unless its author gave
a role; pointed at or focused it SHALL be bright and underlined. Nothing else
about it SHALL change.

#### Scenario: A link inside a row that has an action
- **WHEN** the person clicks the link of a row whose list has an `action`
- **THEN** the link opens and the row's action does not run

#### Scenario: From the keyboard alone
- **WHEN** the person chooses a row, moves focus to its link and presses Enter
- **THEN** the same address opens as a click opens

#### Scenario: The footer names the key
- **WHEN** a link has focus in a view or an overlay
- **THEN** the footer names Enter as it does for a focused button, and a click on that hint opens the link

### Requirement: The site is named before it is opened
While a control that opens an address is pointed at or focused, the host SHALL
say where the surface gives its notices `opens` and the address's host, then
its path as room allows, shortened in the middle. An address not shown whole
SHALL be marked so. Beside it a key and a click SHALL copy the whole address.
Nothing an extension draws or says SHALL stand there meanwhile. Where the notice
is not drawn, that key SHALL be whose it is without a link.

#### Scenario: A short reference says where it goes
- **WHEN** the pointer rests on `!1887`, a link to `https://gitlab.com/a/b/-/merge_requests/1887`
- **THEN** the notice begins `opens gitlab.com` and shows the path, whole or with `…` in its middle

#### Scenario: The extension has something to say
- **WHEN** a link is pointed at and an answer of the extension holds a `notice`
- **THEN** the site is still named, and the notice is said once nothing that opens a page is pointed at or focused

#### Scenario: A text that names another site
- **WHEN** a link's text reads `example.org` and its address is of `gitlab.com`
- **THEN** the notice begins `opens gitlab.com`

#### Scenario: The whole address before opening
- **WHEN** a link to a long address is focused and the person uses the notice's `copy`, by its key or by a click
- **THEN** the whole address is on the clipboard and nothing opens

### Requirement: The terminal is told of a link by the host alone
The host SHALL write a link's cells as an OSC 8 hyperlink built from the
judged address and an identifier of its own, the same from frame to frame.
Every byte of that address SHALL be printable ASCII other than a semicolon. An
address that holds one, is over 512 bytes, or is past what one frame may spend
on links SHALL be drawn without the sequence and opened as any other. A cell
written over after the link SHALL carry no link, or the link written over it.

#### Scenario: A menu opens over a link
- **WHEN** a menu covers part of a link
- **THEN** the covered cells carry no hyperlink, and the others still do

#### Scenario: A link over a link
- **WHEN** a link is drawn over the cells of another, with the same text
- **THEN** those cells carry the address of the one on top alone

#### Scenario: Nothing but the address
- **WHEN** a link's text and every field of its item hold control characters
- **THEN** the sequence holds the judged address and the host's identifier, and nothing else

#### Scenario: A long address
- **WHEN** a link's address is 600 bytes long
- **THEN** it is drawn without the sequence, and a click and Enter open it

### Requirement: A terminal without hyperlinks loses nothing
The host SHALL write the sequence without asking the terminal whether it
supports it. The text, its width, its targets and its keys SHALL be the same
with the sequence and without.

#### Scenario: A terminal that ignores the sequence
- **WHEN** the workspace is drawn in a terminal that does not support OSC 8
- **THEN** the link's text stands in the same cells, and a click and Enter open it

### Requirement: The address reaches the browser whole and alone
The host SHALL hand an address to an opener as one argument, never as part of a
command a shell or an interpreter reads, and never on the thread that draws.
The opener a person names in `BROWSER` SHALL come first, and the system's own
SHALL be found where the system keeps it, never by `PATH`. Under WSL the
Windows side SHALL be tried before the Linux one. When no opener takes it, a
toast SHALL say so and offer the address.

#### Scenario: An address with characters a shell would read
- **WHEN** an address holds `&`, `'`, `$` and `,`
- **THEN** the opener is given exactly that address, as one argument

#### Scenario: No browser on this machine
- **WHEN** no opener is found
- **THEN** a toast says there is no browser to open it with and offers the address to copy

### Requirement: A remote session starts no browser
In a session reached over SSH the host SHALL start no opener. A press SHALL
raise a toast that says the session is remote and offers the whole address to
copy.

#### Scenario: A link pressed over SSH
- **WHEN** the workspace runs in a session opened by SSH and the person presses a link
- **THEN** no program is started, and the toast's `copy` puts the whole address on the clipboard

### Requirement: The browser comes to the front on Windows and WSL
On Windows and under WSL the host SHALL open an address in a way that brings
the browser to the front when the terminal the person pressed in is the window
in front. It SHALL do so without sending a key or a click the person did not
press, and without keeping a process running to do it.

#### Scenario: A browser already open behind the terminal
- **WHEN** the person presses a link in Windows Terminal with a browser window behind it
- **THEN** that browser is the window in front, showing the page

### Requirement: An author proves a link without opening one
The check's tests and the author's harness SHALL open no address. A test SHALL
find a link by its text, press it, and read the address it would have opened.

#### Scenario: A link pressed in a test
- **WHEN** a test clicks a link's text
- **THEN** the address is recorded beside the gesture, and no browser is started
