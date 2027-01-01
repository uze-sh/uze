---
trigger: model_decision
description: Read before adding, moving or changing the shape of anything UZE persists, under $UZE_HOME or inside a repository's .git.
---

Everything under `$UZE_HOME` belongs to exactly one tier, decided by **what
deleting it costs**, never by which module wrote it:

| tier | where | deleting it costs |
|---|---|---|
| bytes | `sources/` | the packages, until they are acquired again |
| store | `store/` | what each harness reads: its plugins, until they are built again |
| record | `state/` | the operator: nothing else knows it |
| authored | the root: `config.toml`, `keys.json`, `themes/`, `dots/` | the operator's own text |
| generated | `runtime/`, `shims/` | nothing: it is produced again |
| remembered | `cache/` | nothing: it is observed again |

A thing must not sit in a tier that claims a different cost than it has.
Generated harness content once lived at `state/attachments/`, one letter
from `attachments.json`, the ledger of who owns what inside it: the answer
to "can I delete this" was opposite for each.

**A name is one word, and its directory carries the context**: `usage.json`
in `state/`, not `machine-usage.json`. No file name stands in two tiers, and
no directory holds a file and a directory of one stem
(`no_name_uze_owns_stands_for_two_things` in `owned.rs`). A lock guarding
one document or directory shares its stem and sits beside it
(`tasks.json` + `tasks.lock`); a lock guarding an activity is named for the
activity in its scope's directory (`state/fetch.lock`,
`projects/<p>/delivery.lock`). There is no `locks/` directory: a lock
outlives nothing it guards, and `mutation.lock` and `config.lock` stay
where both builds on one machine take them. A lock never sits under a
swept tree.

**`config.toml` reads by concept.** One section per concept (`appearance`,
`notifications`, `memory`, `projects`, `extensions`, `preferences`); at most
two header levels, `[section]` and `[section.<id>]`, deeper structure as
dotted keys inside the table; one table per identified thing (a built-in
extension by its bare id, a plugin's by `"plugin@marketplace"`, a project
by its path); vocabulary ids kept as they are, quoted when they hold a dot
(`"state.success"`); never a secret. A write changes only its key, under
`config.lock`, keeping the operator's comments.

**Only records declare a shape.** Generated and remembered things are
produced or observed again when they cannot be read. Authored files carry
no shape either: they grow by additive keys, an unknown value reads as the
default, and one that does not parse is reported and never written over.
A new document declares its tier by where `UzeHome` puts it and, if it is a
record, its shape and ladder by implementing `uze_document::Shaped`.
**Every path UZE owns is named in `UzeHome`**, and listed with its tier
in `UzeHome::owned_paths()` (`machine/home/owned.rs`):
`every_path_uze_owns_is_named_in_the_map` in
`tests/architecture/layering.rs` fails the build over a path composed
anywhere else, or a builder the list leaves out. `uze-terminal` is the one sanctioned exception (the
`terminal-runtime` rule): its `state/terminal/` is listed as an opaque form,
which no collector, walk or comparison of the home enters.

**What UZE sweeps is marked disposable**, and only a generated, remembered
or retired path may be. Each has exactly one collector — a `Collectable`
in the crate that knows its rule, registered in `UzeApplication::collectors`
(the binary registers what only it writes) — which collects under its own
lock; `every_disposable_root_has_one_collector` fails the build over a
disposable path with none, or with two. Unknown entries under the bytes,
store, record and authored tiers are reported, never deleted: two builds
share one machine, and a newer one's state is unknown to an older one.

**A path is retired, not deleted, when UZE stops writing it**: it stays in
`owned_paths()` as `retired`, the retired list removes it on every
bootstrap (`disposable`) unless a step carries it across, and it goes when
the release floor passes it (the `earlier-releases` rule). **A retired name is
never reused** for anything else: an older build that still finds it would
read it as what it was.

Inside a repository's Git directory, named in the workspace's worktree
module:

- the `/.worktrees/` line in `.git/info/exclude` (the operator's file, of
  which UZE owns that one line);
- `.git/worktrees/<admin>/uze-checkout.json`, saying UZE made that
  checkout: a *record*, deleted by Git with the worktree it describes;
- `refs/uze/shelf/<task>`, the unfinished work an agent left when it ended,
  a commit that describes itself by its trailers: a record, and the only
  place that work is;
- `refs/uze/sync/<target>`, where UZE fetches the target to: *remembered*,
  fetched again when missing, and never meeting the shelf.
