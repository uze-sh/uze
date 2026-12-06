## Context

Observed in the tree today:

- `agents.yaml` is "one file, sections by owner" (`uze-core`'s
  `project/manifest.rs`): `marketplaces:` is read by the package manager;
  `workspace:` is carried unread and parsed by `uze-workspace`. Reading
  rejects unknown fields, so a new section is registered on purpose.
- The project root is the nearest ancestor holding `agents.yaml`, but the
  walk ends at the first `.git` (`project_root.rs`), and a test pins that a
  repository never inherits a manifest from above it. The terminal anchor
  does not stop there, so the two already disagree inside a clone.
- A space is a group of agents bound to no directory (ADR-058); isolation
  is a property of the agent (ADR-053), which already refuses a placement
  that cannot isolate; work is kept in Git refs and a checkout is capacity
  (ADR-062).
- Two placements exist, isolated and in place (`Placement` in
  `worktree.rs`). `split_work` already cuts a checkout from another agent's
  branch and gives it a branch of its own.
- An agent started in the space's root is read but never delivered
  (`agent-isolation`), which is what a maestro needs.
- The launch's context is composed per launch and never written into a
  checkout (`agent-context-channel`); `AGENTS.md` is the operator's and
  exactly one production writer exists.
- What a project's commands run is gated by the operator's approval
  (ADR-055); `uze-workspace` already has a file lock.

See proposal.md for why.

## Goals / Non-Goals

**Goals:**
- One manifest, one parser, one `check`; a dots is a use of `agents.yaml`.
- Nothing UZE-specific has to be committed to a repository that does not
  use UZE, including when someone runs `uze add` inside a clone.
- A maestro that starts agents from a problem, within a cap and a grant the
  operator controls, without UZE knowing any team's vocabulary.

**Non-Goals:**
- Renaming `workspace:` to `defaults:`: designed here, shipped by the change
  that follows (Decision 9).
- A role vocabulary in the core (reviewer, tester). UZE reads a portable
  agent's declared permissions (Decision 15), and a team that wants a
  vocabulary ships it as a plugin or portable agents.
- Adopting an existing local clone by path, or locking repository commits.
- An atomic delivery across repositories: delivery stays per repository and
  stays the operator's action.
- Enforcing read-only for an agent started with `--no-checkout`.
- Moving `artifacts:`, which stays where it is read today.

## Decisions

1. **One manifest survives, and it is `agents.yaml`.** `dots.yaml` would
   repeat `marketplaces:` and the policy, `uze add` would have to write two
   files, and the root resolver would have to choose between them.
   *Rejected:* `dots.yaml`/`dots.lock` (a lock of commits is what submodules
   do, and the intent is a branch); renaming everything (about 775
   occurrences in 61 files for no behavior). Two independent reviews chose
   this.

2. **A project entry reads like a marketplace's, under `projects:`.** The key is `projects`, not `repos`: it is UZE's own word for a directory agents work in, it already names the sidebar's rows, and it leaves room for a listed directory that is not a Git repository. A listed clone is a member of the dots' project, so the root an agent resolves is the dots. Source and use sit in
   one entry, and identity is structural. `uze-core` reads only the source
   half (`git`, `ref`, `path`), so a package command never fails over a
   policy typo; `uze-workspace` reads the policy half and refuses unknown
   keys, as `declaration.rs` does for `workspace:`. The clone is made by the
   dots service, not by the package manager's `install`, which may not name
   the workspace; the CLI's `install` calls that service when `projects:` is
   declared.

3. **Membership is a walk that crosses one `.git`.** The resolver and the
   terminal anchor agree: at a repository root the walk looks at the parent's
   manifest and continues only if it lists that directory. This is the
   precedence the operator asked for ("inherit the parent's policy as long
   as the manifest declares it"). Policy edits for a member go to the dots'
   entry, so no manifest is created in a repository that does not use UZE. A
   tracked `agents.yaml` the repository holds still wins inside it; that is
   an assumption to confirm.

4. **Clones live in the dots, ignored through marked lines in
   `.git/info/exclude`.** The dots' working tree is where an agent is opened,
   so clones sit beside `AGENTS.md`. A committed `.gitignore` would change
   with `projects:` and collide across a team. UZE marks its lines so it can
   remove a dropped entry's and report a hand-edited one.

5. **No role kinds in the core.** The earlier design had a role file with an
   access profile (read, review, write). Review fit neither placement kind,
   Git refuses one branch in two worktrees, and read-only cannot be
   enforced. A spawned agent is isolated like any agent, cut from the target
   or from `--from <ref>`, which `split_work` already does for subagents; a
   tester is an isolated agent cut from the developer's branch, with no new
   placement. `--no-checkout` maps to the existing in-place placement and is
   needed anyway outside Git. Purpose lives in the task text, the maestro's
   instructions and, for a team that wants a vocabulary, portable agents.

6. **A maestro is a root tenant that composes.** It is the existing "agent
   in the root" with a context section of the repository map. The dots'
   `AGENTS.md` is not sent again: the harness reads it. It spawns through
   `uze agent team add --project` under the `uze agent` audience rule.
   Agents it adds open beside it as siblings, not children, because child rules
   (`checkout-accounting`) block delivery of unjoined children and refuse a
   split from a non-isolated caller.

7. **The grant is asked in the client.** ADR-055's approval verb needs a
   terminal and refuses inside an agent UZE launched, so a maestro cannot
   grant itself. The grant is kept per dots in the tier of the approval of
   commands. The cap is `max_spawned`, per dots, counted over the records that are
   not in a terminal state (waiting included, children included) and
   checked before a slot is asked for; the overlay may only lower it.

8. **A preset is an optional field of a space, not a kind.** ADR-053's
   first round failed because a kind asked the way of working before an
   agent existed. Here nothing is asked: a space with no preset is created
   by its name, as today. A preset gives the space a root, which partly
   reverses ADR-058 for that mode only. The preset can be a dots or a single
   project root; a project with no `projects:` is a dots of one. The client and
   the CLI call one `UzeApplication` service; the client runs it on a thread
   and answers by channel, so nothing it draws waits on a repository.

9. **The `workspace:` rename is staged.** Twelve specs name the section.
   This change reads `workspace:` as the common policy, and a following
   change renames it with its deltas and the earlier-release handling in one
   place. The new key `max_spawned` and the overlay's `harness` live in that
   section until then.

10. **`workspace.worktree` does not govern spawns.** `manual` means "where
    the operator chose", and nobody chose for an unattended spawn; leaving
    it on the operator's branch is the collision ADR-053 forbids.

11. **The agent grammar has two nouns, and no channel between agents.**
    `work` is about my own work and speaks upward; `team` is about who I
    started and speaks downward. `team add` has one verb and two relations,
    `--project` for an independent agent and `--here` for a child, which
    replaces `work split`; `team merge` replaces `work join` and is refused
    for an independent agent, whose work the operator delivers; `work done`
    leaves the result for whoever started the agent. Messages between running
    agents are not built: harnesses are request-and-response loops that read
    only when they call a verb, so an open socket cannot wake one mid-turn,
    widens what a compromised agent reaches (see the containment audits), and
    gives nothing the existing launch-key-verified journal (as `report`) does
    not. The reader asks, and typing into a pane stays reserved to the
    project's instructions and the extension bridge. *Rejected:* a socket or
    open channel between agents; `ask` from a worker (a blocking call meets
    the harnesses' tool timeouts, and the answer would need a typed pane);
    an MCP inbox (the same pull, only nicer to read; a later change).
    *Cost:* the rename reaches the launch instructions, the plugin's Skills
    (`worktree`, `security-audit`), `web/content/docs/reference/agent-cli.mdx`
    and the glossary, journeys, the Lab's launch-instruction probe, the CLI
    rule and `command_performance.rs`; `checkout-accounting` names the verbs
    only generically and needs no delta.

12. **A worker is a record with a lifecycle, not a pane.** An independent
    agent runs as a headless harness turn and UZE keeps its state in a record
    with a guarded table: terminal states never move, only waiting returns to
    running (by an answer), a report from an earlier run is ignored, and a
    read-modify-write is taken under the dots' lock. How it ended is the
    harness's own exit status, kept apart from the stream, because a pipe
    hides it. The pattern is a task state machine (as in A2A and ACP) with a
    reconciled snapshot, not a log of deltas.

13. **The maestro is told through a bounded journal beside the snapshot.**
    Each change of state appends a note to the launch-key journal that
    `reports.rs` already keeps; the snapshot is the truth and the journal only
    wakes the reader. `team wait` keeps a per-caller cursor so an event between
    two calls is not lost. Delivery is at-least-once with an idempotent
    reader, not exactly-once. *Rejected:* a socket or push channel (see 11).

14. **Answering is a resume, never a keystroke.** `team answer` resumes the
    agent's own session as a new turn and re-applies the posture it first ran
    with (the resumed turn of one harness did not carry its sandbox). It is
    one atomic move, so of two answers one resumes. Whoever the role names
    answers, and the operator can always answer from outside an agent.

15. **A role is a neutral declaration with a measured translation.** The
    frontmatter carries `permissions` in UZE's vocabulary and each harness
    gets it in its own words. Measured on the four harnesses, the same
    forbidden actions were stopped but by different mechanisms: a tool rule
    (Claude), a permission layer (OpenCode), a sandbox setting and no command
    rule (Codex, so degraded), and a command rule that did not cover a file
    tool (Antigravity, so writing outside is degraded). A rule that cannot be
    carried is reported degraded, never allowed. The policy works without an
    operating-system sandbox; a command pattern is not a security boundary.
    A worker's summary is bounded text, stripped of control characters and
    framed as quoted data, never a command, and an agent's account never
    outranks the record. Degraded means not enforced: it is listed for the
    operator to accept before a launch. The approval is keyed on a digest of
    the normalized permissions, so a change from any origin asks again, and
    the maestro does not write under `.agents/`. An answer is text, not a
    grant: only a change to the role permits what it denies. `otherwise`
    covers a voluntary `work waiting` as well as an unforeseen action, and the
    action is the harness's denial where one is reported, else the agent's
    claim. These fields extend `portable-agents` and are never projected into
    a harness file.

16. **A harness's trust prompt is the operator's.** The client shows the
    command that reopens a session and does not accept a harness's folder
    trust on the operator's behalf. Three of the four harnesses ask before
    showing a session; that is stated, not hidden.

Updates to `docs/architecture/`: `containers.mmd` and `core-components.mmd`
gain the dots service; `workspace-components.mmd` gains the preset and the
loading steps; `agent-lifecycle.mmd` gains the spawn path;
`subagent-checkouts.mmd` notes that a spawn is not a split. `make artifacts`
and `cargo test -p uze-extensions` run in the tasks.

## Candidate ADRs

- **A dots is a use of `agents.yaml`, not a format.** Hard to reverse once
  teams share dots repositories; `dots.yaml`/`dots.lock` were rejected.
- **A space may carry a preset and its root.** Supersedes ADR-058 in part
  for that mode, and amends the "creating a space asks nothing but its
  name" scenario.

## Risks / Trade-offs

- [Nested repositories under a Git repository] → marked exclude lines,
  verified by `check`; a hand-edited line is reported, not repaired.
- [Cross-repository changes have no atomic delivery] → each repository
  delivers on its own and only the operator delivers; ordering is the
  maestro's instruction, not a UZE guarantee.
- [A pulled dots can carry commands] → approval is a loading step, and a
  pull that changes a command asks again.
- [Disk: fifteen repositories times several agents] → checkouts are reusable
  slots sized by agents live at once, plus `max_spawned`; primary clones are
  not counted by `uze usage` today.
- [An agent started with `--no-checkout` can still write] → not enforced;
  the harness's own permissions are the lever.
- [A tracked manifest in a clone winning is an assumption] → flipping it
  changes one scenario.
- [A harness cannot carry a rule] → reported degraded per harness; the
  policy never widens to make it fit, and no sandbox is required.
- [A role from a shared repository widens a permission] → approval is asked
  again on a pull that changes `allow`, `deny` or `otherwise`.
- [A harness reports a denial in its own way] → only Claude and, for text,
  OpenCode say so in the stream; the worker's own `work waiting` is the
  uniform signal.
- [Spawn into another repository may not resume as an ordinary launch does]
  → proven against the real harness in the Lab before the verb ships.

## Migration Plan

Additive: a project without `projects:` behaves as before, and a space without
a preset is unchanged. The `dots` verbs are new. Rollback is
not using them; the `workspace:` rename is its own change.

## Open Questions

- Whether `ref` may name a tag or a commit; the first version takes a branch.
- Whether `uze usage` should count the primary clones of a dots.
- Who owns a headless worker's process in production: the PoC uses its own
  process group; the design is a hidden pseudoterminal owned by the runtime,
  not yet tried.
- Whether the maestro's `otherwise` answers are audited per answer or per run.
- `label:` yields to the operator's own label (`project-labels`); whether the
  key is still the right name once the `workspace:` rename lands.
- Whether `team wait`'s default timeout and the grant's wait stay below every
  harness's tool limit; measured only for the harnesses the Lab runs.
- A waiting worker keeps its checkout; whether that is compatible with the
  reuse of slots (ADR-062) under a long wait.
