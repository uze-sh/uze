# UZE Harness Conformance Lab

The Lab proves what the **real external harnesses** do with what UZE
produced — the vendor-facing half of the release story. It never mocks a
harness, never re-tests what the main suite owns, and never runs a real
model.

## Architecture: vertical by harness (Python)

The primary unit of understanding is one directory per vendor harness. A
maintainer debugging Antigravity opens `harnesses/antigravity/` and finds
everything there (provider, TUI drive, scenarios, fixtures). Shared code is
deliberately small and vendor-neutral.

```
conformance/
├── lab.py                        # entry: python3 lab.py --harness <h>
├── gate.py                       # adjudication against the declared-limitation registry
├── legs.py                       # the contract | vendor legs of a vertical
├── matrix.py                     # cross-harness compatibility matrix
├── DECISIONS.md
├── _fixtures/
│   └── marketplace/               # final isolated resources: Skills + MCP
├── contract/                     # what every harness must prove, in outcome
│                                 #   terms; names no vendor
├── shared/
│   ├── common.py                 # vendor-neutral: docker topology, per-run
│   │                             #   TLS certs, PTY screen/waiter, evidence
│   └── capture.py, markers.py, variation.py, vocabulary.py, websocket.py
├── evidence/                     # expected.json (declared limitations),
│                                 #   per-harness summaries, tools/ snapshots
├── experiments/<vendor>/         # versioned hypotheses outside the canonical suite
├── tests/                        # the Lab's own unit tests (no docker)
├── discovery/                    # observation-only tooling (mitmproxy
│                                 #   addons, host scripts) — NEVER required
│                                 #   for conformance execution
├── harnesses/                    # each vertical also carries bindings.py (how
│   │                             #   the contract drives it; `unsupported`
│   │                             #   declarations) and vocabulary.json (the
│   │                             #   Lab's expectation of its tool names)
│   ├── antigravity/              # Real AGY (latest channel) + synthetic Gemini
│   │   ├── provider.py           #   fake_gemini (plain HTTP 9999)
│   │   ├── scenarios.py          #   onboarding, /skills, /mcp, turn,
│   │   │                         #   model-facing, MCP round-trip, state,
│   │   │                         #   hooks (deny/allow/order)
│   │   └── fixtures/             #   synthetic seeds (settings, state, sse)
│   ├── claude/                   # Real Claude Code (latest channel) + synthetic Anthropic
│   │   ├── provider.py           #   fake_anthropic (TLS 443, hardcoded hosts)
│   │   ├── scenarios.py          #   onboarding, /plugin, /mcp, turn,
│   │   │                         #   model-facing (policy preserved), finding,
│   │   │                         #   hooks (deny/allow/order)
│   │   └── fixtures/             #   claude.json + settings.json (theme)
│   ├── codex/                    # Real Codex (latest channel) + synthetic OpenAI
│   │   ├── provider.py           #   fake_openai (TLS 443, WS→HTTPS fallback)
│   │   ├── scenarios.py          #   trust, /skills, /plugins, /mcp, turn,
│   │   │                         #   model-facing, plugin-list state,
│   │   │                         #   hooks (deny/allow/order)
│   │   └── fixtures/             #   auth.json seed
│   └── opencode/                 # Real OpenCode (latest channel) + synthetic
│       ├── provider.py           #   OpenAI-compatible (plain HTTP 9999)
│       └── scenarios.py          #   /skills, /mcps, turn, model-facing,
│                                 #   MCP tool round-trip in the TUI,
│                                 #   hooks (deny/allow/order); no fixtures/:
│                                 #   the provider is config-driven
```

## Golden signal: Real Harness + Synthetic World

Each vertical proves, against the REAL harness binary in a disposable
`--internal` Docker network (zero external Internet, zero tokens, zero
credentials):

```
real uze → real harness → real TUI → synthetic provider → deterministic result
```

Run (3x clean is the gate): `python3 lab.py --harness <h>`, both legs, or
`--part contract|vendor`, or one contract with `--contract <name>`.

What a run proves, and how it is kept honest:

- **The vocabulary is measured, not recalled** (`shared/vocabulary.py`).
  Every provider records the tools the harness declares to its model, and
  the hooks contract's census group records the name and input every call
  reaches a hook with. The Lab's own expectation
  (`harnesses/<h>/vocabulary.json`) is checked against both; UZE's binding
  tables are checked against the committed snapshot
  (`evidence/tools/<h>.json`) by `cargo test` (`hooks::measured_tests`). A
  provider refuses to script a tool the harness never declared, and the run
  fails on it.
- **Every claimed hook cell is exercised** (`contract/hooks.py`): every
  bound alias, every claimed event and effect, first-deny-wins and
  fail-closed, in the harness's TUI. A fixture handler (`scripts/probe`)
  writes a record of every `HOOK_*` value it received inside the harness
  container; that record, not a relayed text or an absent side effect, is
  what proves a hook ran.
- **No verdict without an observation.** An absence needs a presence proof
  (`check_absence(..., proof=)`), a limitation is a measurement
  (`declare(name, holds, ...)`), and `tests/test_lint.py` refuses a literal
  verdict, a proofless absence, a marker the scripted call already carries
  and a common-word marker.
- **The Lab answers no prompt a person meets** except on screen, the way a
  person does: folder trust, Codex's hook review, Claude's auto-mode notice
  and every tool approval are answered through the harness's interface.
  The few answers outside UZE's scope are entries under "Prompts the Lab
  answers" in `DECISIONS.md`, and the lint fails on one that names none.
- **Update and removal are exercised** (`contract/lifecycle.py`) from what
  the model is offered and what is left on disk.
- **What a harness loads from a directory is traced** (`contract/configuration.py`):
  the kernel says which paths the release looked for, and UZE has to name each
  that may run something, as that harness's, before it starts one in a dots.
  Every path UZE names is in the trace or explained by the binding. What is
  traced is one headless turn: its start, and one file read in a directory below.

What the harness runs is the generated `hooks/exec` wrapper, not the `uze`
binary. Runs are grouped `describe`/`test`-style so a growing suite stays
interpretable, and every wait aborts when the harness process dies instead
of burning its try budget.

Evidence JSON goes under `AGY_OUTDIR` (default
`/tmp/harness-conformance/<harness>/run<N>`). The exit code is 0 only when
every check passed the gate (a declared limitation passes only when it was
measured reproducing on a registered version, or on a new one — see below).

## Gate semantics and evidence integrity (ADR-035)

Every run is adjudicated against `conformance/evidence/expected.json`, the
**declared-limitation registry** — the anti-false-positive contract
(`gate.py`):

- a **declaration without a registry entry** fails the run;
- an entry naming `*` or no version fails: versions are where the
  limitation was measured;
- a declaration whose **measurement did not run** fails as unproven;
- a declaration whose measurement **found the control** fails as
  *escalated*, as does a registered check that records an ordinary pass,
  until the check is promoted and the entry removed;
- a declaration that **reproduced on a version the entry does not name**
  passes, and the run writes `expected.next.json` beside its evidence with
  the version added, for a maintainer to review and commit.

Every run also records **version provenance**: the real harness version is
probed with the vendor's own `--version` flag (`claude --version`,
`codex --version`, `opencode --version`, `agy --version` — the same probes
the product integrations use), and the run manifest in `verdict.json`
carries harness/uze versions, fixture revision, image id, and timestamps. A
harness version change vs. the previous committed summary is reported as an
explicit `VERSION DRIFT` event.

**Absence assertions** (a marker that must never appear) evaluate only
beside a presence proof from the same turn, and after the turn settled and
the TUI went quiet (`settle_and_quiet` + `check_absence` in
`shared/common.py`); an unproven or unsettled absence fails instead of
passing by accident. Both windows are timed on `time.monotonic`: a wall clock that a
WSL guest re-syncs under the run stepped the budget past its deadline on the
first comparison and failed two claude `hooks > order` checks on a turn that
had settled correctly. `conformance/tests/test_settle.py` holds that, and
`UZE_CONFORMANCE_SETTLE_TRACE=1` prints the window's decision per read.

Per-harness **evidence summaries** are written beside the run evidence and
uploaded as **Actions artifacts** (retention-days 90; local runs write into
`conformance/evidence/` for the version-drift baseline) — the audit trail
without CI-to-main push races or commit churn (ADR-035 revised).

That baseline has **no automatic writer, and the gate does not police it**.
CI never commits it; it moves only when a maintainer runs
`make lab-evidence HARNESS=<h>` and commits the result. Two failure modes
follow, both observed: a summary can go stale, so the `VERSION DRIFT` it
reports is measured against an arbitrary point in the past rather than the
last known-good run; and a summary can sit **red** in the repository
indefinitely — `opencode.json` recorded 3/24 with twenty-one failures for
twenty-two days, having been carried in by an unrelated commit, while the
vertical itself was green. Re-record all four whenever a vendor channel
moves, and read a summary's `recorded_at` before trusting it. Making the
gate refuse a stale or failing baseline is a change of its own.

**CI gate**: PR runs each vertical once (with `--retry-once`, which reruns
only a run-level crash, never an assertion failure); the nightly
`conformance-stability` job runs each vertical **3 consecutive times** and
fails on any flake — the promotion gate for changing the registry or the
suite. Verify the gate locally with `python3 conformance/tests/test_gate.py`
(no docker needed).

**Two legs per vertical, and reusing a passed one**: CI runs each vertical
as two legs, the common contract and the vendor's own scenarios
(`lab.py --part contract|vendor`); a local run without `--part` performs
both. A pull request or a push to `main` does not run a leg again when one
already passed against the same harness version and the same content of
everything that vertical reads (`.github/scripts/proof.py` names both
halves; its `test_proof.py` holds which paths reach which vertical). The
versions are read from the freshly built image, so a vendor release is
always a real run; a change to one vendor's integration or scenarios runs
only that vertical; the terminal UI, its extensions and the Lab's own unit
tests reach none. A pass records its proof as an artifact named by the key,
in the run that holds the evidence, so the push to `main` after a merge
reuses what the pull request proved. This is a decision about whether to
run, not a record of what ran: the evidence above is untouched, and an
`unknown` version, the nightly and a hand-started run always run for real.

## Exploration modes (sandbox, experiments, variations, matrix)

The Lab doubles as an exploration surface for the agent or a maintainer —
the same real-harness + synthetic-world topology, made interactive:

- **`lab.py --harness <h> --sandbox [--shell] [-- cmd...]`** keeps the
  disposable network + provider alive and hands over a recorded session:
  the harness's own TUI (default), a rootless shell inside the harness
  container with the fixture market pre-registered (`--shell`), or one
  scripted command (`-- cmd...` — the non-interactive path agents use).
  Sessions are recorded with the usual cast/timing evidence; teardown is
  disposable unless `--keep`. `make lab-sandbox HARNESS=<h>`.
- **Experiments** (`conformance/experiments/<vendor>/<name>.py`) are
  versioned hypotheses outside the canonical suite — same scenario
  contract, no gate registry. A new finding is an experiment first;
  promotion into the canonical suite requires **3 consecutive clean runs**
  (the same rule as the registry). `lab.py --harness <h> --experiment
  <vendor>/<name>` — verdict recorded under
  `<outdir>/experiments/<vendor>-<name>/verdict.json`.
- **Adversarial variations** (`--variation SPEC`) script degraded provider
  paths: `slow_sse:<s>`, `disconnect_after:<n>`, `duplicate:<event>`,
  `malformed:<event>`, `chopped:<n>`. Providers emit through
  `shared/variation.py`; a kind a provider cannot express is *recorded* as
  its observed tolerance (`/app/variation.json`), never faked. Unset spec =
  exactly the canonical single write.
- **Compatibility matrix** (`lab.py --matrix conformance/variants.json
  [--harnesses a,b,c]`) runs every (variant × harness) cell — overlay
  variants on the fixture marketplace (`hooks.json` shapes, `invoke:`
  policies, AGENTS.md forms) — through the harness's canonical vertical,
  and renders one PASS/ADAPTED/FAIL grid with evidence links under
  `conformance/matrix/<run>/`. Trade-offs are measured, never assumed;
  cells are independent runs, on-demand/nightly only (never the PR gate).
  `make lab-matrix VARIANTS=... HARNESSES=...`.

- **`--discovery`** captures every raw request the harness sends to the
  provider (provider-side, no proxy topology) beside the run evidence as
  `raw-requests.log` — raw captures never enter the repository. Works on
  sandbox, experiment, and canonical runs, across every per-phase provider
  restart.

- **`UZE_LAB_IMAGE=<image>`** runs any mode against an older build of the
  Lab image — the way to tell a vendor regression from a Lab change is to
  run the same scenario against the harness version that last passed.

## How each harness's synthetic world hooks in

| Harness | Hook | Provider |
|---|---|---|
| Antigravity | `GOOGLE_GEMINI_BASE_URL` + API-key mode | plain HTTP 9999 |
| Claude | TLS interception of hardcoded hosts (`/etc/hosts` + `NODE_EXTRA_CA_CERTS`) | TLS 443, Anthropic Messages SSE |
| Codex | TLS interception of `api.openai.com` + `auth.json` seed | TLS 443, WebSocket (RFC 6455, JSON events per frame) + Responses SSE fallback |
| OpenCode | custom `baseURL` in the global `opencode.json` (no TLS needed) | plain HTTP 9999, Chat Completions SSE |

Harness containers run with `--security-opt seccomp=unconfined`: codex's
own tool sandbox (bubblewrap) needs user namespaces, which the default
seccomp profile blocks — the topology is already disposable and rootless
(`--internal` net, tmpfs, no Docker socket), so relaxing userns for the
harness's own sandboxing is a documented prerequisite, not an escape
hatch.

The per-run TLS certs are generated with openssl into the run's outdir —
nothing is committed, nothing is reused across runs.

## Shared final-resource marketplace

`_fixtures/marketplace/` is the Lab's dedicated, complete marketplace. Each
vertical starts from a fresh copy and selects the plugins it needs, so the
same `flow` Skills, MCP resources, and portable-hook plugins (`hook-plugin`,
`hook-order-plugin`, `hook-fail-plugin` — the fail-closed contract fixture —
and `hook-session-plugin`, a `SessionStart` group beside a `PreToolUse` one;
ADR-033) are exercised across harnesses without each scenario rebuilding
them by hand. `flow` also carries one agent of each shape the `agent`
contract asks about (flat, nested, renamed by its frontmatter, and written
with Claude-only fields) and a `locate` Skill that names a file outside
`skills/` through `${PLUGIN_ROOT}`; the labels and markers both sides read
are in `shared/markers.py`. `lab.py` validates
the inventory and the MCP runtime placeholders before it starts Docker.

The image bakes this tree at build time. To run a fixture edit against an
image built before it, overlay the working tree:
`UZE_MARKETPLACE_MOUNT=$PWD/conformance/_fixtures/marketplace python3
conformance/lab.py ...`.

This is intentionally separate from `tests/_fixtures/`: those fixtures are
small, stable inputs for deterministic Rust tests, while this marketplace is
the evolving final resource set for real-harness evidence. The two trees may
have equivalent examples, but neither is an implicit source for the other.

## Watching a run (the TUI, rendered correctly)

Every TUI phase is recorded (`scriptreplay`-compatible typescript + timing)
into the run's outdir. `make lab-replay` replays the most recent session
with correct rendering — ANSI, colors and all — as if it were live:

```bash
make lab-run HARNESS=opencode   # run the vertical (records the session)
make lab-replay                 # replay it, rendered correctly
```

In CI, the suite runs in its own workflow, `conformance.yml`: called by
`ci.yml` when a change reaches the Lab's paths, and nightly on its own, one
leg per harness and part (`antigravity | claude | codex | opencode` ×
`contract | vendor`); each run's evidence lands as a build artifact.

## Honest findings (documented, never a pass)

What a harness cannot do is not written here: it is a declared limitation in
`conformance/evidence/expected.json`, measured on every run and pinned to the
versions it was observed on, with the reason in the harness's `bindings.py`
(`unsupported`). Read that registry for the current list. Today it holds
Codex's and OpenCode's lack of any way to keep a model-only Skill from the
person (it is listed and invocable); Claude Code searching through Bash
rather than `Grep`, and rendering every `PreToolUse` denial as a hook error;
Codex delivering file writes and edits to hooks as `apply_patch` with no
path, and letting a call through when a hook command cannot start;
OpenCode's permission prompt not showing a hook's reason, and OpenCode
reading no project agents; and Antigravity dropping an agent that carries
`model`.

## Discovery

`discovery/` holds observation-only tooling (mitmproxy addons, host
observation scripts). It is never required for conformance execution, and
raw vendor captures never enter the repository.

## Adding the next harness

1. Use `discovery/` locally to learn the harness's synthetic-auth and
   provider-redirect hooks (observed, never assumed).
2. Add `harnesses/<vendor>/` (bindings.py, provider.py, scenarios.py, vocabulary.json, fixtures/ when it needs seeds).
3. Run 3x offline; the vertical is green when it passes 3 consecutive runs.
