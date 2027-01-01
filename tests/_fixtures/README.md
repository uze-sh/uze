# Test fixtures

Every persistent test input lives here, in four kinds. Fixtures are
*inputs*, never `$UZE_HOME`: each test installs them into an isolated
[`TestEnvironment`](`crates/uze-testkit`) Store.

| Kind | What it holds | Who consumes it |
|---|---|---|
| `canonical/` | small, stable, valid UZE-authored packages | unit/component/conformance tests (any level) |
| `foreign/` | vendor-native formats integrations must translate | integration conformance (`tests/integrations/**`) |
| `scenarios/` | deliberate broken/edge *static* states | acceptance + negative tests |
| `golden/` | the one evolving "North Star" environment | acceptance only (`tests/acceptance/**`) |

## canonical/

Valid `marketplace.json`-authorable inputs. Keep them SMALL — one fixture proves
one shape; adding "just one more feature" to every fixture is what made the
old `packages/` set hard to reason about.

- `skill-plugin/` — one standard Agent Skill (`skills/uze-e2e`), no vendor
  envelope, no MCP. The ubiquitous baseline package.
- `mcp-plugin/` — MCP-only package (`mcp.json`, no `skills/`); keeps the
  Skill and MCP discovery paths independent by construction (ADR-007
  non-goal). `mcp.json`'s command placeholder
  (`__UZE_MCP_FIXTURE_BINARY__`) is resolved by tests to
  `CARGO_BIN_EXE_uze-mcp-conformance-fixture` — see its `README.md`.
- `multi-mcp-plugin/` — two MCP servers in one package; proves one package
  composes into N named resources.
- `instructions-a/` — a plugin that still ships a root `AGENTS.md`, which
  no release delivers; proves nothing of it reaches a project.
- `flow/` — `flow` package with one Skill `commit`; the canonical
  marketplace/consumer example used all over lifecycle tests.
- `workflow/` — `workflow` package with one Skill `review`; the
  invocation-policy carrier (its `SKILL.md` defines `invoke` blocks).
- `gsd/` — `gsd` package carrying the `gsd-band` reference extension
  (`extensions/gsd-band/`: a `board` view (`board.uze`: the milestone's bar,
  a table of its six phases, the phase in progress and its activity) and a
  compact `summary` section (`summary.uze`), both fed by
  `fixtures/milestone.json`; a `state` source answered by `state.uze`
  under `read:checkout`, and a `refresh` action, which nothing runs until
  scripts do). Installed from a
  linked marketplace by `tests/lifecycle/declared_extension.rs`, by the
  workspace's real-engine test in `src/ui/orchestrator/tests/declared.rs`
  and by the journey
  `journeys/suites/04-workspace/15-an-extension-redrawn-from-the-file-its-author-saves.yml`,
  which stages the same files inline (its container mounts `journeys/` only).

## foreign/

Vendor-native layouts. These are deliberately NOT canonical: they model
what a vendor's own tooling ships, which UZE must *translate*, never treat
as its own format. One per vendor, minimal:

- `claude/native-plugin/` — `.claude-plugin/plugin.json` envelope.
- `codex/native-plugin/` — `.codex-plugin/plugin.json` envelope (copied
  from the conformance lab's legacy plugin-first-conformance shape).
- `opencode/native-plugin/` — OpenCode has no plugin envelope; its native
  surface is the shared `.agents/skills` layout.
- `antigravity/native-plugin/` — Antigravity reads the canonical
  `plugin.json` itself as its manifest; this fixture carries vendor
  metadata fields on top.
- `transcripts/claude.jsonl`, `transcripts/codex.jsonl` — a conversation as
  the real binary files it: one typed turn answered by the Lab's synthetic
  provider, recorded by `conformance/experiments/<vendor>/transcript` and
  replayed through the briefing's reader (`<vendor>/digest.rs`). Re-record
  on a version drift; the diff is what the vendor changed.

## scenarios/

- `eval/` — the agentic model-behavioral evaluation set (left-by-an-earlier-release,
  edited-plugin-block, …). L4 evidence: exercised by
  `docs/capabilities/uze-skill.md`'s manual/agentic eval, never CI.
- `malformed-marketplace/` — `marketplace.json` with a plugin lacking required
  fields.

Scenarios that depend on UZE-generated state (drifted receipts, projection
conflicts, corrupted stores) cannot be static files — receipts carry
machine-specific absolute paths. They are built by the scenario builders in
`crates/uze-testkit` (apply UZE, then mutate), and named by the
behavior they exercise.

## golden/

The one evolving acceptance environment. `marketplace/` is the canonical
marketplace (its `plugins/flow` mirrors `canonical/flow`); `project/` is
the canonical project content. The acceptance suite materializes the
marketplace into a fresh `TestEnvironment` and declares it there —
a checked-in `agents.yaml` could not carry a portable absolute path. It
proves the current canonical product story end-to-end (see
`tests/acceptance/fresh_project.rs::golden_environment_is_healthy`).

## Adding a fixture

Only add a fixture a test actually consumes, and say why in this file. If a
fixture loses every consumer, delete it — do not keep history in fixtures.

## bin/

`tests/_fixtures/` is the fixture tree for the deterministic Rust suites,
reached through `uze-testkit`. The Lab keeps its own isolated marketplace in
`conformance/_fixtures/marketplace/`: the evolving combination of Skills and
MCP the real harnesses exercise, so it never disturbs the small, stable
inputs in this tree.

- `bin/mcp_conformance_fixture.rs` — the **source of the test binary**
  `uze-mcp-conformance-fixture`, not a piece of data: built by the root
  `Cargo.toml` and used by both the deterministic MCP fixture and the Lab's
  isolated marketplace.

## highlight/

One small sample per language the code surface colours, named by the
file the language is found from (`typescript.ts`, `Dockerfile`,
`shell-shebang`), since that lookup is the half of highlighting that goes
wrong. `every_language_fixture_is_read_as_its_own_language` in
`crates/uze-extensions/src/code/tests.rs` compiles each one in and fails
on any read as another language or drawn as plain text. Adding a language
is adding a file here and its name and grammar to that list. Opening the directory in the code surface is also
the quickest way to look at them all by hand.

## images/

The JPEG samples the code surface's image decoding is tested against,
since nothing in the tree encodes JPEG: `rust.jpg` (16×8, one colour) and
`gray.jpg` (8×8, one channel), made with `ffmpeg -f lavfi -i color=…`.
Every other format those tests read is encoded inside the test itself.

## portable-commands/

- `corpus.tsv` — real one-line commands (GitHub Actions `run:` steps,
  `package.json` scripts, devcontainer commands, justfile lines), each
  with the repository, commit and path it came from. Read by
  `crates/uze-core/src/machine/portable_shell/tests.rs`, whose ratchets
  hold the share the portable shell runs and the share whose meaning
  depends on which `sh` runs it to the values the
  `portable-authored-commands` change recorded.
- `collect.py` — how `corpus.tsv` was made, for a corpus regenerated
  on purpose; the ratchets then move in the same change.

## rules/

- `glob-dialect.tsv` — the project-rules glob dialect as one table of
  pattern, path and expected answer (`match`, `no-match`, `invalid`), the
  format described in its header. Read by uze-core's matcher
  (`every_row_of_the_shared_dialect_table_holds` in
  `crates/uze-core/src/project/rules/tests.rs`) and by the generated
  rules engine's tests (`crates/uze-integrations/src/rules/engine_tests.rs`),
  so both readers of a rule's `globs` are proven against the same rows. A `globs` value splits on the commas outside `{…}`
  before any row applies.
- `manifest/<case>/` — `.agents/rules.json` as one table of checkouts:
  each case is a tree of rule files and a manifest (`{root}` in it stands
  for the checkout root, so a case can hold an absolute entry), and
  `expected` lists the rule identities every reader must answer with, in
  order. Staged by `uze_testkit::fixtures::rules_manifest_cases` and read
  by uze-core's discovery (`every_case_of_the_shared_manifest_table_holds`)
  and by the engine (`the_engine_reads_the_manifest_as_the_rust_model_does`),
  so the two readers of the manifest cannot part.
- `handed/<case>/` — what a checkout is handed beside its own rules, as one
  table: `world/` holds the checkout (`work/`, or the directory `inside`
  names), dots, installed plugins and the clones record over them
  (`{world}` stands for where it is laid out), and `expected` lists the
  always-on rules an agent there is given, in order. Staged by
  `uze_testkit::fixtures::handed_rules_cases` and read by the engine and by
  the Rust readers (`a_checkout_is_handed_what_the_shared_table_says` in
  `uze-dots`), so the two cannot part.
- `payloads/` — hook payloads recorded per harness (Claude Code `Read`,
  `Edit`, `Bash`; Codex `exec_command`, `apply_patch`; OpenCode `read`,
  `edit`, `write`, `context`), which the engine's tests replay to prove path
  recovery and what each event answers.
