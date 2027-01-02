## Why

With `add-maestro` a worker that finished is over. Work it left uncommitted, a check that fails or a
conflict found later falls to the person, in a shell, or to another worker that knows nothing of what
the first one did. The first one's session still exists, and can take one more turn.

## What Changes

- **`uze agent team ask`** gives a finished worker one more turn, in its own session and checkout.
  The maestro uses it, and so does the person, from the screen.
- **A click on a finished worker's status asks it**, with the project's instruction for that
  state, as a click does for any agent. Until now it opened a shell in the worker's checkout.
- **A conflict is the worker's to resolve**, in its checkout, and the work is offered again.
- **`resume N workers`**, in the line above the maestro, continues those that were stopped with
  their dots or with the machine. UZE continues none by itself.
- **Where a harness does not hold up, a new worker takes over** the finished one's checkout:
  `uze agent team add --from <worker>`.

The ninth of the ten deliveries of ADR-063, and the first a release may be cut from since
`open-solutions`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agent-team`: asking a finished worker again, what a click on its status does, taking over
  its checkout, and continuing the interrupted ones from the line.

## Impact

- `uze-workspace`: a second run of a worker's record.
- `uze-application`: the team service.
- `uze-integrations`: the resume of a finished session, which the answer to a question already has.
- `src/cli`, `src/ui`: the verb, and the one door for what is sent to an agent.
- The maestro's instructions, docs, journeys, the Lab.
