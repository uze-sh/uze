## Why

A declared extension answers only inside a Git checkout: the runner
refuses every source, action and resident where the agent in front stands
outside one, whatever the extension reaches. That rule was written to
bound `read:checkout`, and it holds back extensions that read no file at
all (one that only speaks to a tracker through `fetch` or `mcp`). A space
is no longer a directory (ADR-058), agents are launched in folders that are
not repositories, and those agents get a bar with nothing in it but a
warning (#431).

## What Changes

- An extension runs wherever an agent stands. The place it is judged in is
  the agent's directory: the project that directory belongs to, or the
  directory itself where it belongs to none.
- The checkout stops being a condition for running and stays a condition
  for reading. `read_checkout`, `list_checkout`, a program and an
  `applies-when` need a checkout; a source that only fetches, calls an MCP
  tool or reads its store does not.
- The bounds of a checkout do not move: never `/`, a volume root, the home
  directory or above it, UZE's own directory, a temporary directory or a
  bare repository. Consent does not widen them.
- A script's `context` gains `directory`, always the agent's directory.
  `context.checkout` is the empty string where there is no checkout.
- What cannot answer for want of a checkout is not applicable there: it
  draws nothing and is not counted as an issue, as an unmet `applies-when`
  already is.
- "Enabled in every project" becomes "enabled everywhere" and covers a
  directory that is no project. An extension wanting an `agent:*` grant
  stays enabled by name only.
- An MCP server an extension calls starts in the agent's directory.

Not in this change: a context that lists the checkouts of a whole space,
a grant to read a directory that is not a checkout, writing a checkout,
and MCP servers over HTTP.

## Capabilities

### New Capabilities

- `extension-places`: where a declared extension runs and what each part of
  it needs from the place: the directory it is judged in, what needs a
  checkout and what does not, the `context` a script is handed, and how a
  part that does not apply is shown.

### Modified Capabilities

- `extension-consent`: "Enabling is per project" covers a directory that is
  no project, and "The checkout is a worktree root, never the home
  directory" stops withholding what reads no file. The capability is still a
  delta of `extension-manifest-and-scripts`, so that change is archived
  first.

## Impact

- `crates/uze-application/src/application/extensions/`: `runner.rs` (the
  gate at the head of an answer, the cache key, `context`), `checkout.rs`
  (unchanged bounds, a new caller contract), `reach.rs` (a reach with no
  checkout), `mcp.rs` (working directory), `program.rs` (refusal without a
  checkout), `report.rs` and `consent.rs` (states and wording).
- `crates/uze-script`: `context` documentation and the reach's refusal.
- `src/ui/orchestrator/declared/` and `src/ui/view/extensions.rs`: what is
  drawn and counted where a part does not apply; "Needs a project".
- `docs/extensions/reference.md`, the author Skill's reference, and
  `openspec/changes/extension-manifest-and-scripts` (`extension-consent`).
- No persisted shape changes: the consent record already keys enabling by
  canonical directory and carries `enabled_everywhere`.
