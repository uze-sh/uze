# Extension protocol and catalog reference

<!-- Generated from the uze-contract crate by `cargo run --quiet -p uze-contract --features schema --example extension-docs`; do not edit. -->

The exhaustive list of what a declared extension may write and answer: every slot, source kind, grant, event, action, envelope member and catalog node. It is generated from the contract the workspace checks against, so it says what the build accepts. To learn to write an extension, read the `uze:author` Skill's extension reference (`plugins/uze/skills/author/references/extension.md`); the machine-readable form, with a worked manifest per slot and per source kind, is [`schema.json`](schema.json).

Owner: `crates/uze-contract` (`src/docs.rs`). A change to the contract changes this page in the same commit, or the root suite's drift test fails.

## Protocol

- `protocol 1`: a manifest declaring another is refused with both numbers.
- An id is lowercase letters, digits and single hyphens, starting with a letter, at most 32 long. Reserved: `code`, `architect`, `spec`, `timeline`, `uze`.
- `needs "<plugin>@<marketplace>"`, once per plugin: one the extension relies on. The Marketplace says which is missing and never installs it. An `mcp` node's `plugin` is needed without a line of its own.

## Slots

| slot | where |
|---|---|
| `view` | The full frame, opened from the tab strip like the built-in surfaces. |
| `section` | A collapsible block of the workspace sidebar. |
| `drawer` | A panel on the `side="right"` (the default), `"left"`, `"bottom"` or `"top"` of the agent area, opened by a gesture: beside the pane, which gives up that room, or with `float=#true` over it, the agent's terminal keeping its size; a floating one with `size="fit"` is a card as big as what it holds. Its title takes one row, or what the view's `header` makes of it, and the view starts on the next. |
| `status` | One row of the sidebar's header. |
| `band` | `rows=1`…`6` along the `place="top"` (or `"bottom"`) of each agent's pane, taken before the pane is sized. |
| `overlay` | A card over the frame, opened by an `open` action and closed by Esc. |
| `bar` | One item of the bar under the agent's pane, `align="left"` (the default) or `"right"`, a line drawn from its view; a click opens the surface `opens=` names. An item that is not drawn (no consent yet, nothing to say, no room) leaves that surface a door by its title. |

## Regions

| region | on | holds | left out | where |
|---|---|---|---|---|
| `header title` | `drawer` | a literal text; `#false` for nothing; `Tabs` | the surface's title, from the manifest | The start of the header's row: a text in place of the manifest's title, one `Tabs`, or `#false` for nothing. |
| `header trailing` | `drawer` | `Text`, `Badge`, `Icon`, `Pips`, `Elapsed`, `Activity`, `Tabs`, `Button` | nothing | The end of the header's row: compact nodes, laid out and cut by the host. |

A surface is its body, the nodes at the top level of its view, and these regions, which a view writes at its top: `header { title "…"; trailing { … } }`. The host lays them out: a node there takes none of `each`, `grow`, `sticky`, `truncate`, `marquee`, `primary`, `href`, a `Text` or a `Badge` is at most 24 cells, a header has one `Tabs` and at most 8 nodes at its end, and a `Button` names an action with a `key` a drawer answers (a function key, or a character with ctrl or alt and no symbol with both, that UZE does not bind) and takes no `item`, since it is handed the row chosen in the surface. With `title #false` and no `trailing` there is no row.

## Sources

| kind | written | answered by |
|---|---|---|
| `script` | `script "x.uze"` | A component whose `<script>` defines `answer(input, context)`, which returns the envelope. |
| `run` | `run "<program>" "<arg>"… timeout="5s"` | A program the workspace runs, pinned and confined where the machine can; its standard output is read as `output` says. |
| `fixture` | `fixture "fixtures/x.json"` | A JSON file whose contents are the source's data. |
| `events` | `events <n>` | The workspace's own: the last `n` events the extension saw, newest first. |
| `agents` | `agents` | The workspace's own: every agent of the open spaces, under `agent:observe`. |
| `resident` | `resident "x.uze"` | A component whose `<script>` is kept running while a surface showing it is open, under `resident`: `start`, `event`, `input`, `render`, `stop`. |

A source also takes `input name="<template>"…`, `every "<n>s|m|h"` (at least 5s), `refresh-on "<event>" <paths…>`, `output`, `deliver`, `store`, `preferences` and `applies-when "<path>"`: a source whose path the checkout lacks is never asked. A surface takes the same as a property, `applies-when="<path>"`, and is then offered only in a checkout that has it.

An extension runs wherever an agent stands, a checkout or not. A script's `context` carries `directory`, where the agent stands, and `checkout`, the checkout's root or `""` where there is none. Reading the checkout, running a program, `open-path`, `applies-when` and the two checkout events need one: a source that needs it is absent where there is none, and an action fails saying so.

### `output`

| output | how standard output is read |
|---|---|
| `json` | One JSON value, or an envelope around one (the default). |
| `lines` | One item per line, its fields named in order and split at a tab or the declared separator, each trimmed. |
| `view` | A composed answer: a tree of catalog nodes the workspace validates and draws. |

### `deliver`

| deliver | how events reach the source |
|---|---|
| `latest` | Events arriving together are asked about once, with the last (the default). |
| `each` | Asked once per event, in order, at most 16 a burst; the next says how many were dropped. |

## Grants

| grant | reaches |
|---|---|
| `read:checkout` | `read_checkout(path)` and `list_checkout(path)`, beneath the checkout root; needs a checkout. |
| `clipboard` | A `clipboard` action. |
| `open-path` | An `open-path` action; needs a checkout. |
| `store` | The extension's store, one per place: a project, or a folder in none. |
| `store:global` | The extension's store, one for the machine, consented to on its own. |
| `notify` | A notification and a sound an answer asks for, rate-limited. |
| `agent:observe` | The `agents` source, `agent.*` events and `focus-agent`. |
| `agent:prompt` | `agent-prompt` on the operator's gesture, shown first. |
| `agent:prompt:auto` | `agent-prompt … when=`: fixed text sent on an agent's event, allowed per agent for a day. |
| `agent:restart` | `agent-restart`, always asked. |
| `resident` | A `resident` source: its script kept running while shown, `timer`, and raw keys and pointer while focused. |
| `exec:<program>` | Running that program, resolved once on the search path, pinned and confined; needs a checkout. |
| `net:<host>` | `fetch` to that one host, over HTTPS, and `secret` preferences sent to it. |
| `open-url:<host>` | An `open-url` action and a `Text` with `href`, for the pages of that one site. Nothing but the person's press opens one. |
| `mcp:<server>/<tool>` | `mcp(server, tool, args)` for that one tool of the MCP server an `mcp` node names the plugin of; the server runs as a harness runs it. |

An MCP server an extension calls is started on its first call, unconfined, with the environment the workspace was opened with, whole, and no terminal to ask on. That environment is fixed when the workspace opens. Each project, and each checkout of it, has a server of its own, kept between calls and ended after five idle minutes, when a call times out, when the plugin it comes from changes or is removed, when the extension is disabled or loses the grant, and when the workspace closes. The next allowed call starts another, which reads its files anew and sees the same environment: a variable changed since reaches it once the workspace is closed and opened from a shell that has it.

To use a CLI that is signed in (`gh`, `glab`), call it from a tool of the plugin's MCP server: a confined program has no network and is handed no token.

## Events (`refresh-on`)

| event | when |
|---|---|
| `paths.changed` | A file beneath one of the listed paths, relative to the checkout, changed. |
| `checkout.changed` | The checkout's branch, head or working tree changed. |
| `agent.session.started` | An agent's session started. Needs `agent:observe`. |
| `agent.turn.started` | An agent began a turn. Needs `agent:observe`. |
| `agent.turn.finished` | An agent finished a turn. Needs `agent:observe`. |
| `agent.tool.started` | An agent started a tool. Needs `agent:observe`. |
| `agent.tool.finished` | An agent's tool finished. Needs `agent:observe`. |
| `agent.approval.asked` | An agent asked the operator to approve something. Needs `agent:observe`. |
| `agent.approval.resolved` | The operator answered an agent's approval. Needs `agent:observe`. |

## Actions

| does | written | what |
|---|---|---|
| `call` | `call "<fn>" in="x.uze"` | Runs `<fn>(input, context)` of the `<script>` of the surface the action is on, or of the component `in` names, and applies its envelope; never `answer`, which `refresh` asks again, nor a resident's entry. |
| `refresh` | `refresh "<source>"…` | Asks these sources again. |
| `clipboard` | `clipboard "<template>"` | Copies the text to the clipboard; under `clipboard`. |
| `open-path` | `open-path "<template>"` | Opens a file inside the checkout; under `open-path`. |
| `open-url` | `open-url "https://<host>/<template>"` or `open-url "{url}"` | Shows a page in the person's browser; under `open-url:<host>`. A value is filled as it is, and the finished address is opened only as it stands: `https`, the granted site's full name, no port and no user name. |
| `open` | `open "<surface>"` | Opens another surface of the extension; an overlay's `open` key must be a function key or carry ctrl or alt. |
| `run` | `run "<program>" "<arg>"…` | Runs a program, confined where the machine can, and applies the envelope it answers. |
| `agent-prompt` | `agent-prompt "<text>" target="self"` or `skill="<plugin>:<skill>"` | Types a prompt into an agent, shown first and never queued; under `agent:prompt`, or `agent:prompt:auto` with `when=`. |
| `agent-restart` | `agent-restart target="self"` | Starts an agent's harness on a new conversation, always asked; under `agent:restart`. |
| `focus-agent` | `focus-agent target="{id}"` | Puts an agent's pane in front; under `agent:observe`. |

An action is `action "<id>" label=… on="<surface>" key=… confirm=… { <does> }`. `key` is a suggestion, modifiers joined by `-` (`ctrl`, `alt`, `shift`) before a printable character or one of `enter`, `esc`, `tab`, `space`, `backspace`, `delete`, `insert`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1`, `f2`, `f3`, `f4`, `f5`, `f6`, `f7`, `f8`, `f9`, `f10`, `f11`, `f12`. An action with `confirm`, and one that reaches an agent, needs a modifier. Inside its block, `with "ui.<id>" "form.<id>" "form.*"` names the UI state and form fields its input receives, and after a `run` or `call`, `then { agent-prompt "…{answer.<field>}…" target=… }` types a prompt filled from the first step's answer, on a gesture only, under `agent:prompt`.

## The envelope

| member | what |
|---|---|
| `data` | What the source's views bind; required. |
| `refresh` | Source ids to ask again. |
| `toast` | A line the workspace shows briefly. |
| `notice` | A line said on the surface until the next answer. |
| `store` | Keys of the extension's store to replace, `null` removing one; under `store`. |
| `notify` | `{title, body}`: a notification, attributed; under `notify`. |
| `sound` | A cue: `done`, `attention` or `error`; under `notify`. |

A script answers the envelope; a program answers it or a bare value, read as its `data`. Any other member fails the answer.

## Preferences

| kind | holds |
|---|---|
| `text` | Text. |
| `number` | A number, between `min` and `max` when given. |
| `toggle` | `#true` or `#false`. |
| `choice` | One of the values listed after its name. |
| `secret` | Kept in the system's keychain, read only by `fetch`'s `secret` option. |

## Icons

| icon | for |
|---|---|
| `clock` | Time of day, a duration, a schedule. |
| `timer` | Time running out: a countdown, an hourglass. |
| `calendar` | A day, a date, a sprint. |
| `check` | Done, passing, accepted. |
| `cross` | Failed, refused, closed. |
| `warning` | Needs attention. |
| `info` | A note, more to read. |
| `error` | An error, something blocked. |
| `bell` | A notification, an alert. |
| `git-branch` | A branch. |
| `commit` | A commit. |
| `merge` | A merge. |
| `pull-request` | A pull or merge request. |
| `issue` | An issue, a ticket. |
| `tag` | A tag, a label, a release. |
| `star` | A favourite, a rating. |
| `heart` | Liked, healthy. |
| `user` | A person. |
| `folder` | A directory. |
| `file` | A file. |
| `lock` | Locked, private, secret. |
| `link` | A link, a reference. |
| `download` | Pulled in, received. |
| `upload` | Pushed out, sent. |
| `play` | Run, start. |
| `pause` | Paused, held. |
| `stop` | Stopped. |
| `refresh` | Ask again, sync. |
| `search` | Find. |
| `settings` | Settings, configuration. |
| `home` | Home, the start. |
| `terminal` | A shell, a command. |
| `code` | Source code. |
| `database` | A database. |
| `server` | A server, a host. |
| `cloud` | A remote, a service. |
| `bug` | A bug. |
| `rocket` | A deploy, a launch. |
| `bolt` | Fast, power, an event. |
| `chart` | A chart, a metric. |
| `list` | A list. |
| `mail` | A message, an inbox. |
| `comment` | A comment, a reply. |
| `eye` | Watched, visible. |
| `package` | A package, a build. |
| `shield` | Protected, security. |
| `key` | A key, a credential. |
| `cpu` | A processor, load. |
| `gauge` | A meter, usage. |

`Icon "<name>"` draws one of these in the glyph set the operator chose. An idea they do not hold is declared in the manifest, `icon "<name>" nerd="…" unicode="…" ascii="…"`, with all three: `nerd` one character of a Nerd Font's private use area, `unicode` one character drawn as text, `ascii` one or two printable characters. A view or a lookup table that writes an icon glyph loose — from a Nerd Font, or a pictograph a terminal draws from its emoji font — is refused.

## Catalog

A view names these nodes, PascalCase. A property's value is a literal, a `{field}` reference or text mixing both, except a `name`, which is a literal: identity never depends on data. In a composed answer every value is a literal.

### Properties every node takes

| property | value | what | composed |
|---|---|---|---|
| `each` | name | Repeat this node once per item of a list field. | no |
| `when` | name | Draw only while the field is present: not missing, null, false, empty or zero. | no |
| `unless` | name | Draw only while the field is absent. | no |
| `show` | name | Draw only while a UI value equals a declared literal: `ui.<id>=<value>`. | no |
| `show-any` | name | Draw while any of several `ui.<id>=<value>` pairs, comma-separated, holds. | no |
| `grow` | flag | Take a share of what is left of the row. | yes |
| `min-width` | count | Never draw narrower than this many columns. | yes |
| `sticky` | flag | Keep this node in sight while what follows it scrolls: `#true` on the nodes that open the view. | yes |

### `Icon`

An icon by name, drawn in the glyph set the operator chose: one of the host's (`clock`, `git-branch`, `check`…) or one the manifest declares with `icon`.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Box`

A flex container: its children in a `direction`, `gap` apart, onto a next line when `wrap` and they do not fit, inside `padding`, on a `ground` and within a `border`, every colour a role.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `direction` | `column` · `row` | How a box's children run: `column` (one under another) or `row`. |
| `wrap` | flag | In a `row` box, move the children that do not fit onto a next line. |
| `gap` | count | Rows (in a `Stack` or between a `List`'s items) or columns (in a `Row`) between children, and in a `Box` both. |
| `width` | cells or `N%` | How wide: a number of cells, or `N%` of what holds it. |
| `height` | count | How many rows it takes: a chart's bars, a picture's, a sprite's or a box's height. |
| `padding` | count | Cells kept free inside the edge, on every side. |
| `padding-x` | count | Cells kept free inside the left and right edges. |
| `padding-y` | count | Rows kept free inside the top and bottom edges. |
| `justify` | `start` · `center` · `end` · `between` | Where a line of a box's children sits: `start`, `center`, `end`, or `between` them. |
| `ground` | role | The role whose hue fills the box; text on it takes an ink chosen to read on it. |
| `tone` | `solid` · `soft` | `solid` draws the ground in the role's hue, `soft` lightens it toward the surface. |
| `border` | `none` · `line` · `round` · `heavy` | A frame the host draws inside the box: `none`, `line`, `round` or `heavy`. |
| `border-role` | role | The role the border is drawn in. |

### `Stack`

Its children one under another, `gap` rows apart.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `gap` | count | Rows (in a `Stack` or between a `List`'s items) or columns (in a `Row`) between children, and in a `Box` both. |

### `Row`

Its children side by side, `gap` columns apart; `grow` children share what is left, the rest are placed by `align`.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `gap` | count | Rows (in a `Stack` or between a `List`'s items) or columns (in a `Row`) between children, and in a `Box` both. |
| `align` | `start` · `center` · `end` | Where a row with nothing that grows sits: `start`, `center` or `end`. |

### `Text`

Text in a role, `strong` for emphasis; with `truncate` one line cut with an ellipsis, otherwise a paragraph that wraps.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |
| `strong` | flag | Emphasis. |
| `truncate` | flag | One line, cut with an ellipsis, instead of a paragraph that wraps. |
| `marquee` | flag | A cut line slides sideways under the pointer to show all of itself, unless it stands in something the pointer presses (a list's row), which keeps the pointer; `marquee=#false` keeps it cut. |
| `href` | `https://…` or `{field}` | The page this text is a link to: `https://<host>/…` of a site wanted as `open-url:<host>`, or one reference to a whole address. |

### `Badge`

A short label on a ground of its role's colour.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Marks`

Role-coloured marks in a row, one per `Mark`.

- Holds: `Mark`.

### `Mark`

One mark of a `Marks`, in its role's colour.

- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Pips`

`done` of `total` as a row of filled and empty pips.

- Holds no other node.

| property | value | what |
|---|---|---|
| `done` | count | How many pips are filled. |
| `total` | count | How many pips there are. |

### `Progress`

A bar: one fill at `ratio`, or one segment per `Segment`.

- Holds: `Segment`.

| property | value | what |
|---|---|---|
| `ratio` | number | How full, from 0 to 1. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |
| `style` | `block` · `line` | `block` fills the bar with blocks; `line` draws a thin line over a quiet track. |

### `Segment`

One segment of a `Progress`: as wide as its `weight`, filled to its `ratio`, in its role.

- Holds no other node.

| property | value | what |
|---|---|---|
| `weight` | number | How wide, relative to the other segments. |
| `ratio` | number | How full, from 0 to 1. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `List`

Rows repeated over `each`; with an `id`, the host holds which one is selected; `filter="ui.<id>"` keeps the rows whose fields hold what a `Field` has typed; `action` runs on a click on a row, or Enter on the selected one, handed that row's item; `gap` parts the rows, and belongs to none of them.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |
| `empty` | text | What to draw when there are no rows. |
| `filter` | name | `ui.<id>` of a `Field`: keep only the rows whose fields hold its text. |
| `action` | name | The action a press records, by name. |
| `gap` | count | Rows (in a `Stack` or between a `List`'s items) or columns (in a `Row`) between children, and in a `Box` both. |

### `Table`

Named columns, one argument per heading; each child `Row` is a line whose children are its cells. With an `action` or an `id` its lines are chosen and pressed as a `List`'s rows are; without either it answers nothing.

- Arguments: text, optional; text, optional; text, optional; text, optional; text, optional; text, optional; text, optional; text, optional.
- Holds: `Row`.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |
| `empty` | text | What to draw when there are no rows. |
| `action` | name | The action a press records, by name. |

### `Tabs`

A choice the host holds as `ui.<id>`; `show="ui.<id>=<value>"` picks what is drawn under it.

- Holds: `Tab`.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |

### `Tab`

One choice of a `Tabs`: its label, and the `value` `show` compares with.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `value` | name | What `show` compares the choice with, and what a chosen one is held as. |

### `Toggle`

A switch the host holds as `ui.<id>`, `on` at first when given.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |
| `on` | flag | Whether the switch starts on. |

### `Button`

A label that records its `action` with its `item` when pressed.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `action` | name | The action a press records, by name. |
| `item` | any value | What the action receives: a field, or `{.}` for the whole item. |
| `primary` | flag | The button the surface means to be pressed next, drawn in the accent; one per surface. |

### `Activity`

A mark the host animates while `busy`.

- Holds no other node.

| property | value | what |
|---|---|---|
| `agent` | name | The agent whose activity this mark follows. |
| `busy` | flag | Whether the mark is animated. |

### `Elapsed`

The time since `since`, or what is left until `until` as a clock (`24:58`), ticked by the host.

- Holds no other node.

| property | value | what |
|---|---|---|
| `since` | text | A timestamp: milliseconds, or an RFC 3339 date. |
| `until` | text | When it ends, a timestamp as `since` takes: the clock counts down to it. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Log`

Lines, each a string or an object with `text` and a `role`.

- Holds no other node.

| property | value | what |
|---|---|---|
| `lines` | any value | A list field of lines, or one string of several. |

### `Rule`

A hairline across the width, with its label when given.

- Arguments: text, optional.
- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Details`

Key/value pairs, one `Entry` each, with the keys in one aligned column.

- Holds: `Entry`.

### `Entry`

One pair of a `Details`: its key, then its value, in its role.

- Arguments: text; text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Markdown`

Text written in Markdown: headings, lists, quotes, emphasis and fenced code, wrapped.

- Arguments: text.
- Holds no other node.

### `Code`

A block of code highlighted for its `language`, one row per line, cut rather than wrapped.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `language` | text | The language the code is highlighted for, such as `rust` or `json`. |

### `Gauge`

A labelled meter at `ratio`, in `role` until it reaches `warning` or `danger`.

- Arguments: text, optional.
- Holds no other node.

| property | value | what |
|---|---|---|
| `ratio` | number | How full, from 0 to 1. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |
| `warning` | number | The ratio from which the gauge is drawn in the `warning` role. |
| `danger` | number | The ratio from which the gauge is drawn in the `danger` role. |

### `Chart`

A list of numbers (`series`) as one `sparkline` row or as `bar`s `height` rows tall.

- Holds no other node.

| property | value | what |
|---|---|---|
| `series` | any value | A list field of numbers. |
| `kind` | `sparkline` · `bar` | `sparkline` (one row) or `bar` (columns `height` rows tall). |
| `height` | count | How many rows it takes: a chart's bars, a picture's, a sprite's or a box's height. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Stat`

A figure and its label, with a `delta` in its role when given.

- Arguments: text; text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `delta` | text | A change beside the figure, such as `+12%`, in `role`. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Digits`

A figure five rows tall in block digits: its text, or with `until` what is left until then as a clock, ticked by the host. Digits, `:`, `.` and `-`; other text is drawn as one line.

- Arguments: text, optional.
- Holds no other node.

| property | value | what |
|---|---|---|
| `until` | text | When it ends, a timestamp as `since` takes: the clock counts down to it. |
| `role` | role | The semantic colour, or `{table:field}` to look one up. |

### `Kbd`

A key, drawn as the workspace draws its own keys.

- Arguments: text.
- Holds no other node.

### `Grid`

Its children as tiles, in as many columns as fit their `min-width`, row by row.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `gap` | count | Rows (in a `Stack` or between a `List`'s items) or columns (in a `Row`) between children, and in a `Box` both. |

### `Cells`

A grid of characters, `rows` a list of rows of `{ch, role}` (or plain text), with `regions` (`{x, y, w, h, action, item}`) running a declared action when clicked. Colour comes from roles only.

- Holds no other node.

| property | value | what |
|---|---|---|
| `rows` | any value | A list of rows, each a list of `{ch, role}` cells or a plain string. |
| `regions` | any value | A list of `{x, y, w, h, action, item}`: a click inside runs `action` with `item`. |

### `Image`

A picture: a PNG, JPEG or GIF inside the extension, or `scratch:<name>` its program wrote, fitted to `height` rows; `alt` where the terminal draws none.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `alt` | text | What stands in for the picture where the terminal draws none. |
| `height` | count | How many rows it takes: a chart's bars, a picture's, a sprite's or a box's height. |

### `Sprite`

A declared sprite playing `state` (or its fallback), on the host's clock.

- Arguments: name.
- Holds no other node.

| property | value | what |
|---|---|---|
| `state` | text | The state to play: one of the sprite's, or its fallback otherwise. |
| `height` | count | How many rows it takes: a chart's bars, a picture's, a sprite's or a box's height. |

### `Select`

One of its `Choice`s, held by the host as `ui.<id>`, stepped with its arrows or Enter; the first until one is chosen.

- Arguments: text, optional.
- Holds: `Choice`.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |

### `Choice`

One option of a `Select`: its label, and the `value` held when chosen.

- Arguments: text.
- Holds no other node.

| property | value | what |
|---|---|---|
| `value` | name | What `show` compares the choice with, and what a chosen one is held as. |

### `Field`

A line of text the host holds as `ui.<id>` while the operator types into it; `placeholder` stands in while it is empty.

- Arguments: text, optional.
- Holds no other node.

| property | value | what |
|---|---|---|
| `id` | name | The name the host keeps this node's state under, as `ui.<id>`. |
| `placeholder` | text | What the field says while nothing is typed. |

### `Form`

Its `Field`s and `Select`s, and a button (`submit`) running `action` with them as `form.<id>`, cleaned like any item. Give its `item` an `id`: what is typed is kept while the item is the same one, and without an `id` any change to the item ends it.

- Holds: `Box`, `Icon`, `Stack`, `Row`, `Text`, `Badge`, `Marks`, `Pips`, `Progress`, `List`, `Table`, `Tabs`, `Toggle`, `Button`, `Activity`, `Elapsed`, `Log`, `Rule`, `Details`, `Markdown`, `Code`, `Gauge`, `Chart`, `Stat`, `Digits`, `Kbd`, `Grid`, `Cells`, `Image`, `Sprite`, `Select`, `Field`, `Form`.

| property | value | what |
|---|---|---|
| `action` | name | The action a press records, by name. |
| `submit` | text | The form's button label; `Send` when it names none. |
| `item` | any value | What the action receives: a field, or `{.}` for the whole item. |

### Roles

| role | when |
|---|---|
| `default` | Body text. |
| `muted` | Supporting text a reader skims past. |
| `secondary` | Labels and headings of a group. |
| `bright` | What the eye should land on first. |
| `inactive` | Something switched off or not reachable. |
| `accent` | The extension's one point of emphasis. |
| `dim` | Quieter than muted, still readable. |
| `faint` | Hints, placeholders and empty states. |
| `info` | Neutral status: a version, a count, a note. |
| `success` | Done, passing, healthy. |
| `warning` | In progress, waiting, needs attention. |
| `danger` | Failed, blocked, destructive. |
| `heat-0` | How much, in one hue from `heat-0` (none) to `heat-4` (the most): a map's empty cell. |
| `heat-1` | How much: the least of something. |
| `heat-2` | How much: more. |
| `heat-3` | How much: more still. |
| `heat-4` | How much: the most. |

