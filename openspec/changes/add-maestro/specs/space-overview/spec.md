## MODIFIED Requirements

### Requirement: Settings of this machine stand apart
`slots`, `idle_days` and, for a solution, `max_workers` of `[team]` SHALL be grouped as
`Only on this machine`, apart from the rest, and written to `config.toml` in a solution
too. Changed on a solution's defaults row, the drawer SHALL say that all the operator's projects take it.

#### Scenario: In a solution
- **WHEN** the operator changes `slots` on `back` in a solution
- **THEN** `back`'s table in `config.toml` holds it, and `dots.yaml` does not change

#### Scenario: How many workers at once
- **WHEN** the operator sets `max_workers` to three on a solution's defaults row
- **THEN** `[team]` in `config.toml` holds it, each solution may have three workers not finished, and no project's row lists the key
