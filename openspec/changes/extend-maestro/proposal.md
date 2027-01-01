## Why

With `add-maestro` a maestro starts workers, answers the one that waits and reads what each
reports. What comes after is still the person's: a finished worker whose gate failed cannot be
told so, what a worker did is only its own summary, and work in several repositories is
published one by one.

## What Changes

- **`uze agent team ask`** gives a finished worker one more turn, in its own session and its
  own checkout: to fix a check that failed, resolve a conflict or change what it did.
- **A worker can be opened**: its task, its state and its latest events, read from the
  harness's own session store. Nothing can be typed there.
- **Publishing all**: the person asks once, and UZE delivers each ready checkout of a solution
  alone. The maestro is told how each ended.
- **`team add --harness`** starts a worker on another harness than its maestro's.
- One sweep of the whole codebase, for what the eight deliveries left between them.

The last of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-team`: asking a finished worker again, reading its session, publishing all, and
  another harness.

## Impact

- `uze-workspace`: a new run of a finished worker.
- `uze-application`: the team service, and publishing several.
- `uze-integrations`: reading a session's latest events, per harness.
- `src/cli`, `src/ui`: the verb, the option, the view and the question that publishes.
- Docs, journeys, the Lab.
