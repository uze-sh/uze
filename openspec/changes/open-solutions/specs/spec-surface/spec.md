## ADDED Requirements

### Requirement: A solution's specs are those it points to
Opened on a solution's directory, the surface SHALL read the places `specs`
declares in `dots.yaml`, each by the dialect found there and headed by the
project it is in, or by the solution's name for its own. A project's checkout
SHALL keep reading its own. An entry that leaves the directory it is relative to, or
names an undeclared project, SHALL be reported and left out.

#### Scenario: Product and technical specs
- **WHEN** the surface is opened on the solution's directory and `specs` lists `specs` and `back:openspec`
- **THEN** both are listed, under the solution and under `back`

#### Scenario: A project not cloned yet
- **WHEN** `back` is declared and not cloned
- **THEN** its entry says so, and the others are listed

#### Scenario: An undeclared project
- **WHEN** `specs` lists `web:openspec` and `web` is not declared
- **THEN** it is reported, and the other entries are read
