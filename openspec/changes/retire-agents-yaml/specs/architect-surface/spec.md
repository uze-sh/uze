## ADDED Requirements

### Requirement: The check takes the directories to read
`uze agent artifacts check` SHALL accept directories as arguments and check those
instead of what the project's settings declare, so that a checkout with no
solution around it, as in a pipeline, can be checked. A directory that does not
exist SHALL fail, naming it.

#### Scenario: In a pipeline
- **WHEN** `uze agent artifacts check docs` runs in a fresh clone with nothing declared
- **THEN** every Mermaid file under `docs` is drawn, and the exit says whether all of them did

#### Scenario: A directory that is not there
- **WHEN** it is given a directory that does not exist
- **THEN** it exits non-zero, naming it

## MODIFIED Requirements

### Requirement: A project declares where its architecture artifacts live
A project's settings (`workspace-settings`) SHALL declare where its artifacts
live as `artifacts`: one directory, or a list of them, each relative to the
project root. The declaration SHALL name places only, never kinds: what a
file is, it says by its own content, so the surface reads the Mermaid
files under every declared directory and ignores the rest. The declaration
SHALL be optional.

#### Scenario: The project declares a directory
- **WHEN** the settings hold `artifacts: docs`
- **THEN** the artifacts are read from `docs` under the project root, as
  deep as it goes

#### Scenario: The project declares several directories
- **WHEN** `artifacts` is `[docs, design]`
- **THEN** the diagrams of both are listed together

#### Scenario: A declared directory holds files of other kinds
- **WHEN** a declared directory holds Markdown, images and Mermaid files
- **THEN** only the Mermaid files are listed, and nothing is reported about
  the others

#### Scenario: The project declares nothing
- **WHEN** the surface is opened in a project whose settings have no
  `artifacts`
- **THEN** the surface SHALL say the project declares no artifacts yet
- **AND THEN** it SHALL show how to declare them, and SHALL NOT present
  this as an error

#### Scenario: The declared directory holds no diagram
- **WHEN** every declared directory exists and none holds a Mermaid file
- **THEN** the surface SHALL name the declared paths and say they hold no
  Mermaid files yet

#### Scenario: An unknown key under artifacts
- **WHEN** `artifacts` is a mapping, such as `{ path: docs }`
- **THEN** the setting SHALL be refused, saying `artifacts`
  takes a directory or a list of them

### Requirement: The check judges a declaration apart from what its directory holds
A project's *declaration* SHALL be judged apart from what its directory
holds. Declaring no artifacts, and declaring a directory that holds none,
SHALL both pass. A declaration the host will not follow, and a declared
directory that cannot be read, SHALL fail.

#### Scenario: A project with nothing declared
- **WHEN** the settings declare no `artifacts`
- **THEN** the check SHALL say so and SHALL exit zero

#### Scenario: A directory declared before anything is drawn in it
- **WHEN** the declared directory holds no Mermaid file
- **THEN** the check SHALL report nothing checked and SHALL exit zero

#### Scenario: A declaration the host will not follow
- **WHEN** `artifacts` leaves the project
- **THEN** the check SHALL report the refusal and SHALL exit non-zero
