## MODIFIED Requirements

### Requirement: `dots.yaml` has a closed set of sections
`dots.yaml` MAY declare `marketplaces`, `projects`, `workspace` and `specs`, and a
project MAY hold exceptions to the `workspace` settings beside its remote. `specs`
SHALL list directories: a bare path is inside the solution, and `<project>:<path>`
inside that project. Any other section, or a key written twice, SHALL be refused,
naming it. UZE SHALL edit the file in place, keeping its comments, SHALL write no
resolved revision into it, and SHALL commit nothing.

#### Scenario: A mistyped section
- **WHEN** `dots.yaml` declares `project:`
- **THEN** it is refused, naming `project`

#### Scenario: A comment survives
- **WHEN** `uze add flow@acme` runs in a solution's directory whose `dots.yaml` has comments
- **THEN** `flow` is listed under `acme`, every comment is where it was, and the change is not committed
