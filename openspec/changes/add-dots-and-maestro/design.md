## Context

Observed in the tree today:

- `agents.yaml` is "one file, sections by owner" (`uze-core`'s
  `project/manifest.rs`): `marketplaces:` is read by the package manager;
  `workspace:` is carried unread and parsed by `uze-workspace`. Reading
  rejects unknown fields, so a new section is registered on purpose.
- The project root is the nearest ancestor holding `agents.yaml`, before a
  repository root (`command-grammar`). A directory with a manifest and no
  `.git` is already a project.
- A space is a group of agents bound to no directory (ADR-058); isolation is
  a property of the agent (ADR-053); an agent's work is kept in Git refs and
  a checkout is capacity (ADR-062).
- An agent started in the space's root is read but never delivered
  (`agent-isolation`), which is what a maestro needs.
- The launch's context is composed per launch and never written into a
  checkout (`agent-context-channel`); `AGENTS.md` is the operator's and no
  production code writes it.
- `uze agent work split|join` gives subagents checkouts; nothing lets an
  agent start another agent for a repository and a role.
- What a project's commands run is gated by the operator's approval
  (ADR-055).

See proposal.md for why.

## Goals / Non-Goals

**Goals:**
- One manifest, one parser, one `check`; a dots is a use of `agents.yaml`,
  not a second format.
- Nothing UZE-specific has to be committed to a repository that does not use
  UZE.
- A maestro that sizes a team from a problem, within a cap the operator set.

**Non-Goals:**
- Renaming `workspace:` to `defaults:`: designed here, shipped by the change
  that follows (Decision 9).
- Adopting an existing local clone by path (`git: ~/work/back`).
- An atomic delivery across repositories: delivery stays per repository.
- Enforcing read-only on a `read` agent beyond what the harness offers.
- Moving `artifacts:`, which stays where it is read today.
- Any lock of repository commits, and any new delivery path for rules and
  skills.

## Decisions

1. **One manifest survives, and it is `agents.yaml`.** `dots.yaml` would
   repeat `marketplaces:` and the policy, and `uze add` would have to write
   two files. A dots is a project whose manifest declares `repos:`; the
   package manager and its lock are unchanged. *Rejected:* `dots.yaml` and
   `dots.lock` (a lock of commits is what submodules do, and the intent is a
   branch, not a pin); renaming everything to `dots.yaml` (renames every
   surface for a noun).

2. **A repository entry reads like a marketplace's.** Source and use sit in
   one entry (`git`, `ref`, `path`, the policy keys, `roles`), and identity
   comes from the structure, as `plugin@marketplace` does. This replaces a
   separate `projects:` map that would repeat the name and the schema. The
   policy keys are the existing type, so an entry and the common policy are
   one parser.

3. **Precedence, strongest first:** the repository's own `agents.yaml`, the
   dots' entry, the dots' common policy, the default; `agents.local.yaml`
   applies on top for what is personal. The repository's file wins because
   it is the repository's contract; this is an assumption to confirm.

4. **Clones live in the dots, ignored through `.git/info/exclude`.** The
   dots' working tree is where the operator opens an agent, so the clones
   sit beside `AGENTS.md`. A committed `.gitignore` would change when
   `repos:` does and collide across a team; the local exclude file is never
   committed. `check` verifies the exclude matches `repos:`. A clone moves
   only by fast-forward on an explicit action.

5. **Roles are files, not a manifest section.** Skills and rules are already
   files under `.agents/`; "the QA uses Codex" is one line in `qa.md`, and a
   second place to say it would drift. The manifest only limits which roles
   a repository allows.

6. **Access, not read-versus-write, is the axis.** Whether an agent needs a
   specific ref decides whether it needs a checkout: `write` and `review`
   do, `read` does not. A `review` agent stands at the author's branch tip,
   which ADR-062 makes possible because work lives in refs and any free
   checkout can host a branch.

7. **A maestro is a root tenant that composes, not an agent that edits.**
   It is the existing "agent in the root" with a context section added to
   the channel; no new placement exists. It spawns through `uze agent
   spawn`, under the `uze agent` audience rule (hidden from `--help`,
   documented in the launch instructions). Isolation for a spawned writer is
   not configurable: parallel maestros and operators make a shared tree
   unsafe, and a refusal with a reason beats a silent downgrade.

8. **The client and the CLI call one service.** The "load a dots" step of
   creating a space and `uze dots add` + `uze install` call the same
   `UzeApplication` method; the client runs it on a thread and answers
   through a channel, so nothing it draws waits on a repository. Per-step
   state is a read model, never the domain.

9. **The `workspace:` rename is staged.** Twelve specs name the section.
   Renaming it here would make this change carry deltas for each; instead
   this change reads `workspace:` as the common policy, and a following
   change renames it with the deltas and the earlier-release handling in
   one place. The user-visible words in this change avoid depending on it.

10. **Spawn is bounded by a cap and a grant.** The cap counts live spawned
    agents and is policy (`agents.local.yaml` may lower it). The first spawn
    of a maestro asks, like the approval of a command (ADR-055), because
    spawning is the maestro acting with the operator's machine.

Updates to `docs/architecture/`: `containers.mmd` and `core-components.mmd`
gain the dots service and the roles; `workspace-components.mmd` gains the
load step; `agent-lifecycle.mmd` gains the spawn path. `make artifacts` and
`cargo test -p uze-extensions` run in the tasks.

## Candidate ADRs

- **A dots is a use of `agents.yaml`, not a format.** Hard to reverse once
  teams share dots repositories; rejected `dots.yaml`/`dots.lock`.
- **A spawned writer is always isolated.** Binds every future placement
  path and narrows ADR-053's "isolation is chosen" to hand-started agents.

## Risks / Trade-offs

- [Nested repositories under a Git repository] → exclude kept by UZE and
  verified by `check`; a hand-edited exclude is reported, not repaired.
- [Cross-repository changes have no atomic delivery] → each repository
  delivers on its own; ordering is the maestro's instruction, not a UZE
  guarantee.
- [A pulled dots can carry commands] → approval is a loading step and a
  pull that changes a command asks again.
- [Resource use: fifteen repositories times several agents] → the cap, and
  `read` agents creating no checkout; ADR-062 records what unbounded
  checkouts cost.
- [A `read` agent can still write if its harness lets it] → not enforced
  here; the harness's own permissions are the lever.
- [The repository's own manifest winning is an assumption] → confirm before
  implementing; flipping it changes one precedence scenario.

## Migration Plan

Additive: a project without `repos:` behaves as before. The section a
manifest already carries is untouched. `uze dots` verbs and `agent spawn`
are new. Rollback is not using them; the `workspace:` rename is its own
change.
