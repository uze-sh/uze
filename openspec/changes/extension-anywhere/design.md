## Context

See proposal.md for the motivation. What the code does today:

- `ExtensionRunner::answer_unnoted` (`extensions/runner.rs`) resolves the
  checkout before anything else and withholds the answer when there is
  none (`"no checkout is in front to read"`) or when it is refused
  (`extension_checkout`, `extensions/checkout.rs`). The project the
  extension is judged in, the per-project store, the cache key (`Asked`)
  and `context.checkout` are all derived from that checkout.
- `CheckoutReach` (`extensions/reach.rs`) is built from the checkout's root
  and carries the store, the fetcher, MCP and the programs.
- An MCP server is started with the checkout's root as its working
  directory (`extensions/mcp.rs`) and is not confined (`extension-mcp`).
- A program is confined with the checkout as what it may read
  (`extensions/program.rs`).
- The workspace already resolves a directory that belongs to no project to
  itself (`project_of_directory`, `src/ui/orchestrator/agents.rs`), and the
  consent record keys enabling by canonical directory, with
  `enabled_everywhere` (D202 of `extension-platform-closure`).

Constraints that stay: `extension-platform` D6 (a checkout is never a
directory whose reading reaches more than one project), D42 of
`extension-agent-bridge` (an extension reaches only the agents of places it
is enabled in by name), and the layering rules (`uze-extensions` names no
filesystem API; `src/` reads through `uze-application`).

## Goals / Non-Goals

**Goals:**

- One gate less: an answer is withheld for consent and enabling, never for
  the absence of a checkout.
- The absence of a checkout is met where a checkout is used, by the
  primitive that needs it.
- No persisted shape, protocol version or manifest grammar changes.

**Non-Goals:**

- A context listing every checkout of a space, for an extension that
  aggregates repositories. It builds on this change and needs its own
  design (which agents count, how a read names its checkout).
- `read:directory` for a folder that is not a checkout, and
  `write:checkout`.
- Running a program without a checkout.
- MCP over HTTP (#431) and the bar defects found beside it.

## Decisions

### D1 — The place is the agent's directory, and the checkout is optional

A question carries the agent's directory. The runner resolves the place
(`project_root_of(directory)`, which is the directory itself outside a
project) and judges consent and enabling there. The checkout becomes
`Option<ExtensionCheckout>`: `Some` when `extension_checkout` accepts the
directory, `None` when it refuses or there is no repository, with the
refusal's sentence kept to say why.

Rejected: a second, laxer kind of checkout for folders that are not
repositories. It would make `read:checkout` mean two things, and the
bounds in `checkout.rs` exist because a folder's reach is not judged by
Git alone.

### D2 — The reach refuses, not the runner

`CheckoutReach` is built with an optional root. `read_checkout` and
`list_checkout` fail with the refusal's sentence (`"<dir> is not inside a
Git checkout"`, `"your home directory is not a checkout"`) when there is
none; the store, the fetcher and MCP are attached as today. A script
decides what to do with the failure, as it does for a missing file.

Rejected: withholding the whole extension when it wants `read:checkout`.
A grant is per extension and a read is per call, so one extension with a
fetched item and a file-fed item would lose both outside a checkout. The
operator asked for the part that reads no file to keep working.

### D3 — A program does not run without a checkout

`exec:` and packaged programs are confined with the checkout as the only
tree they read. Without one the program is not started and the answer says
it needs a checkout.

Rejected: starting it with only its scratch directory readable. No program
shipped so far is useful that way, and it adds a second confinement
profile to keep at parity on three platforms (`confinement-parity`).

### D4 — "Does not apply here" is an answer of its own

`Answer` gains a variant beside `withheld`, carrying the sentence. The
runner gives it when a program is asked without a checkout and when a
script's failure is the reach's "no checkout" refusal. The workspace
treats it as an unmet `applies-when`: nothing is drawn, the surface's door
is not offered, the bar's warning does not count it, and the Extensions
screen lists it under the extension as "needs a checkout".

Rejected: reusing `withheld`. A withheld answer is something the operator
can fix (consent, enabling) and is counted in the bar's warning; an agent
in a notes folder would carry a warning that nothing clears.

### D5 — `context.directory` is added, `context.checkout` keeps its name

`context` carries `directory` on every call and `checkout` as the root or
`""`. Inside a checkout nothing changes for a script already written.

Rejected: making `checkout` fall back to the directory. A script would
build paths under a folder it cannot read, and "is there a repository" is
a question scripts need answered.

### D6 — Keys follow the place

The cache key (`Asked.checkout`) and the per-project store take the place
instead of the checkout's root. Inside a project they are the same path;
outside one the key is the directory. Residents are keyed the same way.

### D7 — An MCP server starts in the agent's directory

`mcp::Call` takes the directory instead of the checkout's root. The server
is one per (extension, server) and unconfined, so the directory decides
nothing about what it reaches; it only stops being a reason not to start.
The directory is the one of the call that started the server, as today.

### D8 — Enabling everywhere keeps its exception

`enabled_everywhere` now covers a directory that is no project.
`keep_to_named_projects` is unchanged: an extension wanting `agent:*` is
enabled in the place in front alone, where that place may now be a plain
directory. The Extensions screen's "Needs a project" (D203) goes: an agent
in front is enough to judge the state. "Every project" becomes
"everywhere" in the offer, the grants dialog, `uze status` and
`uze inspect`.

### D9 — `applies-when` is unchanged

A surface or a source naming `applies-when` is judged against the
checkout's files; with no checkout it does not apply, which is what it
does today for a checkout without the marker.

## Decisions after review

An independent design review read this change against the code on
2026-12-31. Where a decision above says otherwise, these stand.

### D10 — A cached answer is keyed by the directory and the checkout (amends D6)

A project's place is its primary checkout for every slot under
`.worktrees/`, so keying a cached answer by the place would hand one
slot's file-fed answer to another, and `context.directory` is an input the
key must hold. `Asked` keys by the agent's canonical directory and the
checkout's root, or none. The store, consent and enabling take the place.

### D11 — The place is never a root the checkout rules refuse (amends D1)

The project anchor climbs to an enclosing repository. Where that
repository is one `extension_checkout` refuses (the home directory, a
volume root, UZE's own directory, a temporary directory) and no
`agents.yaml` anchors the directory, the place is the agent's canonical
directory itself. Otherwise a repository in the home directory would make
every folder under it one place, with one store and one enabling by name.

What is judged is the root answered, not the agent's own checkout, and
only an `agents.yaml` declares a refused root: a `marketplace.json` there
does not. A repository under one is its own place (A13), and so is one in
the directory of another repository's project that no `agents.yaml`
declares (A21).

### D12 — The workspace's own reads pass the same rule (replaces D9)

`applies-when`, `paths.changed` and `checkout.changed` are answered by the
workspace from the agent's directory, and nothing vetted it because the
runner refused the run afterwards. They are answered only for a directory
`extension_checkout` accepts: elsewhere `applies-when` is unmet, and the
change signals neither fire nor walk anything. This lands before the gate
is lifted.

### D13 — A script that needs a checkout says so by type, and an action fails (amends D4)

The refusal reaches the runner as text today. `uze-script` gains a typed
refusal, raised only when the script does not catch it, and the runner
maps that alone to "does not apply here". An action is never "does not
apply": it may already have sent a request, so it fails where the operator
sees it. A source that does not apply is a data state of its own, silent
in the bar's count, and is remembered per source and directory so it is
not asked again on every frame.

The same holds of a resident: only its start may be "does not apply", and
an input or an event fails as an action does. A toast says the reason
without the path (A14), and a band whose source does not apply keeps its
rows, blank (A15).

### D14 — An MCP server without a checkout starts in the package (replaces D7)

The working directory is an input to a server UZE does not confine: it
decides which local executables and `.env` a launcher picks up. With a
checkout it is the checkout's root, as today. Without one it is the
plugin's delivered package root, never the agent's directory.

### D15 — Residents follow the same rule

A resident's reach is built with the optional root, its `context` carries
`directory` and `checkout` as a source's does, and a call to a running
resident is judged against the place as its start was.

### D16 — What the Extensions screen can say

The CLI and the screen say statically what needs a checkout: a program,
`applies-when`, a `read:checkout` grant. Whether a script actually read is
known only to the running workspace, which lists what did not apply. The
refusal's own sentence is kept under the label, so the home directory
still reads as the home directory.

### D17 — Records grow with the folders visited

A store record and an enabling entry now exist per folder that is no
project. They are small, belong to the same tier as a project's, and are
removed with the extension's consent. No collection is added.

### D18 — A nested project does not hand over the checkout around it

A project declared by an `agents.yaml` below a repository's root is its
own place. Enabling an extension there by name does not let it read the
repository around it: the checkout counts as absent unless the extension
is also enabled in the project that owns the checkout's root. The reverse
holds too: enabled by name at the root only, it needs enabling in the
nested project. An `agents.yaml` in the home directory makes the home
directory a place, because the operator declared it; it is still never a
checkout.

A nested project is the same place in every checkout of its repository, so
all of this holds in a slot as in the primary checkout (A22).

The workspace's own answers (`open-path`, `applies-when` and the two change
signals) and a running resident's calls are held to it too (A12, A18).

### D19 — Where an extension stands is one question

The place, the checkout it may use there and the reason there is none are
one answer, `ExtensionPlace`. The runner, the reports, the workspace's own
answers, what is drawn and the agent bridge ask it, and none keeps a rule
of its own. It is asked again every 10 s for every directory in use, and
what was read about one place is never shown over another (A12, A16, A19).

## Risks / Trade-offs

- An extension consented as "every project" starts running in folders
  that are not repositories, the home directory included → It reaches
  nothing more there than it does in a repository, since file reads stay
  bound. The grants dialog and the report say "everywhere", and
  `agent:*` extensions keep to named places.
- A script that assumes `context.checkout` is a path builds a wrong one →
  It can only fail a read it was already going to fail; the reference
  documents the empty string and the author Skill's example checks it.
- A script fails for another reason and the workspace hides it as "does
  not apply" → The variant is given only for the reach's own refusal,
  matched by type, never by the failure's text.
- Two folders that are no project share nothing, so an extension enabled
  by name must be enabled in each → That is what "by name" means; enabling
  everywhere is the answer for an extension meant to follow the operator.
- An unconfined MCP server starts in the home directory → It could already
  read the home directory from a repository; the consent text for `mcp:`
  grants says the server is not confined.

## Migration Plan

No record changes shape. An extension enabled everywhere before this
change runs in more places after it; one enabled by name is unaffected.
Rolling back restores the gate and loses nothing on disk.
