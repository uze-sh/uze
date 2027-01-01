## Why

An operator repeats themselves to their agents. The same correction to how
an answer is shaped, the same order once the work is done, the same "that is
unlocked now, go on" when an agent stops on something the machine should not
have let it stop on. Each harness records those sessions, and none of them
reads its own history to stop the repetition; whatever one harness does learn
stays inside it.

uze already has the two ends of this. Machine memory keeps facts every
harness is given, and an agent's machine fact waits for the operator to
accept it (`agent-memory`). The machine overview already reads each
harness's own session records, incrementally (`machine-overview`). Nothing
joins them: memory is only as good as what an agent happens to write down
in the middle of other work.

A manual pass over three months of one machine's sessions showed the join is
worth making. Read alone, what the operator had typed fit in one reading and
gave about twenty findings, each countable, including a blocker that had
interrupted work in seven separate sessions and that nobody had stopped to
fix.

## What Changes

- uze reads what the operator typed, and only that, from the session
  records each harness already keeps: no tool results, no subagent turns,
  no text the harness injected, no launch a person did not type.
- What repeats becomes a finding of one of three kinds, each with its own
  destination:
  - a **preference** (the operator corrects how the agent answers) becomes
    a machine memory fact;
  - a **procedure** (the operator gives the same order after the work)
    becomes a machine memory fact;
  - a **friction** (the operator reports having done something the agent
    could not) becomes an open item to fix in the environment, never an
    instruction to agents.
- Every finding carries its evidence: how many messages, in how many
  sessions, on which harnesses, between which dates.
- Nothing is applied on its own. Preferences and procedures go through the
  proposal the operator already accepts or discards; a discarded finding is
  not proposed again.
- A friction the operator marks as fixed keeps being counted, so uze can say
  it was not seen again, or that it came back.
- Session records stay where the harness wrote them. uze keeps findings,
  counts and the point each record was read up to.
- Reading the records is uze's; turning them into findings needs a model,
  and uze calls none. A native skill does it, inside a session the operator
  started, from what uze extracted.

## Capabilities

### New Capabilities
- `session-learning`: what uze reads of the operator's own words from the
  harnesses' session records, the three kinds of finding and where each
  goes, the evidence a finding carries, and the bounds on what is read,
  kept and applied.

### Modified Capabilities
None yet. Whether `agent-memory` changes depends on an open question in
design.md: if a memory index line is not enough for a preference to hold
in every session, this change adds a delta there.

## Impact

- `uze-integrations`: per harness, a reader of operator-typed text from the
  session records, beside the usage reader the machine overview added.
- `uze-core`: a harness-neutral model of an operator message, a finding and
  its evidence; an optional `IntegrationPort` method whose default answer
  is "not known".
- `uze-application`: the extraction, the findings store, and the cursors.
- `src/cli`: the agent-facing verbs that hand over the extracted text and
  take findings back.
- `plugins/uze`: one new skill.
- No new dependency. No harness is given a hook.
