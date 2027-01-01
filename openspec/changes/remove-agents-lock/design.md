## Context

See proposal.md for why, and ADR-063 for the design this belongs to. What the
code does today:

- `Project::install` resolves what the lock does not answer, reproduces what
  the lock pins and the Store lacks, settles the built-in plugins, and then
  `rise_to_lock` raises any plugin older than the lock's revision. A plugin
  newer than it stays. The lock is already only a floor.
- `Project::update` resolves each declared `ref:` and rewrites the lock.
- The Store holds one version of `<plugin>@<marketplace>`, and every harness
  reads that one.
- A plugin's rules copied into a project are judged against the locked
  revision, acquired when the machine lacks it.
- `checkout::git_facts` reads both locks to decide whether a slot's only change
  is derived.
- The workspace already keeps a machine's plugins current (`plugin`, "An open
  workspace keeps plugins current").

## Goals / Non-Goals

**Goals:** one fewer file in a project; the same answer to "what is installed"
in `status`, `doctor` and the overview; no command that quietly moves a plugin.

**Non-Goals:** removing `agents.yaml` (`retire-agents-yaml`); a plugin version per
project; a machine-wide lock; changing what is asked before something that runs
code is installed.

## Decisions

### D1. Install adds, update moves (settled)

`install` is idempotent over presence: a declared plugin the Store holds is
done, whatever its revision. Raising it was the floor's job, and the floor was
the only thing that made two machines agree by accident rather than by request.

### D2. `ref:` is the pin (settled)

It already accepts a branch, a tag or a commit, is authored and is reviewed. A
team that wants one revision writes its full commit there: a branch and a tag are
followed to what they name now, since an author can move both.

*Alternative:* a lock for the whole machine, under `~/.uze`. The Store's own
record already says which revision each package came from.

### D3. A disagreement about a marketplace is named, not resolved

Two projects may declare one marketplace from two sources or at two refs. The
machine holds one. The installed one stays, and `install` and `status` name
both: picking one is the person's, with `uze update` or by editing a manifest.

**For review:** reporting a different `ref:` even when the installed revision
happens to satisfy it. It costs no network and says something true.

### D4. Rule copies are compared with the installed plugin

Until `retire-agents-yaml`, rules are still copied into projects. Without a pin, a copy
that differs from the installed plugin may be a hand edit or another revision,
and a clone has nothing that says which. It is reported as different and never
overwritten, except by `uze update` on the machine that held the revision the
copy matches, as today. A machine without the plugin reports the copies as not
verified.

**For review:** a clone may show copies as different after the marketplace
moved, until somebody runs `uze update` and commits. Accepted until
`retire-agents-yaml` ends the copies.

### D5. The leftover file is named and left alone

An `Earlier` entry in `project/earlier.rs`, `Lasts::Unbounded`, recognizes a file
that reads as a lock UZE generated, in the main working tree. `install` and
`status` say it is no longer read. Nothing is asked and no answer is kept: a
question, its record and a deletion in somebody's Git are more machinery than an
inert file deserves. `retire-agents-yaml` has a question to ask anyway, about `agents.yaml`, and
a yes there removes this file too.

An uncommitted change to that file in a slot is still derived content: an older
build may be writing it beside a newer one.

## Decided while implementing

Each is for review. None changes what the decisions above promise.

- **The package carries its `ref:`.** `ref:` is the pin only if every road that moves a plugin
  obeys it, and an open workspace updates plugins for the whole machine, with no project in front
  of it. So a package installed for a project records the `ref:` it was declared at
  (`Provenance::declared_ref`, additive), and background updates, repair and freshness follow it. A
  package an earlier release installed carries none and follows the registry until the next
  `uze update` in the project, and is named until then if the two differ.
- **No `ref:` is an answer too.** It is recorded as the default branch (`HEAD`), apart from nothing
  having declared the package. Recorded as absent, it fell back to the ref the marketplace was
  registered at, and a machine-wide update took the plugin back to it.
- **`uze add` takes the project's `ref:`** when `agents.yaml` already declares the marketplace, and
  never moves a plugin already held from the same repository. It declares only once the Store holds
  the plugin.
- **An update is judged by content.** In both scopes, `updated` means the Store's bytes changed. A
  linked plugin whose checkout did not change is already current.
- **Held differently is the declaration against the record**, offline. A linked package is not
  compared: a link is this machine's own choice. It is named and is no drift: nothing is missing,
  and `install` has nothing to do about it.
- **Copies are judged against what is installed and nothing else.** With the plugin absent they are
  not verified. Copies of a plugin somebody took out of `agents.yaml` by hand are left, and `status`
  names them.
- **No record says a copy was never touched.** A machine-wide update leaves a project's copies
  behind, and they read as differing. The report says what repairs one: delete it, and `uze install`
  writes it again. A record would outlive the copies by one release only, since `retire-agents-yaml`
  ends them.
- **`uze remove` in a project needs the plugin installed to take its copies.** Without it they are
  left, and the report names the folder to delete.
- **A built-in plugin behind the running binary is not in the plan.** Freshness says so, and
  `install` and `update` bring it.
- **An `agents.yaml` that declares no plugin is an environment not configured**, the same as no
  file: there is nothing to compare.
- **The recorded casts were edited, not recorded again.** Three of them showed the file for a
  moment (`landing`, `packages`, `space`). A take needs two vendors' signed-in agents. Each was
  replayed before and after the edit, and only those words differ. The `.demo` specs expect the new
  words, so the next take is right.

## Order

Open changes that specify the lock, and where each goes:

| Change | Archived | What this one takes from it |
| --- | --- | --- |
| `project-agent-environment` | before, without its `agents-lock` capability | the rest of its lock text. |
| `declare-built-in-marketplace-plugins` | after it | its lock requirements. That built-in plugins follow the running binary is stated by `plugin-convergence` |
| `plugin-rules` | before | that a copy is verified against the lock. |
| `plugin-freshness-and-linked-marketplaces` | before | that `update` moves pins and `install` reproduces them. |
| `keep-agents-md-the-operators` | before | "Content UZE derives never parks a checkout", which it modifies and this removes |
| `vendor-stores-and-uninstall` | before | the word `agents.lock` in "Uninstall never touches a project's work" |

None of them is kept open for its tasks. What is still open in each moves to a change that is
open for its own reasons and that none of the ten deliveries waits for, so this one can start:

| Open task | Goes to |
| --- | --- |
| `keep-agents-md-the-operators` 5.1, 5.2 | `prove-plugin-delivery`, a new section 12 |
| `keep-agents-md-the-operators` 6.6 | `add-product-journeys`, a new section 8 |
| `keep-agents-md-the-operators` 6.7 | done as it is archived |
| `plugin-freshness-and-linked-marketplaces` 2.5b, 2.6, 3.2b, 3.6, 5.3d, 6.3, 7.3, 7.6, 7.7, and what is left of 6.4 and 6.5 without pins | `prove-plugin-delivery`, section 12 |
| the same change, 8.1, 8.5, 8.6, 8.7, and 8.2 and 8.4 without the lock | `add-product-journeys`, section 8 |
| `project-agent-environment` 9.6, 9c.3, 9c.4, 9c.5 | `prove-plugin-delivery`, section 12 |
| `plugin-rules` 5.2 | `add-solution-rules` 3.5 replaces it |
| `declare-built-in-marketplace-plugins` 5.1 | met by the order of the table above |

Void, and struck out: `plugin-freshness-and-linked-marketplaces` 8.3; of
`project-agent-environment`, 6.7, 6.11, 6.12, 7.4, 9.17 and 9b.11, which prove or shape the lock;
9.19, which archiving does; 9b.10, built by `plugin-freshness-and-linked-marketplaces`; 9.21,
which decides nothing and describes what its test pins; 9.25, since an SSH remote is accepted
today; and 11.2 to 11.6, a popup over `agents.yaml` that `retire-agents-yaml` builds over
settings.

A change archived before this one puts its text in main, and this one then gains
the `MODIFIED` or `REMOVED` deltas for it. Main never describes a lock that is gone.

Requirements that only mention the file a plugin is declared in now say "a
declaration", so the later deliveries change them no further, `plugin-convergence`
included.

## Diagrams

`system-context.mmd`, `containers.mmd` and `install-sequence.mmd` name the
lock. They change with the code, and a task draws them.

## Risks / Trade-offs

- [A new machine installs what a branch holds today, not what a colleague has]
  → accepted in ADR-063. `status` shows the installed revision, and `ref:` pins.
- [A moved pin used to be a diff a reviewer saw] → a `ref:` naming a commit is
  still one. A branch is a choice to follow it, and a revision that starts to
  run something is still asked about before it is installed.
- [A colleague on an earlier release writes the file again] → nothing reads it.
- [The integrity check over reproduced bytes goes] → a commit already names its
  content, and it is what the mirror checks out.

## Migration Plan

One release. Rolling back to an earlier binary regenerates the lock from
`agents.yaml`, because it never carried intent.

## Open Questions

None that block the work.
