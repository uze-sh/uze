# Extension components

What an extension can draw in the workspace, one component at a time: what it is for, a recording of it, and the KDL that draws it. Use it to choose a component; to learn to write an extension, read the `uze:author` Skill's [extension reference](../../../plugins/uze/skills/author/references/extension.md), and for every property and its values, the [catalog reference](../reference.md#catalog).

Owner: [`extensions/showcase`](../../../extensions/showcase), [`extensions/surfaces`](../../../extensions/surfaces) and [`extensions/links`](../../../extensions/links). Every snippet is copied from them and every recording is of them running in the workspace, so a component that changes is changed there first. `tests/architecture/component_catalog.rs` fails when a component has no screen, no section or no recording here.

## Run it yourself

Run `uze workspace`, open the Marketplace, choose `extensions`, and install `showcase` and `surfaces`.

Open an agent, and each screen has a door in the bar under it. Both draw as soon as they are installed: they run nothing, so there is nothing to allow or enable. A third, `links`, asks to open pages of uze.sh, and its names are plain text until you allow it. Switch any of them off in the Marketplace. From a checkout of this repository, `make try` installs this checkout's uze and makes a project with the showcase in it.

To record the page again after a change, run `python3 .demo/components/record.py`, or name the recordings to make: `python3 .demo/components/record.py button form`. The agent in the recordings is a stand-in that prints one line.

## How to read a snippet

- `{name}` is a field of the data the surface's `source` answered. Inside a node with `each`, it is a field of the item.
- A colour is a role, such as `success` or `muted`, never a value. `{tone:state}` looks the role up in a `lookup` of the same file: see [Lookup](#lookup).
- Every node also takes the [properties every node takes](../reference.md#properties-every-node-takes), such as `grow`, `min-width` and `when`.
- A component whose recording does not move is a still: nothing in it answers a key or a click.

## Layout

Source: [`showcase/layout.uze`](../../../extensions/showcase/layout.uze).

### `Stack`

Puts its children one under another.

![Three lines one under another, a blank row between them](media/stack.gif)

```kdl
Stack gap=1 {
    Text "Read the plan"
    Text "Write the failing test"
    Text "Make it pass"
}
```

Most views are one `Stack` that holds the rest. A view, a drawer and an overlay scroll when it is taller than they are; a section says how many rows are left out.

Properties: [`Stack`](../reference.md#stack).

### `Row`

Puts its children side by side.

![A file name on the left with its added and removed lines on the right, and a centred pair under it](media/row.gif)

```kdl
Stack gap=1 {
    Row gap=2 {
        Text "src/limiter.rs" grow=#true
        Text "+42" role="success"
        Text "-7" role="danger"
    }
    Row gap=2 align="center" {
        Text "centred"
        Text "as one" role="muted"
    }
}
```

`grow` on one child pushes the next ones to the far edge at any width. In a narrow surface, give the text that may be cut `truncate=#true`.

Properties: [`Row`](../reference.md#row).

### `Box`

Draws a card: a ground, a border and padding around what it holds.

![Four cards filled with the colour of their state, and a framed one](media/box.gif)

```kdl
Box direction="row" wrap=#true gap=1 {
    Box each="services" width="30%" height=3 padding-x=1 ground="{ground:state}" tone="soft" {
        Text "{name}" strong=#true
        Text "{state}"
    }
    Box width="30%" border="round" border-role="info" padding-x=1 {
        Text "framed"
    }
}
```

A width in `%` follows the surface. With `wrap`, a card that does not fit moves to the next line.

Properties: [`Box`](../reference.md#box).

### `Grid`

Lays tiles out in as many columns as fit.

![Four services as tiles in three columns](media/grid.gif)

```kdl
Grid gap=2 {
    Stack each="services" min-width=20 {
        Text "{name}" strong=#true
        Text "{region}" role="muted"
    }
}
```

The tile's `min-width` decides the columns, so the same view is one column in a drawer and four in a wide frame.

Properties: [`Grid`](../reference.md#grid).

## Text

Source: [`showcase/text.uze`](../../../extensions/showcase/text.uze).

### `Text`

Writes text in a role.

![A bold heading, a wrapped paragraph, the same paragraph cut to one line, and three words in state colours](media/text.gif)

```kdl
Stack gap=1 {
    Text "What the eye lands on first" strong=#true
    Text "{note}"
    Text "{note}" role="muted" truncate=#true
    Row gap=2 {
        Text "passed" role="success"
        Text "waiting" role="warning"
        Text "failed" role="danger"
    }
}
```

Text wraps unless it has `truncate`. A cut line slides under the pointer to show the rest, except in a row that can be pressed.

Properties: [`Text`](../reference.md#text).

### `Icon`

Draws an icon by name.

![Twelve icons, each with its name](media/icon.gif)

```kdl
Grid gap=2 {
    Row gap=1 each="icons" min-width=16 {
        Icon "{.}" role="info"
        Text "{.}" role="muted"
    }
}
```

The glyph follows the icon set the person chose, ASCII included, so never type a glyph into a `Text`. The names are in the [icon list](../reference.md#icons).

Properties: [`Icon`](../reference.md#icon).

### `Badge`

Marks something with a short label.

![Five request states as badges, each in its colour](media/badge.gif)

```kdl
Row gap=1 {
    Badge "draft"
    Badge "in review" role="info"
    Badge "merged" role="success"
    Badge "stale" role="warning"
    Badge "closed" role="danger"
}
```

It is read, not pressed. For something to press, use a `Button`.

Properties: [`Badge`](../reference.md#badge).

### `Kbd`

Names a key the way the workspace does.

![A key beside what it does](media/kbd.gif)

```kdl
Row gap=1 {
    Kbd "ctrl+r"
    Text "asks again" role="muted"
}
```

It only draws the key. An [action](../reference.md#actions) with a `key` is what answers it.

Properties: [`Kbd`](../reference.md#kbd).

## Blocks

Sources: [`showcase/blocks.uze`](../../../extensions/showcase/blocks.uze) and [`showcase/structure.uze`](../../../extensions/showcase/structure.uze).

### `Markdown`

Draws text written in Markdown.

![A heading, a paragraph, a list and a quote drawn from Markdown](media/markdown.gif)

```kdl
Markdown "{plan}"
```

It wraps to the width it has.

Properties: [`Markdown`](../reference.md#markdown).

### `Code` and `Rule`

`Code` draws highlighted code, one row per line. `Rule` draws a line across the width, with a label when it has one.

![A labelled line across the view, and a highlighted Rust function under it](media/code.gif)

```kdl
Rule "The change"
Code "{snippet}" language="rust"
```

A line of code is cut at the edge, never wrapped.

Properties: [`Code`](../reference.md#code), [`Rule`](../reference.md#rule).

### `Details` and `Entry`

Lists pairs, with the keys in one aligned column.

![Three pairs in a drawer, their values aligned in one column](media/details.gif)

```kdl
Details {
    Entry "Plan" "{plan_name}" role="info"
    Entry "Branch" "{branch}"
    Entry "Resets in" "{resets}" role="warning"
}
```

Properties: [`Details`](../reference.md#details), [`Entry`](../reference.md#entry).

## Lists

Source: [`showcase/runs.uze`](../../../extensions/showcase/runs.uze). In a docked drawer, as in these recordings, a click gives it the keyboard.

### `Tabs` and `Tab`

Chooses which part of the view is drawn.

![A press on notes swaps the runs for the notes](media/tabs.gif)

```kdl
Tabs id="shown" sticky=#true {
    Tab "Runs" value="runs"
    Tab "Notes" value="notes"
}
```

```kdl
List each="notes" gap=1 show="ui.shown=notes" {
    Text "{title}" strong=#true
    Text "{body}" role="muted"
}
```

The host holds the choice as `ui.<id>`, and `show` on any node compares with it. The first tab is chosen until one is pressed. Tab and Shift+Tab step through them. The labels are drawn lowercase.

Properties: [`Tabs`](../reference.md#tabs), [`Tab`](../reference.md#tab).

### `Table`

Draws rows under named columns.

![The selection moves down three runs, and Enter opens the third](media/table.gif)

```kdl
Table "Run" "State" each="runs" action="open-run" show="ui.shown=runs" {
    Row {
        Text "{name}"
        Row gap=1 { Icon "{mark:state}" role="{tone:state}"; Text "{state}"; }
    }
}
```

```kdl
lookup "mark" {
    passed "check"
    failed "cross"
    running "clock"
    waiting "pause"
}
```

With an `action`, ↑↓ choose a row, Enter runs the action on it and a click does both. Nothing is selected until a row is chosen. Without an `action` or an `id`, the table is only read.

Give every state an icon. An `Icon` with none takes no room, so the text after it moves left and the column no longer lines up; where a state has nothing to show, `min-width=1` on the `Icon` keeps its place.

Properties: [`Table`](../reference.md#table).

### `List`

Repeats what it holds, once per item.

![The notes scroll under the tabs](media/list.gif)

```kdl
List each="notes" gap=1 show="ui.shown=notes" {
    Text "{title}" strong=#true
    Text "{body}" role="muted"
}
```

It answers the keyboard as a `Table` does. The blank row `gap` leaves belongs to no item, so a click on it does nothing. `empty` is what to say when there are none.

Properties: [`List`](../reference.md#list).

### A head that stays: `sticky`

Keeps the top of a view in sight while the rest scrolls.

![The runs scroll down and back while the tabs and the count stay](media/sticky.gif)

```kdl
Tabs id="shown" sticky=#true {
    Tab "Runs" value="runs"
    Tab "Notes" value="notes"
}
Row sticky=#true gap=1 show="ui.shown=runs" {
    Icon "list" role="muted"
    Text "{count} runs, newest first" role="muted"
}
Row sticky=#true gap=1 show="ui.shown=notes" {
    Icon "comment" role="muted"
    Text "{note_count} notes" role="muted"
}
```

Only the first nodes of a view can stay. They do while they take at most half of the surface's rows and leave at least three under them; in a shorter one they scroll with the rest.

## Measures

Source: [`showcase/measures.uze`](../../../extensions/showcase/measures.uze).

### `Stat`

Shows one figure and what it counts.

![Three figures with their labels, one with its change](media/stat.gif)

```kdl
Grid min-width=22 gap=2 {
    Stat "{cost.today}" "Spent today" delta="{cost.delta}" role="warning"
    Stat "{tokens}" "Tokens this block"
    Stat "{sessions}" "Sessions"
}
```

Properties: [`Stat`](../reference.md#stat).

### `Gauge`

Shows how full something is, and when that is too much.

![Three meters, in the info, warning and danger colours](media/gauge.gif)

```kdl
Gauge "Opus" ratio="{window.opus}" role="info" warning=0.7 danger=0.9
Gauge "Sonnet" ratio="{window.sonnet}" role="info" warning=0.7 danger=0.9
Gauge "Haiku" ratio="{window.haiku}" role="info" warning=0.7 danger=0.9
```

The colour changes by itself at `warning` and at `danger`.

Properties: [`Gauge`](../reference.md#gauge).

### `Chart`

Draws a list of numbers as a line of text or as bars.

![A sparkline of the last hour, and bars for seven days](media/chart.gif)

```kdl
Row gap=2 {
    Text "last hour" role="muted" min-width=10
    Chart series="{burn}" kind="sparkline" role="accent" grow=#true
}
Chart series="{daily}" kind="bar" height=4 role="info"
```

One number takes one column. When they do not all fit, the latest are kept.

Properties: [`Chart`](../reference.md#chart).

## Status

Source: [`showcase/status.uze`](../../../extensions/showcase/status.uze).

### `Progress` and `Segment`

Shows how far something is, as one bar or as one segment per part.

![A block bar, a thin line, and a bar of three phases: done, 70% done and not started](media/progress.gif)

```kdl
Stack gap=1 {
    Progress ratio=0.6 role="info"
    Progress ratio=0.6 role="info" style="line"
    Progress {
        Segment each="phases" weight="{plans}" ratio="{done}" role="{tone:state}"
    }
}
```

A segment is as wide as its `weight`, so a bar can show parts of different sizes, and what is left of it is a thin track. Here the first phase is done, the second, the widest, is 70% done, and the third has not started.

Properties: [`Progress`](../reference.md#progress), [`Segment`](../reference.md#segment).

### `Pips`

Counts a few things done out of a few.

![Two filled pips of five](media/pips.gif)

```kdl
Row gap=1 {
    Text "Reviews"
    Pips done=2 total=5
}
```

For more than about ten, use a `Progress`.

Properties: [`Pips`](../reference.md#pips).

### `Marks` and `Mark`

Shows the state of each thing in a series, one mark each.

![Six builds as coloured marks in a row, no two neighbours alike](media/marks.gif)

```kdl
Row gap=1 {
    Text "Last builds"
    Marks {
        Mark each="builds" role="{tone:.}"
    }
}
```

Marks touch, so neighbours in the same role read as one longer mark. Where the count matters, say it beside them.

Properties: [`Marks`](../reference.md#marks), [`Mark`](../reference.md#mark).

### `Activity`

Says that something is running.

![A mark turning beside Building, and a still one beside Idle](media/activity.gif)

```kdl
Stack {
    Row gap=1 {
        Activity busy=#true
        Text "Building"
    }
    Row gap=1 {
        Activity busy=#false
        Text "Idle" role="muted"
    }
}
```

The host animates it. The source does not need to answer again for it to move.

Properties: [`Activity`](../reference.md#activity).

### `Elapsed`

Counts the time since a moment, or what is left until one.

![The time since a date, and a clock counting down to another](media/elapsed.gif)

```kdl
Stack gap=1 {
    Row gap=1 {
        Text "Project started" min-width=16
        Elapsed since="{started}" role="info" min-width=12
    }
    Row gap=1 {
        Text "Release in" min-width=16
        Elapsed until="{release}" role="warning" min-width=12
    }
}
```

The host ticks it, as with `Activity`. Give it a `min-width` inside a `Row`, so the clock is not cut when it gains a digit.

Properties: [`Elapsed`](../reference.md#elapsed).

### `Digits`

Shows one figure large enough to read from across the room.

![24:58 in large digits](media/digits.gif)

```kdl
Digits "24:58" role="warning"
```

It takes five rows. With `until` instead of a text it counts down.

Properties: [`Digits`](../reference.md#digits).

### `Log`

Shows the lines a command printed.

![Three test results in the colour of their outcome, under the command that ran](media/log.gif)

```kdl
Log lines="{log}"
```

A line is a text, or an object with `text` and a `role`.

Properties: [`Log`](../reference.md#log).

## Input

Source: [`showcase/input.uze`](../../../extensions/showcase/input.uze). Every one of them answers a click, and the keyboard in a view and in an overlay: → moves to the next one and ← to the one before, around at either end, and Enter or Space does what a click does. From a row chosen with ↑↓, → goes to that row's own. Where a view has no `Tabs`, Tab and Shift+Tab move the same way. Give each repeated item an `id`, so what the keyboard is on stays with its item when the data changes. A drawer that holds the keys answers only Tab, Shift+Tab and Enter, since the rest are the agent's. A button in a drawer's header is never stopped at: it has its `key`.

### `Button`

Runs one of the extension's actions.

![The arrows reach billing's deploy, Enter asks Deploy billing?, and confirming opens a card](media/button.gif)

```kdl
List each="services" gap=1 {
    Row gap=2 {
        Text "{name}" grow=#true
        Button "Logs" action="press" item="{.}"
        Button "Deploy" action="deploy" item="{.}"
    }
}
```

```kdl
action "deploy" label="Deploy" on="input" confirm="Deploy {name}?" {
    open "pressed"
}
```

`item` is what the action receives, and what its `confirm` can name. Give its action a `key` when it deserves one of its own. The question opens on Cancel. The label is drawn lowercase.

Properties: [`Button`](../reference.md#button).

### `Toggle`

Switches something on and off.

![Space on regions shows a region beside each service](media/toggle.gif)

```kdl
Stack gap=1 {
    Toggle "Regions" id="regions"
    List each="services" {
        Row gap=2 {
            Text "{name}" min-width=12
            Text "{region}" role="muted" show="ui.regions=true"
        }
    }
}
```

The host holds it as `ui.<id>`, and nothing runs when it changes.

Properties: [`Toggle`](../reference.md#toggle).

### `Select` and `Choice`

Holds one of a few options.

![Choosing Regions swaps the names for the regions](media/select.gif)

```kdl
Stack gap=1 {
    Select "Show" id="view" {
        Choice "Names" value="names"
        Choice "Regions" value="regions"
    }
    List each="services" {
        Text "{name}" show="ui.view=names"
        Text "{region}" show="ui.view=regions"
    }
}
```

With the keyboard on it, Enter moves to the next option. Where the options do not fit side by side, only the chosen one is drawn, and a click moves to the next too.

Properties: [`Select`](../reference.md#select), [`Choice`](../reference.md#choice).

### `Field`

Takes a line of text.

![Typing eu- leaves two services in the list](media/field.gif)

```kdl
Stack gap=1 {
    Field "Filter" id="query" placeholder="a name or a region"
    List each="services" filter="ui.query" empty="Nothing matches" {
        Row gap=2 {
            Text "{name}" min-width=12
            Text "{region}" role="muted"
        }
    }
}
```

A click starts typing, or Enter with the keyboard on it, and Esc stops. In a drawer, typing also stops when the keyboard goes back to the agent or the field leaves the screen, and until it starts every letter is the agent's. The drawer's edge is heavy while it lasts. A list with `filter` narrows as the person types, with nothing run.

Properties: [`Field`](../reference.md#field).

### `Form`

Sends several inputs to one action.

![A name typed, an access chosen, and the question that names both](media/form.gif)

```kdl
Form action="invite" submit="Invite" {
    Field "Who" id="who" placeholder="a name"
    Select "Access" id="access" {
        Choice "Reader" value="reader"
        Choice "Writer" value="writer"
    }
}
```

```kdl
action "invite" label="Invite" on="input" confirm="Invite {form.who} as {form.access}?" {
    with "form.*"
    open "pressed"
}
```

While typing, Tab moves to the next input and Enter sends the form. The action reads only the fields its `with` names.

Properties: [`Form`](../reference.md#form).

## Links

Source: [`links/links.uze`](../../../extensions/links/links.uze). The only one of the three that asks for something: each site a page may open on is a grant, `wants "open-url:uze.sh"`, that the person allows by name. Nothing but their press opens a page.

### A text that opens a page: `href`

Makes a `Text` a link, in a view, a drawer or an overlay.

```kdl
List each="pages" {
    Row gap=2 {
        Text "{title}" href="https://uze.sh/docs/{path}" grow=#true
        Text "{section}" role="muted"
    }
}
```

The site is written in the address and the data fills the rest, so a value chooses the page and never the site. A click opens it, and so does Enter once the keyboard is on it; `ctrl+y` copies the address named at the foot. Until the site is allowed, and wherever the address is not one that may open, the text is only text.

Properties: [`Text`](../reference.md#text).

### An action that opens a page: `open-url`

Opens a page from a button, a row, a key or the index.

```kdl
Row each="picks" gap=2 {
    Text "{title}" grow=#true
    Button "Read" action="read" item="{.}"
}
```

```kdl
action "read" label="Read" on="links" {
    open-url "https://uze.sh/docs/{path}"
}
```

Choose it over `href` when the page is what a control does, or when it deserves a `key` or a `confirm`, which shows the whole address first.

Actions: [`open-url`](../reference.md#actions).

## Media

Source: [`showcase/media.uze`](../../../extensions/showcase/media.uze).

### `Cells`

Draws a map, a cell at a time, and answers a click on an area of it.

![A map of days, where a click on one opens a card](media/cells.gif)

```kdl
Cells rows="{map.rows}" regions="{map.regions}"
```

`rows` and `regions` come from the source, and each region names the action it runs. The `heat-0` to `heat-4` roles say how much.

Properties: [`Cells`](../reference.md#cells).

### `Image`

Shows a picture that ships with the extension.

![Hills at dusk, drawn in half blocks](media/image.gif)

```kdl
Image "media/hills.png" alt="Hills at dusk" height=10
```

The recording is from a terminal without a graphics protocol, where a picture is drawn in half blocks. One that has it shows the picture itself. `alt` stands in where the terminal draws none.

Properties: [`Image`](../reference.md#image).

### `Sprite`

Plays an animation that changes with a state.

![Two small animals, one breathing slowly and one moving fast](media/sprite.gif)

```kdl
Row gap=4 {
    Row gap=1 {
        Sprite "pet" state="ready" height=4
        Text "ready" role="muted"
    }
    Row gap=1 {
        Sprite "pet" state="working" height=4
        Text "working" role="muted"
    }
}
```

```kdl
sprite "pet" sheet="media/pet.png" frame="16x16" columns=4 fallback="ready" {
    state "ready" frames="0-1" fps=2
    state "working" frames="2-5" fps=8
}
```

The manifest declares the sheet and its states. The host plays the frames.

Properties: [`Sprite`](../reference.md#sprite).

## Data

Source: [`showcase/data.uze`](../../../extensions/showcase/data.uze). Not components, but what every component reads its data through.

### Each

`each` repeats a node once per item of a list.

![Two teams with the people of each under it](media/each.gif)

```kdl
Stack gap=1 {
    Stack each="teams" {
        Text "{name}" strong=#true
        Text "{.}, in {^.name}" each="people" role="muted"
    }
}
```

`{.}` is the item itself, and `{^.name}` a field of the item around it.

### When and unless

`when` draws a node only while a field holds something; `unless`, only while it does not.

![The incident of each service, or no incident](media/when.gif)

```kdl
List each="services" {
    Row gap=2 {
        Text "{name}" min-width=12
        Text "{incident}" role="danger" when="incident"
        Text "no incident" role="faint" unless="incident"
    }
}
```

Empty, zero and false count as nothing. To draw by what the person chose, use `show`, as in [`Tabs`](#tabs-and-tab).

### Lookup

A `lookup` turns a value into an icon, a role or a word.

![Each service with the icon and the colour of its state](media/lookup.gif)

```kdl
List each="services" {
    Row gap=1 {
        Icon "{mark:state}" role="{tone:state}"
        Text "{name}" min-width=12
        Text "{state}" role="{tone:state}"
    }
}
```

```kdl
lookup "mark" {
    healthy "check"
    degraded "warning"
    down "cross"
}
```

```kdl
lookup "tone" default="muted" {
    healthy "success"
    degraded "warning"
    down "danger"
}
```

`default` answers a value the table does not have.

### Preferences

`{pref.<id>}` reads what the person set for the extension.

![The team's name and who is on call](media/preference.gif)

```kdl
Stack {
    Text "{pref.team}" strong=#true
    Text "On call: {on_call}" role="muted" when="pref.detail"
}
```

```kdl
preferences {
    text "team" label="Team" default="Platform"
    toggle "detail" label="Show who is on call" default=#true
}
```

The person sets them in the Marketplace, and the view is drawn again as they change.

## Surfaces

Where a view stands. Each is one line of the manifest: [`surfaces/extension.kdl`](../../../extensions/surfaces/extension.kdl). Every option is in the [slots](../reference.md#slots).

### View

Fills the frame. Every recording above with a title and `esc close` under it is one.

```kdl
surface "layout" slot="view" view="layout.uze" source="sample" title="Layout"
```

### Drawer on the right

Stands beside the agent, which gives up the room. [`Table`](#table) is recorded in one.

```kdl
surface "runs" slot="drawer" view="runs.uze" source="runs" title="Runs"
```

### Bar item and floating drawer

The bar item says something in a few words, and a click on it opens a card over the agent.

![A click on 3 ahead in the bar opens a card over the agent's pane](media/surface-drawer.gif)

```kdl
surface "item" slot="bar" view="bar.uze" source="place" opens="card"
```

```kdl
surface "card" slot="drawer" float=#true size="fit" view="card.uze" source="place" title="Card"
```

With `size="fit"` the card is as big as what it holds. The agent's terminal keeps its size under a floating drawer.

### Drawer along the bottom

Gives a wide table the whole width.

![The bottom door opens a drawer under the agent's pane](media/surface-drawer-bottom.gif)

```kdl
surface "bottom" slot="drawer" side="bottom" view="bottom.uze" source="place" title="Bottom"
```

### The row that heads a drawer: `header`

The first row of a drawer holds its name, from the manifest. A view writes that row with a `header`: `title` is its start and `trailing` its end.

![A press on branch swaps the checks for the branch, and a press on open opens a card](media/surface-header.gif)

```kdl
header {
    title "Checks before merging"
    trailing {
        Text "{ahead} ahead" role="muted"
        Tabs id="shown" { Tab "Checks" value="checks"; Tab "Branch" value="branch"; }
        Button "Open" action="open-check"
    }
}
```

```kdl
action "open-check" label="Open the check" on="headed" key="ctrl-y" {
    open "over"
}
```

`trailing` holds short texts and marks, one `Tabs`, and buttons. The tabs choose what the body draws, as they do [in the body](#tabs-and-tab). A button there names an action with a `key`.

Where the drawer is narrower than the row, the title is cut first, then the texts leave, and the button is the last to go. Room that something leaves goes back to the title. What left still answers: an action by its `key`, and the tabs by Tab, once a click gave the drawer the keyboard.

![The drawer's edge is dragged in: the title is cut, then 3 ahead leaves and the title takes some of its room](media/surface-header-narrow.gif)

`title` also takes one `Tabs`, for a drawer whose tabs say what it is:

![The tabs stand where the name would, with a badge at the other end](media/surface-header-tabs.gif)

```kdl
header {
    title { Tabs id="shown" { Tab "Checks" value="checks"; Tab "Branch" value="branch"; } }
    trailing { Badge "{ahead} ahead" role="info"; }
}
```

With `title #false` and no `trailing` there is no row, and the body starts at the top:

![A drawer whose first row is its view's own text](media/surface-header-none.gif)

```kdl
header { title #false; }
```

The door in the bar keeps the manifest's title, whatever the header says. What each region holds is in the [regions](../reference.md#regions).

### Section, band and overlay

The section is a block of the sidebar. The band is the row over the agent's pane, `feat/rate-limit` here. The overlay is the card the section's button opens, and Esc closes it.

![The Surfaces section in the sidebar, whose button opens a card over the frame](media/surface-overlay.gif)

```kdl
surface "block" slot="section" view="section.uze" source="place" title="Surfaces"
```

```kdl
surface "band" slot="band" rows=1 place="top" view="band.uze" source="place"
```

```kdl
surface "over" slot="overlay" view="overlay.uze" source="place" title="Overlay"
```

A section and a band never scroll, so keep them short. A band takes its rows from the agent's pane: draw one only while it has something to say.

### Status row

One row of the sidebar's header, above the agents: `3 ahead` in the recordings above.

```kdl
surface "row" slot="status" view="status.uze" source="place"
```
