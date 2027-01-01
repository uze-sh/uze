## Why

A person sees each worker's task, state and last message (`add-maestro`), and asks a finished
one again (`ask-finished-workers`). Two things are still out of reach: what a worker did on the way there, and
how the workers of one request are going as a whole. And every worker runs on its maestro's
harness.

## What Changes

- **A worker's record shows its history**: its latest events, read from the harness's own
  session store.
- **A drawer of the team, grouped by request**, opened from the line above the maestro, with
  what happened lately in each. It needs the maestro to name each request, so that is measured
  first, and the drawer is built only if it holds.
- **`team add --harness`** starts a worker on another harness than its maestro's.
- One sweep of the whole codebase, for what the ten deliveries left between them.

The last of the ten deliveries of ADR-063.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-team`: a worker's history, the team by request, and another harness.

## Impact

- `uze-integrations`: reading a session's latest events, per harness.
- `uze-application`, `uze-workspace`: the request of a worker, and the read model of the drawer.
- `src/cli`, `src/ui`: the options of `team add`, the history and the drawer.
- Docs, journeys, the Lab.
