## Context

See proposal.md for why; the requirements are in
`specs/session-learning/spec.md`. This design is not closed: the decisions
below are the ones taken, and Open Questions lists what still has to be
decided or proved before the task list can be written in full.

What exists today and shapes the approach:

- `agent-memory` keeps facts at machine scope, as Markdown the operator can
  edit, and an agent's machine fact is a proposal until the operator accepts
  it. Each launched agent's context carries an index: every fact named, and
  the description of each `feedback` fact first.
- `machine-overview` reads each harness's own session records for uses,
  incrementally, and keeps only names and cursors. OpenCode's sessions are
  asked of the harness, never of its database; Antigravity's
  per-conversation databases are never opened.
- `conversation_digest` already reads a harness's records for the briefing.
- uze calls no model. Everything a model does in uze is done by an agent in
  a harness the operator chose.
- A manual pass over one harness's records on one machine, used as the
  evidence for this change: about 95% of the records carrying the user role
  were not typed by a person (subagent turns, tool results, injected text),
  and uze's own automated launches were a large share of the sessions. What
  was left, three months of one person's typing, was about 130 000
  characters. Matching on words found the loud patterns and missed the
  useful ones; reading found them.

## Goals / Non-Goals

**Goals:**
- One reading of the operator's own words across every detected harness.
- Findings the operator can count, read, correct and erase.
- Preferences and procedures reach all four harnesses through the memory
  that already reaches them.
- Friction is measured before and after it is fixed.

**Non-Goals:**
- Fixing a friction. uze names it and counts it; the fix is the operator's,
  or an agent's when asked.
- A model of the operator beyond what they typed: no reading of code, of
  what agents answered, or of tool output.
- Sharing findings between machines or people. Machine memory is already
  plain files the operator can carry.
- Search by similarity. The index fits in context at the sizes measured.

## Decisions

**Three kinds, told apart by what the message does.** A message that
corrects the agent's answer is a preference; one that gives the same order
once the work is done is a procedure; one that reports something the
operator did because the agent could not is a friction. The test is whether
an agent that obeyed perfectly would make the message go away: for the
first two it would, for the third it would not. *Alternative:* one kind,
"things the operator repeats", all written to memory. Rejected: it turns a
broken environment into an instruction, and the agent cannot follow an
instruction to not be blocked.

**Episodic memory is the harness's, semantic is uze's.** The records are
never copied. uze keeps findings, counts and cursors. *Alternative:* an
index of messages, in SQLite or a vector store. Rejected: it would be a
second copy of the most sensitive data on the machine, and at about twenty
findings after three months nothing needs it.

**Findings are not cache.** A fixed friction is judged against counts that
outlive the harness's own records, so the counts and the states live in
the state tier, not in `cache/`. The cursors may be cache: losing them costs
a re-read, not an answer.

**uze extracts, an agent reads.** Telling a typed message from a machine
one is deterministic and belongs in the integrations, tested per harness.
Telling a preference from a friction needs a reader, and uze has none, so a
native skill does it in a session the operator started, from the extracted
text, and hands findings back through agent-facing verbs. *Alternative:*
classify by word lists in uze. Rejected on evidence: the first word filter
written for the manual pass dropped the clearest friction in the corpus,
because a phrase repeated across sessions looked like a test fixture.

**One reader for every harness, named before the first reading.** The
value is one picture of the operator, so the agent the operator started
reads the typed text of every detected harness, not only its own. That
sends words typed into one provider's harness to another provider's model,
which a machine bound to one approved provider may not allow. So the first
reading names which harnesses' records will be read and which harness
reads them, and the operator may leave any harness out; the choice is kept.
*Alternative:* each harness reads only its own records. Rejected: four
partial profiles, and a harness used little never learns anything.

**Acceptance reuses the memory proposal.** A preference or a procedure is
proposed as a machine fact of type `feedback`, with its evidence as
provenance. No second approval surface.

**A friction is not a memory fact.** It is kept as its own record, with a
state: open, fixed, discarded.

## Open Questions

1. **Does an index line hold in every session?** A preference has to apply
   without being asked for. Memory gives each agent the description of each
   `feedback` fact, not its body, cut at 160 bytes, under a sentence saying
   facts are notes, not instructions. A first run by hand, the context
   handed as a project instruction file rather than through uze's own
   channel, with a control without the fact: Codex, OpenCode and
   Antigravity each followed a one-line answer-shape rule unprompted
   (answers a quarter to a sixth of the control's length, ending on the
   question the rule asks for). Claude was not measured: the document
   could not be made to reach it headless. Still to prove in the Lab:
   the same through each real channel, and Claude. If it holds, a
   preference is one line of at most 160 bytes and `agent-memory` does
   not change; if not, memory needs an always-given core.
2. **When does learning run?** Only when the operator asks; or offered by
   the workspace when enough new sessions exist. It is never a background
   model call, since uze makes none.
3. **What evidence may quote.** Counts are safe. A short phrase in the
   operator's own words makes a finding recognisable, and is a message
   fragment kept on disk. Shown at proposal time only, or kept.
4. **Harnesses that write their own memory.** Claude agents are given no
   uze write instruction. The skill's hand-back has to work there without
   contradicting that.
5. **Procedures that are really rules.** A procedure that holds only for
   one kind of project is a rule, and rules are not delivered machine-wide
   today. `add-solution-rules` may change that; until then every procedure
   is a machine fact.
6. **Names.** The capability, the verbs and the skill are placeholders.

## Risks / Trade-offs

- **The reading is the product's most sensitive one.** Mitigated by reading
  only typed text, copying nothing, the secret refusal on every finding,
  and erase. The text still passes through a model: the operator is told
  which one before the first reading, and can leave a harness out.
- **A wrong finding becomes a standing instruction.** Mitigated by the
  proposal and by the fact being editable text. A finding accepted in error
  is removed like any machine fact.
- **uze's own launches pollute the history.** Every automated launch uze or
  its Lab makes has to be recognisable as such in the records, or the
  operator's profile is learned from test prompts.
- **Findings depend on the reader.** Two models may name the same pattern
  differently. Counts are recomputed by uze from the extraction, never
  taken from the model.
