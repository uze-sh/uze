## Context

See proposal.md for why, and ADR-063 for the design this belongs to. What the
code holds today:

- `MarketplaceManifest` has a mandatory `plugins` and no
  `deny_unknown_fields`, so an older build should ignore another top-level
  list (not yet proven by a test).
- `Identity { marketplace, plugin, id }` keys consent, secrets, preferences
  and `ext.<plugin>@<marketplace>/<id>.<action>`.
- `Extensions::installed` walks installed plugins and discovers
  `extensions/*/extension.kdl`, reading a linked marketplace's working tree.
- Opening a project that declares a plugin with an extension offers to enable
  it (`extension-consent`). Installing came from `uze add` or `uze install`.
- `uze-application/build.rs` embeds `marketplace.json` and `plugins/`, and `bootstrap.rs`
  reads the bundled plugins out of them. An `extensions/` beside them would ship
  listed and with no bytes.
- `mcp "rtc" plugin=...` is optional, and omitting it means the extension's
  own plugin (`extensions/mcp.rs`).
- `trust.rs` asks whether a package may introduce code a harness executes.
  ADR-041 made running extension code a separate question, answered by grants
  in the workspace.

```
                marketplace (a Git repository)
                marketplace.json
                        |
            +-----------+-----------+
            v                       v
        plugins[]              extensions[]
        plugin.json            extension.kdl
            |                       |
            +-----------+-----------+
                        v
    SHARED: registry, mirror, access, freshness,
            acquisition, name rule
                        |
            +-----------+-----------+
            v                       v
    uze add / install        the workspace
    Engine, Router,          install, grants,
    receipts                 enabled per project
            |                       |
            v                       v
          AGENT                    TUI
```

## Goals / Non-Goals

**Goals:**

- The catalogue says what a thing is; nothing infers it from a package's
  contents.
- An extension is installed, allowed, enabled and removed in the one place that
  runs it, and the delivery pipeline never sees it.
- The next kind adds a list, a manifest and a consumer, and leaves the shared
  half alone.

**Non-Goals:**

- Themes as a kind (see Later).
- A dependency resolver, version constraints or bundles.
- Installing an extension from the command line, a script or CI.
- Changing the extension contract: `extension.kdl`, views, scripts, grants and
  the `Host` boundary stay as they are.
- Carrying an earlier identity's consent forward.

## Decisions

### D1. Kinds are sibling lists in `marketplace.json` (settled)

```json
{
  "name": "uze",
  "plugins":    [{ "name": "uze",  "source": "./plugins/uze" }],
  "extensions": [{ "name": "gsd",  "source": "./extensions/gsd", "category": "productivity" }]
}
```

The entry keeps the shape of a plugin's. Its `name` must equal the manifest's
`id`, because the identity is spoken in both places and two spellings would be
a question with no answer.

*Alternatives:* a `type` field on one list reads well for tools and badly for
a person, and an older build would install an extension as a plugin. A second
file duplicates the marketplace's identity. An `extension` field in
`plugin.json` keeps the envelope this change removes.

### D2. Extensions are installed in the workspace only (settled)

An extension needs the workspace to be seen, asks for its grants there, and is
enabled there per project. Installing it elsewhere split one act in two and made
`uze add` mean two things. The root verbs refuse an extension's name and say
what it is and where to go, because the catalogue holds the answer.

*Alternatives:* one `uze add` for every kind, which this change first proposed:
it gave the package manager something it can neither deliver nor show. `uze
extension add`: a second way in, which would still end at the workspace's grant
dialog.

*Cost:* a machine set up by a script has its extensions installed when the
workspace is first opened.

### D3. A project recommends, never declares (settled)

```yaml
workspace:
  recommends: [board@acme]
```

The workspace offers what is recommended and not installed, in the one dialog
that already offers enabling. What was put away is remembered on this machine
and not offered again, and the Marketplace still marks it as recommended.

**For review:** the recommended marketplace must be one the same file declares,
or the built-in one, so the workspace knows where it comes from. A name alone
has no source.

### D4. The identity is `<id>@<marketplace>`

`Identity` drops `plugin`. `ext.<id>@<marketplace>.<action>` and the host's
attribution follow. A built-in extension stays a bare id, and reserved ids stay
reserved. This does not reuse `PackageId`: an extension and a plugin never
share a namespace on disk, only a name rule and a uniqueness check.

### D5. Extension bytes live beside plugin bytes, not in the store tier

`sources/extensions/<marketplace>/<id>/`, named in `UzeHome`. `sources/` costs
"the packages, until they are acquired again", while `store/` is "what each
harness reads", which an extension never is. A linked marketplace is still read
from its working tree.

### D6. A dependency is a flat, one-way reference

```kdl
needs "std@cardinal"
mcp "rtc" plugin="std@cardinal" timeout="5m"
```

- `needs` names a plugin; `mcp ... plugin=` is now mandatory and implies it.
- Only an extension says it. An agent has to work without the workspace.
- It holds no version and is not transitive: one lookup against what is
  installed.
- UZE never installs what is named. A gap is shown in the extension's drawer,
  which offers `uze add <plugin>@<marketplace>`, and the extension still
  installs.
- A surface whose need is unmet is drawn as such, and its grant call answers
  with an error.

Prompting the agent in words needs no reference. `gsd` works that way: GSD is
the operator's own install.

### D7. Authoring is `uze agent extension create|check|lsp`

`create <id> --market <name>` writes `extensions/<id>/` and its catalogue entry;
`check <path>` takes `--run` and `--update-snapshots`; `lsp` moves over. The
`uze:author` Skill stays the single guide, with a section per kind. An author
installs the extension from the linked marketplace in the workspace.

### D8. No carry-over, one rung

The old identity is not migrated. Under the `earlier-releases` rule that still
needs a declared entry: a rung of the `state/extensions.json` ladder that drops
records keyed by the old identity (`Lasts::Unbounded`), and retired entries for
secrets and preferences. The release notes name the edit.

A manifest still declaring an extension, or a plugin that only carried them,
under `plugins:` is a skip that `uze install` names, with the recommendation
that replaces it. It does not stop the other plugins.

### D9. The Marketplace screen

- Tabs lose Extensions: `Overview · Marketplace · Integrations · Shortcuts ·
  Settings`.
- Nothing folds. A menu column lists the kinds and, with more than one
  marketplace, `all` and each under `from`. Choosing a marketplace narrows the grid and puts its source and
  actions in the drawer. With `all`, a marketplace is a section's heading.
- Everything is a card from `view::catalog`. A plugin's foot counts what it
  brings. An extension's names its places, and its drawer draws the
  workspace with those areas lit. Both end in where it stands, in the word the
  drawer's foot says.
- A filter `all · installed · updates` stands over the grid.
- The screen answers both "what can I get" and "what runs", which replaces the
  design system's "Marketplace says what a package brings; Extensions says what
  runs". The rule changes with it.
- Below about 130 columns the menu lies across the top, and the drawer stays.

*Rejected:* keeping the Extensions tab beside a new view; a tree that folds; a
plain list per kind. *Cost:* a plugin's resources stop being rows of their own
and are read in its drawer.

## Decisions taken while implementing

**Installing and updating**

- I1. An install materializes outside the mutation lock, compiles what it read,
  and writes only those bytes, so what was checked is what consent is asked over.
- I2. A linked marketplace is read from its working tree while it is linked. The
  copy its install made is what remains after an unlink.
- I3. Extensions are not updated on their own; the workspace shows that one is
  behind and the operator updates it. Plugins and extensions share how that is
  known.
- I4. A marketplace added from a directory is listed as it stands, so installing
  from it fetches its last commit every time. Nothing compares the two, so an
  extension of it always offers an update: `uze update` refuses it, and the
  workspace would otherwise have no way.
- I5. An extension that draws fixtures alone asks for nothing and draws once
  installed.
- I6. Installing and enabling are two answers, in the offer too. Installing a
  recommendation registers the marketplace the project declares, whose source the
  dialog shows, and refuses a name this machine has for another repository. What
  a confirmed answer leaves unticked is put away; closing the dialog answers
  nothing, and it is not asked again in the session.

**State**

- I7. What an extension keeps lives in `state/extensions/<id>@<marketplace>/`.
  Removing it forgets consent, offers, secrets and that directory; its
  preferences are the operator's file and stay.
- I8. Consent's second shape drops keys of the earlier identity when it is read.
  What `plugin@marketplace/id` remembered and its secrets are a person's data,
  and move once to `id@marketplace`, where they are read only after the
  extension is allowed again. Nothing already kept is written over: a collision,
  a marketplace this machine no longer knows, a record that cannot be read and a
  secret the keychain refuses are set aside in `state/extensions/uncarried`,
  named in one warning and never tried again. Preference tables and key bindings
  under the earlier identity are left in `config.toml`, unread, and the docs name
  the edit.
- I9. Put-away offers reuse the record of declined ones, by project.

**Root verbs and authoring**

- I10. An extension's name yields to an installed or declared plugin of the same
  name, so a person can always remove what they have.
- I11. The two official packages that only carried extensions are skipped by
  name, through an `Earlier` entry: they are no longer in any list that would say
  what they were.
- I12. `agent extension create` takes an id, a marketplace and the output format
  alone. An extension's id follows the
  manifest's rule, which is stricter than a plugin's name.
- I13. `uze status` lists the installed extensions and where they stand, which
  answers the open question; `uze inspect` is about plugins.

**Screen**

- I14. The marketplace chosen in the menu lasts as long as the session. The drawer
  describes the marketplace while the keys are on the menu, and a card once they
  are on it.
- I15. Installing and updating an extension act at once, since neither runs
  anything; removing is confirmed. Enter never removes or switches off in place
  of an enabling that cannot be done: with no agent in front, Enable stays drawn
  and says to open one.
  What the person asks for waits for another mutation to end rather than being
  refused: opening the workspace after an update holds the lock for a moment.
- I16. What a plugin brings is counted when its catalogue is listed, and kept with
  the listing.

- I17. What is kept for an extension belongs to a repository, recorded beside the
  installed list. A marketplace's name is this machine's and can come to mean
  another one: then, or where nothing says whose something was, an install or an
  update forgets it first, and a link to it is not where an installed extension
  is read. A directory that gains an `origin` is the same repository.
- I18. A declared plugin that its marketplace lists no more is named, the rest is
  installed or updated, and the command still fails. What is installed stays.

## Decisions marked for review

Recommendations nobody has confirmed. Each is how the tasks are written.

- **R1. The extension domain does not move crates here.** What the design needs
  is that the package manager stops naming `capability::extension`, which a
  layering test can prove. The move to `uze-workspace` is a refactor with no
  behaviour change and should not share a review with an identity change.
- **R2. No bundle.** An author who wants a skill and its panel publishes two
  entries. A bundle can come later as a catalogue concept.
- **R3. The item says the minimum uze it needs.** `extension.kdl` gains
  `requires-uze "1.2.0"`. An older binary is refused with `uze upgrade`, and an
  update it cannot run is held. `protocol` does not cover it, since any new
  catalogue node breaks an older binary. Left out of the tasks until confirmed.
- **R4. `pingpong` stays in the catalogue** as the example plugin. An earlier
  draft moved it to the test fixtures.
- **R5. `showcase` and `surfaces` are two entries.** They were one package only
  because a plugin was the envelope.

## Later

Written down so they are not rediscovered; no part of this change.

- **Themes as a kind**, in `themes[]`: a theme is a person's preference, so it
  would install on the machine and no project would name it. Its card would
  stand on the theme's own colours, and could be tried before it is chosen.
- **A market of its own repository**, sharing the name `uze` with what the
  binary embeds. It moves bytes to a format this change settles first.

## Candidate ADRs

- An extension is a marketplace kind of its own, installed by the workspace and
  not a plugin capability: it supersedes `extension-platform` D11 and sets how
  every later kind arrives. ADR-063 states the outcome, not this mechanism.

## Diagrams

`core-components.mmd` and `workspace-components.mmd` gain the second list and
the workspace's install path; `install-pipeline.mmd` loses the kind it guesses.

## Order

After `remove-agents-lock`, so no lock has to learn a second kind.

`extension-view-layout`, `extension-surface-regions` and `extension-view-keyboard` are
archived here, and this change carries the `MODIFIED` deltas for what they put in main.

The other `extension-*` changes are not. Each holds decisions still `pending` in its
`decisions.md`, or open tasks, and `openspec/config.yaml` archives neither: the decisions
are a person's to accept. Their deltas say `plugin@marketplace`, or that a declared plugin
offers its extensions, so this change is archived after them and gains the `MODIFIED`
deltas for what they put in main. Two have open tasks:

| Change | Its open tasks |
| --- | --- |
| `extension-anywhere` | 6.1 and 6.2 are runs of the gate, done when it is archived |
| `extension-platform` | 26.1 is `agent-events-engine`'s. 26.2 to 26.6 are work on the engine, on dialogs and on one integration, which this change neither needs nor does: they move to a change of their own before it is archived. 26.7 re-records the GIFs after the move of 7.3 here. 26.8 is a fault of the workspace, fixed on its own |

## Risks / Trade-offs

- [The workspace cannot be opened, over a plain SSH session or in CI, so no
  extension is installed] → nothing outside the workspace could have run one.
- [A recommendation is read from a repository somebody else wrote] → it offers a
  name from a marketplace the same file declares. Installing and every grant are
  still the operator's, one by one.
- [Third-party plugins carrying `extensions/` stop showing them] → the plugin
  check names where each goes. Third-party marketplaces have not been surveyed.
- [A user's file with an unknown key read by an older build] → `recommends` is a
  `workspace:` key, which the package manager carries unread and an older
  workspace reports.

## Migration Plan

1. Teach the catalogue the second list, reading both shapes.
2. Give the workspace its own install, update and remove.
3. Switch the identity and the discovery, and retire plugin-carried extensions
   with D8's rung.
4. Move the extensions of the two trees to `extensions/`, nothing lost, refuse extensions at the root verbs,
   and update the docs, Skills and journeys.

Rollback before release is a revert. After it, a machine keeps its
`sources/extensions/` bytes as inert files, and consent is asked again.
