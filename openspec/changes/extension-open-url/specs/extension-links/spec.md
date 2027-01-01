## Purpose

Lets an extension offer a page of a site the person allowed it, opened in
their own browser when they press it, with the site named before the press.

## ADDED Requirements

### Requirement: The sites an extension opens are granted one host at a time
An extension SHALL open addresses only of hosts its manifest wants as
`open-url:<host>` and the operator accepted. The host SHALL be spelled and
matched as `net:<host>` is: one exact name in lower case, with no scheme,
port, path or wildcard. Neither grant SHALL imply the other. A new host in an
update SHALL hold the update for consent.

#### Scenario: The person reads the host before allowing it
- **WHEN** an extension wanting `open-url:gitlab.com` asks to be allowed
- **THEN** the consent names `gitlab.com` and says its pages open in the browser when pressed

#### Scenario: A host is exact
- **WHEN** the grant is `open-url:gitlab.com` and an address names `docs.gitlab.com`
- **THEN** it is refused

#### Scenario: Requesting and opening are two grants
- **WHEN** an extension wants `net:api.github.com` alone and one of its actions opens a page of that host
- **THEN** the check refuses it and names the grant it lacks

#### Scenario: An update that opens another site waits
- **WHEN** an update adds `open-url:example.org` to what was accepted
- **THEN** it is held until the operator accepts that host

### Requirement: The author writes the scheme
The template of an `open-url` action and of an `href` in a view file SHALL
begin with `https://`, written out. What follows MAY hold references. The
check SHALL refuse any other beginning, and SHALL say what to write.

#### Scenario: A template of data alone
- **WHEN** a view holds `Text "{ref}" href="{url}"`
- **THEN** the check refuses it at that line and says to write `https://` and hand over what follows it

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

#### Scenario: A name written in another script
- **WHEN** the address names its host with characters outside ASCII
- **THEN** its ASCII form (`xn--…`) is what is compared with the grant

#### Scenario: A value with a space
- **WHEN** a field filled into the path holds a space
- **THEN** nothing opens, and the host says the address holds a space

#### Scenario: An address that is too long
- **WHEN** the finished address is over 2,048 bytes
- **THEN** nothing opens, and no shorter address is tried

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
An address SHALL be opened only by a click or a key press of the person on a
control the last frame drew, or on the answer to the question that control
asked. No answer of a source, a script, a program or an MCP tool, no event,
timer, resident script or drawing of a view SHALL open one.

#### Scenario: An answer that holds an address
- **WHEN** a source's or an action's answer holds a member named `open-url` with a granted address
- **THEN** it is data, and nothing opens

#### Scenario: A view redrawn on a clock
- **WHEN** a view holding links is drawn again by `every`, with nobody pressing anything
- **THEN** nothing opens

### Requirement: One press opens one page
A press SHALL open at most one address. While an opening is under way, and for
one second after it began, another press on the same address SHALL do nothing.
An `open-url` action MAY ask first with `confirm`, which SHALL show the whole
address, and is not required to.

#### Scenario: A key held down
- **WHEN** Enter is held on a link and the terminal repeats it
- **THEN** the page opens once

#### Scenario: An action that asks first
- **WHEN** an `open-url` action with `confirm` is pressed
- **THEN** the question shows the whole address, and it opens once the person accepts

### Requirement: Consent is asked of the record when an address is opened
The host SHALL draw a link only for hosts that stand accepted for the
extension where it is drawn, and SHALL ask the record again when an address is
about to open. An extension that is not allowed, is not enabled there or is
held SHALL open nothing, whatever its manifest wants.

#### Scenario: An extension not allowed yet
- **WHEN** a surface fed by a fixture belongs to an extension the operator has not allowed
- **THEN** its `href` texts are plain text

#### Scenario: Consent withdrawn while a link is on screen
- **WHEN** the operator withdraws consent in another window and presses a link still drawn
- **THEN** nothing opens, and a toast says the extension is not allowed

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

### Requirement: The site is named before it is opened
While a link, or a control whose action opens an address, is pointed at or
focused, the host SHALL say the host of its finished address where the surface
says its notices, in the ASCII form, outside anything the extension draws.
After an opening the toast SHALL give the whole address.

#### Scenario: A short reference says where it goes
- **WHEN** the pointer rests on `!1887`, a link to `https://gitlab.com/a/b/-/merge_requests/1887`
- **THEN** the surface's notice reads `opens gitlab.com`

#### Scenario: A text that names another site
- **WHEN** a link's text reads `example.org` and its address is of `gitlab.com`
- **THEN** the notice reads `opens gitlab.com`

### Requirement: The terminal is told of a link by the host alone
The host SHALL write a link's cells as an OSC 8 hyperlink built from the
judged address and a number of its own. Every byte of that address in the
sequence SHALL be printable ASCII other than a semicolon; a link whose address
holds one SHALL be drawn without the sequence and opened as any other. A cell
another surface drew over SHALL carry no link.

#### Scenario: A menu opens over a link
- **WHEN** a menu covers part of a link
- **THEN** the covered cells carry no hyperlink, and the others still do

#### Scenario: Nothing but the address
- **WHEN** a link's text and every field of its item hold control characters
- **THEN** the sequence holds the judged address and the host's number, and nothing else

### Requirement: A terminal without hyperlinks loses nothing
The host SHALL write the sequence without asking the terminal whether it
supports it. The text, its width, its targets and its keys SHALL be the same
with the sequence and without.

#### Scenario: A terminal that ignores the sequence
- **WHEN** the workspace is drawn in a terminal that does not support OSC 8
- **THEN** the link's text stands in the same cells, and a click and Enter open it

### Requirement: The address reaches the browser whole and alone
The host SHALL hand an address to the platform's opener as one argument, never
as part of a command a shell or an interpreter reads, and never on the thread
that draws. The opener a person names in `BROWSER` SHALL come first. When no
opener takes it, a toast SHALL say so and give the address.

#### Scenario: An address with characters a shell would read
- **WHEN** an address holds `&`, `'`, `$` and `,`
- **THEN** the opener is given exactly that address, as one argument

#### Scenario: No browser on this machine
- **WHEN** no opener is found, as on a machine reached over SSH
- **THEN** a toast says there is no browser to open it with and shows the address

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
