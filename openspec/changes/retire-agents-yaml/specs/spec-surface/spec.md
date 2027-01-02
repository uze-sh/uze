## MODIFIED Requirements

### Requirement: A dialect is detected by the marker its own tool defines
The surface SHALL find a checkout's spec-driven-development layout by
looking, at the checkout root, for the marker each known dialect's tool
defines, and SHALL NOT require anything to be declared.
The dialects read SHALL be OpenSpec (`openspec/`), Spec Kit (`.specify/`),
Superpowers (`docs/superpowers/`) and GSD (`.planning/`), each a catalog
entry of data read through the same code.

#### Scenario: An OpenSpec checkout
- **WHEN** the surface is opened on a checkout whose root holds `openspec/`
- **THEN** its changes and specs SHALL be listed with nothing declared

#### Scenario: The checkout is an agent's worktree
- **WHEN** the surface is opened from a tab whose checkout is an agent's
  worktree
- **THEN** the artifacts SHALL be read from that worktree, as its branch
  has them, and not from the operator's checkout

### Requirement: A decision is read the way the published ADR templates write it
The surface SHALL look for decisions in every place the settings'
`artifacts` declare, as deep as each goes, and SHALL NOT require a tool's marker or a
fixed directory. A Markdown file SHALL be a decision when its name is a
record's: a number of at least three digits, optionally after `adr-`, a
hyphen or underscore, and a slug; a dated `YYYY-MM-DD-slug.md` SHALL NOT
be one. Every other file SHALL be ignored, without a report. A project
that declares no place SHALL be offered no decisions subject.

#### Scenario: A guide is not a decision
- **WHEN** a declared place holds `guide.md`, `README.md` and
  `adr-template.md`
- **THEN** none SHALL be listed, and nothing SHALL be reported about them

#### Scenario: A dated plan beside the records
- **WHEN** a declared place holds `plans/2026-01-02-catalog.md`
- **THEN** it SHALL NOT be listed as a decision

#### Scenario: Nothing declared
- **WHEN** the project's settings have no `artifacts`
- **THEN** no decisions subject SHALL be offered, even where a `docs/adr/`
  exists
