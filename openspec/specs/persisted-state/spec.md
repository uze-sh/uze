# persisted-state Specification

## Purpose
What UZE keeps on disk, which tier each thing belongs to, and what happens
when a build meets state another build left there — so that upgrading UZE
never costs the operator work the records still describe, and so a new
state document inherits the rules instead of relearning them.

## Requirements

### Requirement: Every durable thing belongs to one tier, and the tier says what losing it costs
UZE SHALL keep what it persists in tiers told apart by what deleting them
costs, each thing in exactly one: **bytes** (package sources), **store**
(what each harness reads), **record** (what UZE was told or decided),
**authored** (the operator's own text), **generated** (what UZE produced for
itself) and **remembered** (what UZE observed to go faster). A thing SHALL
NOT sit in a tier that claims another cost; content rendered for a harness
SHALL NOT sit beside the records.

#### Scenario: Deleting the bytes
- **WHEN** the operator deletes the package sources
- **THEN** the packages cannot be rebuilt until they are acquired again
- **AND** every harness keeps what was delivered to it

#### Scenario: Deleting a vendor store
- **WHEN** the operator deletes one harness's vendor store
- **THEN** that harness's UZE-delivered plugins stop loading until UZE delivers them again

#### Scenario: Deleting a record
- **WHEN** the operator deletes what UZE was told or decided, its intent
  and ownership
- **THEN** that is lost to the operator, because nothing else on the
  machine knows it

#### Scenario: Deleting the generated tier
- **WHEN** the operator deletes everything UZE generated for itself
- **THEN** the next run produces it again, and no record, package or
  checkout is lost
- **AND** no harness behaves differently in the meantime, except an agent
  the workspace launched with a context directory there

#### Scenario: Deleting the remembered tier
- **WHEN** the operator deletes what UZE remembered
- **THEN** the next run observes it again, and nothing the operator chose
  is lost

#### Scenario: A harness's recorded setup
- **WHEN** what UZE recorded about a harness — its version, how it was
  installed, how capabilities reach it — is deleted
- **THEN** it is re-derived by probing that harness, because nothing in it
  was the operator's to decide

### Requirement: A project's records are one directory that names its own root
Everything UZE records about one project SHALL live under a single
directory for that project, and that directory SHALL name the canonical
project root it belongs to.

Resolving a project's records to the repository on disk SHALL require
reading only that directory. Forgetting a project SHALL be the removal of
that one directory.

#### Scenario: Reading the machine's projects
- **WHEN** UZE reads what it has recorded for every project
- **THEN** each project answers which repository it belongs to, without
  consulting anything UZE generated or remembered

#### Scenario: Forgetting a project
- **WHEN** a project's records are removed
- **THEN** its agents, conversations and prompt history go with it, and no
  other project's records are touched

#### Scenario: A project whose repository has moved or gone
- **WHEN** a project's recorded root no longer exists
- **THEN** its records are still readable and still name that root, rather
  than becoming unresolvable

### Requirement: Generated and remembered things are rebuilt, never carried across
What UZE generated for another program to read, and what UZE remembered
from observing, SHALL NOT declare a shape and SHALL NOT be carried across.
When either cannot be read, UZE SHALL discard it and produce or observe it
again.

#### Scenario: A generated artifact from an earlier build
- **WHEN** something UZE generated for a harness was written by an earlier
  build and no longer matches what this one produces
- **THEN** it is produced again, and nothing is reported

#### Scenario: A remembered observation that cannot be read
- **WHEN** what UZE remembered cannot be read
- **THEN** it is discarded and observed again, and nothing is reported

### Requirement: One map of what UZE owns, one way of writing it
Every path UZE owns SHALL be named in one place, and every write to a thing
UZE owns SHALL leave the file either as it was or as it is meant to be,
never partly written.

#### Scenario: A write interrupted
- **WHEN** UZE is interrupted while writing something it owns
- **THEN** a reader afterwards sees either the previous content or the new
  content, never a partial one

#### Scenario: A path nothing declared
- **WHEN** a component writes to a path under UZE's own directory
- **THEN** that path is one the map names

### Requirement: Every document UZE owns declares its version, read before the document

Every file UZE writes for itself SHALL carry a schema version, and the
system SHALL read that version out of a shape every version of the file
shares, *before* reading the document. A document from a version this
build does not know SHALL be reported as that, never as a parse failure.

#### Scenario: A document from an older schema

- **WHEN** UZE reads a document whose declared version is not the one this
  build writes
- **THEN** it SHALL report an unsupported version, naming the version
  found and the version expected
- **AND THEN** it SHALL NOT report a field-level parse error about a file
  the operator never wrote

#### Scenario: Bytes that are not the document at all

- **WHEN** the file cannot be parsed far enough to find a version
- **THEN** UZE SHALL treat it as unreadable by the rule its class carries
  below, not as a document of the current version

#### Scenario: A document written before its kind declared a version

- **WHEN** a document carries no version field at all
- **THEN** UZE SHALL read it as version 1 of its kind
- **AND THEN** it SHALL NOT be reported unreadable for that reason alone

### Requirement: A document from an older version is carried across, not set aside

Setting a document aside is the floor, not the answer. When this build
knows the shape a document was written in, it SHALL carry that document
across to the shape it writes now, keep it, and say nothing: carrying a
document across is the product working, not an event.

A document SHALL NOT be set aside, emptied or recorded again from the
machine merely because its version is older than this build's; that is
reserved for a shape this build cannot carry across at all.

#### Scenario: Upgrading with work in flight

- **WHEN** the operator upgrades UZE while agents, spaces and checkouts
  exist, and every document's version is one this build knows the shape of
- **THEN** the next run SHALL show the same spaces, agents and work
- **AND THEN** nothing SHALL be reported: nothing was lost

#### Scenario: A field the newer shape no longer carries

- **WHEN** a document's older shape carries a field the current shape
  dropped
- **THEN** the rest of the document SHALL be carried across and kept
- **AND THEN** only that field SHALL be lost

#### Scenario: Several versions behind

- **WHEN** a document is more than one version older than the current one
- **THEN** it SHALL be carried across every intervening shape in order
- **AND THEN** the result SHALL be what it would have been had the
  operator upgraded one release at a time

#### Scenario: A shape this build cannot carry across

- **WHEN** a document's version is older than this build's and no step
  from it exists
- **THEN** the rule for the document's class applies, as it does for bytes
  that are not the document at all

### Requirement: A version change is written once, as a step between shapes

What a version change means SHALL be written in one place, as a step from
one shape to the next, so that the knowledge lives where the next document
can reach it rather than in one file's own prose. A step SHALL be
removable once no machine can be below it.

#### Scenario: A document changes shape

- **WHEN** a change gives a document UZE owns a new shape
- **THEN** what the change means SHALL be written as a step from the
  previous shape to the new one, beside the steps before it
- **AND THEN** every reader of the document SHALL reach it through those
  steps rather than through knowledge kept in its own code

#### Scenario: No machine can be below a step

- **WHEN** no machine can still hold a document in the shape a step
  starts from
- **THEN** that step MAY be removed without changing what any build does
  with a document it can still meet

### Requirement: Only a version this build is ahead of may be set aside

Recovery moves in one direction. A document from a version older than this
build's is this build's to set aside and record again; a document from a
version *newer* than this build's SHALL be left exactly as it is, and the
operation that needed it SHALL be refused with that reason.

Two builds on one machine is an ordinary state, and a rule that set aside
whatever it could not read would have them destroy each other's records.

#### Scenario: An older build meets a newer build's document

- **WHEN** a build reads a document whose version is newer than its own
- **THEN** the document SHALL NOT be moved, rewritten or emptied
- **AND THEN** the operation SHALL be refused, naming the version found
  and the version this build writes

#### Scenario: A newer build meets an older build's document

- **WHEN** a build reads a document whose version is older than its own
- **THEN** the rule for the document's class applies: a rebuildable one is
  set aside and recorded again, an irreplaceable one refuses

### Requirement: Rebuildable state is set aside, never a dead end

State UZE can reconstruct from the machine — the record of a project's
agents, a client's remembered layout, a cache — SHALL never stop the
operator from working. When this build cannot carry it across and cannot
read it, UZE SHALL move the bytes aside under a name that is no longer
that document, start the record again from what is on disk, and say so
once.

This applies only once carrying the document across was not possible.

#### Scenario: A task document this build cannot read

- **WHEN** an operation reads a project's task document and cannot
  understand it
- **THEN** the bytes SHALL be kept beside the document, under a name
  nothing reads as one
- **AND THEN** the operation SHALL proceed against an empty record
- **AND THEN** the checkouts the repository still registers SHALL be
  adopted into it
- **AND THEN** the operator SHALL be told once, with the path the bytes
  were moved to

#### Scenario: The same document is unreadable on a read-only path

- **WHEN** a surface that only reads the document meets one it cannot
  understand
- **THEN** it SHALL NOT move or rewrite the document
- **AND THEN** it SHALL report that the document could not be read, rather
  than drawing the project as having no agents

### Requirement: Irreplaceable state is never destroyed to make an operation succeed

State UZE cannot reconstruct — a receipt for a managed artifact, a ledger
proving ownership — SHALL block the operation that depends on it and name
the remedy. UZE SHALL NOT set it aside, overwrite it, or guess at it.

#### Scenario: An unreadable ownership ledger

- **WHEN** a destructive operation needs a ledger this build cannot read
- **THEN** the operation SHALL be refused
- **AND THEN** the refusal SHALL name what could not be read and what the
  operator can do about it

### Requirement: What UZE owns stays addressable when the rules that locate it change

A resource whose location is computed — a socket, a generated directory, a
cache path — SHALL be reachable through something whose own location does
not depend on those rules, so that a build which computes a different
location can still find, report, and end what a previous build left
running.

#### Scenario: A server at an endpoint this build does not compute

- **WHEN** a live server that recorded itself holds a workspace at an
  endpoint named by rules this build no longer uses
- **THEN** `uze workspace stop` SHALL end that server
- **AND THEN** opening UZE SHALL replace it with one that answers where
  this build looks, restoring the spaces and panes it was serving
- **AND THEN** neither SHALL require the operator to find a process or
  restart the machine

#### Scenario: The resource predates the anchor that would name it

- **WHEN** what holds the resource was left by a version that recorded
  nothing for this build to act on
- **THEN** UZE SHALL report the situation, the resource it looked for and
  how to find what holds it
- **AND THEN** it SHALL NOT report the operation as having succeeded

### Requirement: An upgrade failure names what happened and what to do

Where UZE cannot recover on its own, the operator SHALL be told which
state was involved, what UZE did about it, and the one action that
resolves it. A bare operating-system error about a path the operator never
typed SHALL NOT be the whole message.

#### Scenario: Something holds a resource UZE cannot reach

- **WHEN** an operation fails because of state or a process left by
  another version
- **THEN** the message SHALL name the artifact or process involved
- **AND THEN** it SHALL name the command that resolves it

### Requirement: Upgrade leftovers are reported before they are hit

`uze doctor` SHALL report the state a previous version left that this
build did not adopt: documents set aside, state from an unknown schema,
and a server holding a workspace at an endpoint this build cannot reach —
each with its remedy.

#### Scenario: A document was set aside earlier

- **WHEN** `uze doctor` runs on a machine where a document was set aside
- **THEN** it SHALL name the document, when it was set aside, and that
  nothing reads it
- **AND THEN** it SHALL say what was rebuilt in its place

### Requirement: A release proves its own upgrade against the previous one

The suite SHALL include a scenario per class of state in which the
*previously released* UZE creates the state and this build is then run
against it, checked by what it leaves on the machine rather than by what
it reports.

#### Scenario: The previous release's workspace is opened by this build

- **WHEN** the last released binary has created a workspace, agents and
  their checkouts on a machine
- **AND WHEN** this build is opened on the same machine
- **THEN** the agents' branches and commits SHALL still be there
- **AND THEN** the operator SHALL be able to create an agent without any
  intervening step

#### Scenario: The previous release predates the recovery being proven

- **WHEN** the released binary is older than the mechanism a scenario
  needs — it records no claimant, or writes a document of a schema this
  build also writes
- **THEN** the scenario SHALL prove what this build *reports* in that
  state, which is what the operator meets
- **AND THEN** it SHALL NOT be written as though the recovery ran, and
  SHALL name the release from which the recovery itself becomes provable

#### Scenario: A new state document has no upgrade scenario

- **WHEN** a change introduces a document UZE persists for itself
- **THEN** the change SHALL be accompanied by the scenario that proves
  what this build does with the previous version of it

### Requirement: No name UZE owns stands for two things

A name UZE owns SHALL say what it holds within the directory it sits in.
No file name SHALL be used in two tiers, and no directory SHALL hold a file
and a directory of one stem, so the answer to "can I delete this" never
depends on which of two same-named things is meant. A lock guarding one
document SHALL share that document's stem.

#### Scenario: One file name in two tiers

- **WHEN** a change adds a file whose name is already used by a file in
  another tier
- **THEN** the build fails, naming both paths

#### Scenario: A file beside a directory of its stem

- **WHEN** a change adds a file and a directory of one stem in the same
  directory, as `attachments.json` once sat beside `attachments/`
- **THEN** the build fails, naming both paths

#### Scenario: A record and its guard

- **WHEN** the operator lists a project's records
- **THEN** each lock that guards one record sits beside it under the
  record's own name

### Requirement: What a running agent reported survives maintenance

What an agent reported about itself, and the lock its reports are appended
under, SHALL NOT be removed by maintenance while the agent is still
recorded, and no lock UZE holds SHALL sit where maintenance sweeps.

#### Scenario: Doctor while an agent is reporting

- **WHEN** `uze doctor` runs while a recorded agent is appending a report
- **THEN** the agent's reports are all still there afterwards
- **AND THEN** the append still excludes any other writer

#### Scenario: An agent that is no longer recorded

- **WHEN** maintenance runs after an agent's record is gone
- **THEN** that agent's reports are removed

### Requirement: A renamed record moves once, when no earlier release can be running

UZE SHALL move a renamed record to its current name only when a workspace client starts with no other client attached, or no workspace is running, and SHALL then move every project's records at once and remove the earlier names' locks. Until then every command SHALL read and write the record, under its lock, where it is.

#### Scenario: A new binary runs beside the client an update left open

- **WHEN** the updater has replaced the binary, a client of the previous release is still open, and a new `uze` runs a command
- **THEN** the record stays under the name the open client reads, and that client's next agent is recorded in it

#### Scenario: The restart

- **WHEN** a client of this build starts on that machine
- **THEN** every agent is under the current name with the id it had, and no earlier name or lock of a moved record is left

### Requirement: The package bytes move to their own directory, fenced against older builds
A build that knows the store tier SHALL move each package's bytes from
`store/` to `sources/` under the mutation lock, without copying them, and
SHALL first write the package registry and the receipt ledger at a new
shape, so an older build refuses both by name instead of pruning, detaching
or writing packages into the new layout.

#### Scenario: An upgrade
- **WHEN** a machine whose package bytes are in `store/` runs the new build
- **THEN** the bytes are in `sources/`, unchanged, and `store/` holds only vendor stores

#### Scenario: Interrupted
- **WHEN** the move stops after some packages
- **THEN** the next run moves the rest, and no package is acquired again

#### Scenario: An older build afterwards
- **WHEN** an older build runs on a machine the new build has moved
- **THEN** it refuses the package registry and the receipt ledger as newer and names them, and no package or receipt is lost
- **AND** the next run of the new build removes any empty directory the older build left under `store/`

#### Scenario: Packages installed before the move
- **WHEN** the move completes on a machine whose registry has no digests
- **THEN** every moved package has a digest recorded
