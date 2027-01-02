# extension-icons Specification

## Purpose
Says which icons the host offers an extension by name, and that each of them
is drawn in every glyph set, so an author never ships a blank.

## Requirements

### Requirement: Every icon the host lists draws something
Every icon the host lists for extensions SHALL have a glyph in each glyph
set the host ships, and the host SHALL have no icon for extensions that its
list leaves out. A theme of the operator's MAY still leave one empty, which
draws nothing.

#### Scenario: The comment icon without a Nerd Font
- **WHEN** a view declares `Icon "comment"` and the operator uses the default or the ASCII glyph set
- **THEN** a one-cell mark is drawn in the role the view gives

#### Scenario: The review count the host draws itself
- **WHEN** the workspace bar shows UZE's own count of review comments in the default or the ASCII glyph set
- **THEN** it reads `1 draft` with no mark before it, as it did

### Requirement: An icon nobody declares is refused with what it is close to
The check SHALL refuse a name that is neither the host's nor the manifest's
wherever the view's own text gives it: as an `Icon`'s argument, or as an
entry or default of a lookup table an `Icon` reads. It SHALL suggest the
names it is close to, three at most, by spelling or by a word they share,
or else say where the list is. An empty entry SHALL mean no icon. The
language server SHALL say the same at the same place.

#### Scenario: A name with a word of the host's
- **WHEN** a view writes `Icon "git-merge"`
- **THEN** the check fails at that line suggesting `merge`

#### Scenario: A misspelled name
- **WHEN** a view writes `Icon "calender"`
- **THEN** the check fails asking whether `calendar` was meant

#### Scenario: A table that names an icon
- **WHEN** `lookup "mark" { merged "git-merge"; open "" }` is read by `Icon "{mark:state}"`
- **THEN** the check fails at the `merged` entry and accepts the `open` one

#### Scenario: A table with one version per locale
- **WHEN** an `Icon` reads `{mark:state}` and the view declares `mark` for `en` and for `pt`, the second with `default="zebra"`
- **THEN** the check fails at that `default`

### Requirement: An icon the data names never breaks a surface
A name that arrives as data, and one an installed extension's lookup table
gives, SHALL draw nothing when no icon has it, and the rest of the surface
SHALL be drawn. The inspector SHALL say which name had no icon, and the
check SHALL warn of one a fixture gives.

#### Scenario: An installed extension that passed an earlier check
- **WHEN** an extension installed before this rule has a lookup table naming `git-merge` for an `Icon`
- **THEN** it loads and draws as it did, with nothing in that icon's place, and its next `uze agent plugin check` fails

#### Scenario: The author looks for the missing icon
- **WHEN** a source answers `git-merge` for `Icon "{state}"` and the author opens the inspector
- **THEN** the node says there is no icon `git-merge`

### Requirement: The reference ships with the author Skill
The generated extension reference, with every icon, node and property,
SHALL be installed with the author Skill, beside the page that points to
it, and a build SHALL fail when either copy differs from what the contract
generates.

#### Scenario: An agent looks up the icons
- **WHEN** an agent follows the author Skill's link to the icon list in a project that is not UZE's repository
- **THEN** the file is in the installed Skill and lists every icon the check accepts
