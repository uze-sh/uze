//! Which crate may name which.

use std::{fs, path::PathBuf};

/// One structural rule: a directory that must not name something.
struct Rule {
    /// Printed first on failure — the rule in one line.
    name: &'static str,
    /// Directory scanned, relative to the repository root.
    scope: &'static str,
    /// The token that must not appear in production source.
    forbidden: &'static str,
    /// Printed on failure. Why this rule exists, in terms of what breaks
    /// without it — not a restatement of the rule.
    reason: &'static str,
    /// What to do instead. A rule an agent cannot act on is a rule that
    /// gets worked around.
    remedy: &'static str,
    /// Permanently allowed, with the architectural reason. Never debt:
    /// nothing here should ever be removed to make a number go down.
    sanctioned: &'static [(&'static str, &'static str)],
    /// Debt, frozen at today's count. Exact, not a ceiling: removing a
    /// violation fails until the number is lowered, which puts every
    /// improvement in a diff and stops a budget from over-permitting.
    budget: &'static [(&'static str, usize)],
}

const RULES: &[Rule] = &[
    Rule {
        name: "the CLI and TUI do not reach past the application facade",
        scope: "src",
        forbidden: "uze_core::",
        reason: "presentation consumes read models from uze-application. Naming the \
                 domain directly makes every domain change ripple into the frontend, \
                 and leaves no single surface that could ever be exposed to anything \
                 else — an out-of-process client, a second frontend, an extension.",
        remedy: "add what you need to uze-application (a read model, or a method on \
                 the facade) and call that. If it is genuinely architecture rather \
                 than debt, move the file to `sanctioned` with the reason.",
        // Known blind spot: `src/lib.rs` re-exports `uze_core::*`, so a
        // reach written as `crate::UzeHome` resolves to the domain without
        // naming it here. That facade is itself budgeted above, and its own
        // doc calls it transitional — deleting it is what closes the hole,
        // which is the same work this rule exists to drive.
        sanctioned: &[
            (
                "src/shim.rs",
                "a separate binary entry point, not presentation: the runtime \
                 shim resolves a harness's real executable and must name the \
                 runtime contract to do it; it is the launch boundary, and reads \
                 the launch vocabulary from the terminal runtime, which owns the \
                 variables a launch stamps",
            ),
            (
                "src/bin/uze-harness-matrix.rs",
                "tooling, and a binary of its own — it reports on the domain \
                 rather than presenting it to a user",
            ),
        ],
        budget: &[],
    },
    Rule {
        name: "only the composition root's own consumers name the integrations crate",
        scope: "src",
        forbidden: "uze_integrations",
        reason: "vendor knowledge lives in uze-integrations, reachable through the \
                 registry. The runtime shim and the harness matrix consume that \
                 registry by design; presentation reaching for it directly is how a \
                 hard-coded vendor list starts.",
        remedy: "take the descriptor you need from uze-application, which already \
                 resolves the registry once.",
        sanctioned: &[
            (
                "src/shim.rs",
                "the runtime shim is named in AGENTS.md as a registry consumer: it \
                 resolves the real executable behind a shimmed harness name",
            ),
            (
                "src/bin/uze-harness-matrix.rs",
                "tooling, likewise named in AGENTS.md as a registry consumer",
            ),
        ],
        budget: &[],
    },
    Rule {
        name: "the agent identity variable has one owner: the terminal's launch vocabulary",
        scope: "crates/uze-core/src",
        forbidden: "UZE_AGENT",
        reason: "the name of the variable a launch stamps is transport, not domain: \
                 the terminal runtime owns the set of variables a launch carries and \
                 a pane never inherits, and the shim and the agent's own commands read \
                 the name from there. Core receives a verified claim and never learns \
                 how it travelled; a second spelling here is a second owner, and two \
                 owners of one name drift apart.",
        remedy: "take a `uze_workspace::conversation::Claim`. The reader that has the \
                 environment builds it from `uze_terminal::launch::AGENT_IDENTITY_VARIABLE`.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the workspace's domain never spells the agent identity variable either",
        scope: "crates/uze-workspace/src",
        forbidden: "UZE_AGENT",
        reason: "the claim moved here with the rest of the workspace's domain, and the \
                 rule moved with it: the terminal runtime owns the variable's name.",
        remedy: "take a `conversation::Claim`. The reader that has the environment \
                 builds it from `uze_terminal::launch::AGENT_IDENTITY_VARIABLE`.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the application never spells the agent identity variable either",
        scope: "crates/uze-application/src",
        forbidden: "UZE_AGENT",
        reason: "same owner, same reason: the application re-exports the claim's \
                 vocabulary and never the transport's.",
        remedy: "take a `Claim`; the client and the shim build it from the terminal's \
                 launch vocabulary.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "only the two declared owners spawn Git",
        scope: "crates",
        forbidden: "Command::new(\"git\")",
        reason: "how Git is spawned is a contract — the environment it inherits, and \
                 what a non-zero exit means. Two callers with two conventions is what \
                 `uze-git` replaced, and a repository write lock cannot be complete \
                 while a module spawns Git around it.",
        remedy: "use `uze_git::read` or `uze_git::write`. If you need the hardened \
                 profile for untrusted remote content, that belongs beside the \
                 acquisition one, not in a third place.",
        sanctioned: &[
            (
                "crates/uze-git/src/lib.rs",
                "the transport itself — this is the one place the spawn is defined",
            ),
            (
                "crates/uze-core/src/package/acquisition/git.rs",
                "a deliberately different contract, not a second convention: this clones \
             *untrusted remote* repositories, so it strips the environment \
             (`env_clear`, `GIT_CONFIG_NOSYSTEM`, hooks disabled, no credential \
             prompt) — the opposite of `uze-git`, which drives the operator's own \
             checkout and must let their configuration apply",
            ),
            (
                "crates/uze-testkit/src/forge.rs",
                "test infrastructure playing the *server*: it runs `git http-backend` \
             as CGI for a loopback forge, and `git upload-pack` behind its stand-in \
             `ssh`, which need the CGI environment and binary stdin and stdout \
             that neither client contract has, and it reaches no repository on \
             anyone's behalf",
            ),
        ],
        budget: &[],
    },
    Rule {
        name: "the workspace runs Git only through its slot guard",
        scope: "crates/uze-workspace/src",
        forbidden: "uze_git::read",
        reason: "every question the workspace asks of a checkout runs Git in it, and \
                 a slot's `.git` is its occupant's to rewrite: Git then runs what the \
                 repository it names configures, in a process outside any sandbox. \
                 The guard that refuses a slot no longer naming the project's \
                 repository is only complete while nothing calls around it.",
        remedy: "call `crate::git::read`, which checks the slot and then reads.",
        sanctioned: &[(
            "crates/uze-workspace/src/git.rs",
            "the guard itself, and the one place it hands the call on",
        )],
        budget: &[],
    },
    Rule {
        name: "the workspace writes with Git only through its slot guard",
        scope: "crates/uze-workspace/src",
        forbidden: "uze_git::write",
        reason: "a write in a slot runs the hooks of the repository its `.git` names; \
                 the guard is what keeps that the project's own.",
        remedy: "call the matching `crate::git::write*`.",
        sanctioned: &[(
            "crates/uze-workspace/src/git.rs",
            "the guard itself, and the one place it hands the call on",
        )],
        budget: &[],
    },
    Rule {
        name: "one module names a physical key",
        scope: "src",
        forbidden: "KeyCode",
        reason: "a keystroke reaches an action through the keymap, and the keymap \
                 is also what every surface asks for the key it prints. A second \
                 place that reads a key directly is a second place the printed \
                 help can be wrong about, and an action nobody can rebind — the \
                 exact pair of defects this vocabulary exists to end.",
        remedy: "resolve the keystroke into a `uze_keys::Action` and match on that. \
                 The adapter is `src/ui/keys.rs`; add to the vocabulary if the \
                 meaning is genuinely new.",
        sanctioned: &[
            (
                "src/ui/keys.rs",
                "the adapter itself: the one place crossterm's dialect meets \
                 the chord vocabulary, the way src/ui/theme.rs is the one \
                 place ratatui's meets the palette",
            ),
            (
                "src/ui/orchestrator/input.rs",
                "translating a keystroke into the bytes a pane's program \
                 expects. It binds nothing — the key has already been \
                 resolved, or found unclaimed, by the time it gets here",
            ),
        ],
        budget: &[],
    },
    Rule {
        name: "no surface writes a key down",
        scope: "src/ui",
        forbidden: "ctrl+",
        reason: "a printed key is only true if it came from the keymap. The list \
                 this replaced was typed by hand and had already fallen out of \
                 step with the dispatcher for nine of its bindings — and a \
                 rebound key would have made every one of them wrong.",
        remedy: "ask `uze_keys::active().chord_for(action, scopes)` and print what \
                 it answers. An action with no chord prints none.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "no surface draws its own arrow keys",
        scope: "src/ui",
        forbidden: "↑↓",
        reason: "same as writing a key down: the hint that says `↑↓ select` is a \
                 claim about the keymap, made by something that never asked it.",
        remedy: "the hint line is generated from the actions available in the \
                 current scopes; add the action rather than the arrow.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension knows no more about the keyboard than about the palette",
        scope: "crates/uze-extensions/src",
        forbidden: "crossterm",
        reason: "an extension answers a meaning, never a key — the same \
                 relationship it has with drawing, where it answers a View and \
                 never a colour. An extension that read keys would also have to \
                 know the keymap, and the host would have two keyboards to keep \
                 in agreement.",
        remedy: "take a `uze_extensions::view::Command`. The host translates from \
                 the keymap; widen that vocabulary if the surface can genuinely be \
                 asked something new.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension never touches UZE's own state",
        scope: "crates/uze-extensions/src",
        forbidden: "uze_application",
        reason: "an extension is code UZE runs in its own process (ADR: extension \
                 code is a distinct trust class from plugin bytes). Keeping it a \
                 pure function of what it is handed — no UzeHome, no Store, no \
                 receipts — is what makes it safe to render and what keeps a \
                 capability model tractable if extensions are ever authored \
                 elsewhere.",
        remedy: "the host resolves state and hands the extension the data it needs. \
                 A transport crate (speaking to a foreign binary) is not UZE state \
                 and is allowed.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension holds no machine access of its own",
        scope: "crates/uze-extensions/src",
        forbidden: "std::process",
        reason: "an extension is code UZE runs in its own process, and the only \
                 answer to \"what can it reach\" that survives someone else \
                 authoring one is: whatever it was handed. Spawning a process is \
                 the reach that makes a sandbox impossible later — a `&mut Frame` \
                 could not cross a process boundary, and neither can a fork().",
        remedy: "ask for it through `uze_extensions::Host`, which the workspace \
                 client implements in `src/ui/extension_host.rs`. Widen that trait \
                 if the capability is genuinely new.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension does not read the filesystem behind the host's back",
        scope: "crates/uze-extensions/src",
        forbidden: "std::fs",
        reason: "same argument as spawning: a capability the host did not grant is \
                 one it cannot withhold.",
        remedy: "`Host::read_file`. Test fixtures may write to their own scratch \
                 directory — that is test code, which this scan already excludes.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "a click resolves against the space the frame recorded",
        scope: "src/ui/orchestrator",
        forbidden: "last_size",
        reason: "`last_size` is the *pane's* geometry — the rect a tab's PTY is \
                 sized by, which is the frame less the sidebar and the tab strip. \
                 An extension surface is drawn over the whole frame, and one that \
                 places things in the room it is given (the code map's tiles, the \
                 architect's diagrams) resolves a click by laying itself out \
                 again. Handing it the pane's size to do that laid it out twice \
                 in two different spaces: everything right of the pane's width \
                 and below its height belonged to no tile at all, and everything \
                 else belonged to the wrong one.",
        remedy: "read `extension_view::Rendered::content_space`, which the frame \
                 records from the rect it actually drew in — the same rule \
                 `content_gutter` already follows. `last_size` stays the pane's, \
                 for sizing panes.",
        sanctioned: &[
            (
                "src/ui/orchestrator.rs",
                "where the pane's size is what is meant: it is kept in step with \
                 the layout and sizes the PTY on a resize",
            ),
            (
                "src/ui/orchestrator/session/agents.rs",
                "one use, and it is a pane's: the size a newly placed agent's \
                 PTY opens at. Nothing here may hand it to an extension — that \
                 is what this rule is about.",
            ),
            (
                "src/ui/orchestrator/tabs.rs",
                "a pane's too: the size a tab opened from the context menu, or the \
                 shell that replaces a closed one, opens its PTY at.",
            ),
        ],
        budget: &[],
    },
    Rule {
        name: "drawing the workspace reaches nothing",
        scope: "src/ui/orchestrator",
        forbidden: "WorkspaceHost",
        reason: "the render and input halves of the workspace client run on the \
                 thread that owns the frame. Holding the extension host there is \
                 what let a `git status` — several processes, unbounded on a large \
                 repository — run inside the `dirty` branch immediately before \
                 `terminal.draw`, which is a stalled UI by construction rather than \
                 by accident.",
        remedy: "read on a thread and answer through a channel, the way \
                 `spawn_git_read`/`spawn_task_evaluation` already do, and give the \
                 renderer the resolved data. If a view needs something a host \
                 resolves, resolve it where the read happens and store it — \
                 `GitView::display_root` is the worked example.",
        sanctioned: &[(
            "src/ui/orchestrator/reads.rs",
            "the reads the workspace client makes, each on a thread of its own \
                 — not presentation. `the_workspace_client_reaches_for_git_only_from_a_thread` \
                 holds every mention here inside a `thread::spawn`.",
        )],
        budget: &[],
    },
    Rule {
        name: "drawing the workspace reaches nothing, by any name",
        scope: "src/ui/orchestrator",
        forbidden: "tui_application",
        reason: "the rule above names one way in and the client had another: \
                 `tui_application` builds the same facade the extension host \
                 reaches through, and two arms of the preserved-work list used it \
                 to run `finish_task` and `discard_task` — a `git worktree remove`, \
                 a `git branch -D` and a recursive directory removal — on the \
                 thread that owns the frame. Both guards passed, because both \
                 keyed on the host's name rather than on reaching the domain at \
                 all.",
        remedy: "run it on a thread and answer through a channel, the way \
                 `spawn_task_mutation`/`spawn_delivery` do, reserving the key the \
                 answer releases. The file the reads are *driven* from \
                 (`orchestrator.rs`) is where an application is legitimately \
                 built, inside a `thread::spawn`.",
        sanctioned: &[(
            "src/ui/orchestrator/reads.rs",
            "the reads the workspace client makes, each on a thread of its own \
                 — not presentation. `the_workspace_client_reaches_for_git_only_from_a_thread` \
                 holds every mention here inside a `thread::spawn`.",
        )],
        budget: &[],
    },
    Rule {
        name: "the extension contract does no I/O",
        scope: "crates/uze-contract/src",
        forbidden: "std::fs",
        reason: "uze-contract is the one UZE crate uze-extensions may depend on \
                 (ADR-041, amended), and it is allowed there because it is plain \
                 data: an extension handed a type from it is handed nothing that \
                 reaches the machine.",
        remedy: "keep reading files in uze-core (the decoder) or in the host, and \
                 pass what was read into the contract's types.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the extension contract spawns nothing",
        scope: "crates/uze-contract/src",
        forbidden: "std::process",
        reason: "same argument: the contract is data, and a type that can spawn \
                 would carry a capability into every extension that holds one.",
        remedy: "run programs where the plan puts them (the runner in uze-core, \
                 under confinement), never in the contract.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the extension contract names no other UZE crate",
        scope: "crates/uze-contract/src",
        forbidden: "uze_core",
        reason: "uze-core depends on the contract to read manifests; the contract \
                 naming it back would be a cycle, and would hand the domain to \
                 every extension through the one door ADR-041 opened.",
        remedy: "define the type in the contract and have uze-core use it.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the extension contract draws nothing",
        scope: "crates/uze-contract/src",
        forbidden: "ratatui",
        reason: "the contract says what a view is; drawing it is the workspace \
                 client's, and a rendering library here would put geometry back \
                 on the extension's side of the boundary.",
        remedy: "describe it as data; `src/ui/extension_view` draws it.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "the workspace client never parses an extension's KDL",
        scope: "src/ui",
        forbidden: "kdl::",
        reason: "a third-party document is parsed only by uze-core, behind a size \
                 cap, a nesting pre-scan and a timed worker (D22), because the \
                 parser recurses without a limit; the client draws compiled views.",
        remedy: "ask uze-application for the compiled extension.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension never parses KDL",
        scope: "crates/uze-extensions/src",
        forbidden: "kdl::",
        reason: "the engine binds compiled views; parsing is uze-core's, behind \
                 the bounds that make a hostile document safe to read.",
        remedy: "take a `uze_contract::CompiledView`.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "an extension never names the domain crate",
        scope: "crates/uze-extensions/src",
        forbidden: "uze_core",
        reason: "same trust argument as above, and the same layering one: an \
                 extension that knows the domain cannot be rendered by anything but \
                 this binary.",
        remedy: "take it as data through the extension's own input, or reach for the \
                 Git transport crate, which carries no domain.",
        sanctioned: &[],
        budget: &[],
    },
    Rule {
        name: "only a theme adapter names a colour value",
        scope: "src",
        // The construction, not the name: a pane's own `TerminalColor::Rgb`
        // is a *pattern* being read, and matching on what content already
        // carries is not the same act as writing a colour down.
        forbidden: "Color::Rgb(",
        reason: "appearance is data. A colour written at the point of drawing is a \
                 colour nobody can theme, and the four hand-kept copies of one \
                 palette this replaced are what happens next: a value changed in \
                 one of them is silently wrong in the others.",
        remedy: "name what the thing *is* — `theme::fg(Token::TextMuted)`, \
                 `theme::bg(Token::SurfaceSelected)` — and let \
                 `uze_theme` resolve it. A colour that genuinely came from \
                 content rather than from the design system (a pane's own \
                 output, syntax highlighting an extension ships) goes through \
                 `theme::content`.",
        sanctioned: &[
            (
                "src/ui/theme.rs",
                "an adapter: the one place a token becomes a ratatui colour, \
                 for everything the TUI draws",
            ),
            (
                "src/progress.rs",
                "the CLI's adapter, for the same reason and to the same \
                 tokens — anstyle instead of ratatui. Two adapters, one \
                 vocabulary, which is what keeps `uze status` and the \
                 workspace client from drifting",
            ),
        ],
        budget: &[],
    },
];

/// Every reach for the extension host in the workspace client sits inside
/// a `thread::spawn`.
///
/// The rule above keeps the host out of the render and input halves
/// entirely. This one covers the file those halves are driven from, where
/// the host legitimately appears — but only ever as the thing a
/// background read hands to the extension. A `git status` on an ordinary
/// repository outlasts several frames, so where it runs is not a style
/// question: it is the difference between a client that keeps drawing and
/// one that stops.
///
/// Structural rather than exact: the check is that no mention of the host
/// is reachable without passing a `thread::spawn` first, which is what a
/// reviewer would look for.
#[test]
fn the_workspace_client_reaches_for_git_only_from_a_thread() {
    let mut escaped = Vec::new();
    for file in ["src/ui/orchestrator.rs", "src/ui/orchestrator/reads.rs"] {
        escaped.extend(mentions_outside_a_thread(file));
    }
    assert!(
        escaped.is_empty(),
        "\n\nthe extension host is reached outside a background thread:\n\n{}\n\n\
         Every Git read this client makes belongs on a thread of its own, answered \
         through a channel — see `spawn_git_read` and `WorkspaceModel::absorb_git_read`. \
         Reading inline is what made a keystroke wait on `git status`.\n",
        escaped.join("\n")
    );
}

/// Every line of `file` naming the host that no `thread::spawn` encloses.
fn mentions_outside_a_thread(file: &str) -> Vec<String> {
    let path = repository_root().join(file);
    let source = fs::read_to_string(&path).expect("the workspace client");
    let source = strip_test_modules(&source);
    let mut depth: i32 = 0;
    let mut spawn_depth: Option<i32> = None;
    let mut escaped = Vec::new();
    for (number, line) in source.lines().enumerate() {
        let code = line.trim_start();
        let is_comment = code.starts_with("//");
        if !is_comment && code.contains("thread::spawn") && spawn_depth.is_none() {
            spawn_depth = Some(depth);
        }
        if !is_comment
            && line.contains("WorkspaceHost")
            && !line.contains("use crate::ui::extension_host")
            && spawn_depth.is_none()
        {
            escaped.push(format!("  {file}:{}: {}", number + 1, code));
        }
        depth += (line.matches('{').count() as i32) - (line.matches('}').count() as i32);
        if let Some(opened) = spawn_depth
            && depth <= opened
        {
            spawn_depth = None;
        }
    }
    escaped
}

/// No chrome glyph is written where it is drawn.
///
/// The companion to the colour rule, and the same argument: a mark typed
/// into a render function is a mark nobody can change, and it is what made a
/// terminal without a Nerd Font — or an operator who simply wants ASCII —
/// something UZE had no answer for. Every one of these is a
/// `uze_theme::Symbol` now, resolved through `src/ui/theme.rs`. An
/// extension is held to the same rule: it names a kind (`RowIcon`,
/// `RowMark`) and the host draws the glyph.
///
/// Deliberately not the whole set of non-ASCII characters. Arrows, the
/// middot and the ellipsis appear in hint lines as *notation* — "↑↓ select"
/// reads as itself in the source and is translated to the active theme's
/// glyphs by `hint_spans` — so what this scans for is the marks, which have
/// no such reading.
#[test]
fn no_chrome_glyph_is_written_where_it_is_drawn() {
    const MARKS: &[char] = &[
        '\u{2726}', // ✦ sparkle
        '\u{25cf}', // ● filled dot
        '\u{25cb}', // ○ hollow dot
        '\u{25c9}', // ◉ target
        '\u{2713}', // ✓ check
        '\u{2715}', // ✕ close
        '\u{221a}', // √ native
        '\u{2248}', // ≈ adapted
        '\u{26a0}', // ⚠ warning
        '\u{258d}', // ▍ thick bar
        '\u{258e}', // ▎ medium bar
        '\u{258f}', // ▏ thin bar
        '\u{251c}', // ├ tree branch
        '\u{2514}', // └ tree last
        '\u{2500}', // ─ divider
        '\u{2502}', // │ column divider
        '\u{25b8}', // ▸ collapsed
        '\u{25be}', // ▾ expanded
        '\u{276f}', // ❯ prompt
        '\u{203a}', // › chevron
        '\u{2261}', // ≡ menu
        '\u{21c4}', // ⇄ swap
        '\u{21e1}', // ⇡ ahead
        '\u{21e3}', // ⇣ behind
        '\u{2197}', // ↗ external
        '\u{2192}', // → toward
        '\u{00d7}', // × close
    ];

    /// Where a glyph legitimately becomes a string, and why.
    const SANCTIONED: &[(&str, &str)] = &[
        (
            "src/ui/theme.rs",
            "the adapter: the one place a symbol resolves to its glyph",
        ),
        (
            "crates/uze-extensions/src/shared/markdown.rs",
            "a rendered document's own typography — a rule and a quote bar \
             are the document's structure drawn as text, content rather \
             than chrome, the way syntax colour is",
        ),
        (
            "crates/uze-extensions/src/shared/canvas.rs",
            "a diagram's own lines — the boxes and edges *are* the content, \
             the way a rendered document's rule is, and the one file that \
             writes them also carries the ASCII set they fall back to",
        ),
    ];

    let root = repository_root();
    let sources = production_sources(&root.join("src/ui"))
        .into_iter()
        .chain(production_sources(&root.join("crates/uze-extensions/src")));
    let mut written = Vec::new();
    for (path, contents) in sources {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if SANCTIONED.iter().any(|(file, _)| relative == *file) {
            continue;
        }
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for mark in MARKS {
                // Spelled as an escape it is the same glyph, and the form
                // a scan for the character itself would never see.
                let escaped = format!("\\u{{{:x}}}", *mark as u32);
                if code.contains(*mark) || code.to_lowercase().contains(&escaped) {
                    written.push(format!("  {relative}:{}: {mark}", number + 1));
                }
            }
        }
    }

    assert!(
        written.is_empty(),
        "\n\nchrome glyphs written inline:\n\n{}\n\n\
         Name the meaning instead — `theme::glyph(Symbol::MarkOfficial)` — and \
         let the active theme decide what it looks like. Add a `Symbol` if none \
         of the existing ones says what this mark means. A column laid out \
         from the glyph needs `theme::width(..)` too: a theme may have \
         replaced it with a wider one.\n",
        written.join("\n")
    );
}

/// Chrome is assembled from the widget vocabulary, never from ratatui's
/// primitives directly.
///
/// `theme` settled what a drawn thing may *look* like; this settles what
/// it may be *made of*. Before `src/ui/widget/` existed, twenty-seven
/// blocks were built by hand across nine files, and they had drifted in
/// every way a hand-built thing can: one full-bordered surface wore
/// `BorderFaint` where the other eight wore `BorderDefault`, one grounded
/// itself with `theme::on` where the rest used `theme::bg`, the same
/// accent-bold title was spelled out three times, and five different
/// paddings stood in for the `POPUP_H_PAD`/`POPUP_V_PAD` pair that was
/// already named in `ui.rs`.
///
/// None of that was a decision. It is what happens when the shared
/// primitive exists — `modal_block` did, and was consistent inside the one
/// file that held it — but nothing obliges a new screen to reach for it.
/// This test is the obligation.
#[test]
fn chrome_is_built_from_the_widget_vocabulary() {
    /// Where a ratatui primitive legitimately appears, and why.
    const SANCTIONED: &[(&str, &str)] = &[(
        "src/ui/widget",
        "the vocabulary itself: the one place a surface, a rule or a \
         button becomes a ratatui widget",
    )];

    let root = repository_root();
    let mut raw = Vec::new();
    for (path, contents) in production_sources(&root.join("src/ui")) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if SANCTIONED
            .iter()
            .any(|(scope, _)| relative.starts_with(*scope))
        {
            continue;
        }
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains("Block::default()") || code.contains("Block::bordered()") {
                raw.push(format!("  {relative}:{}", number + 1));
            }
        }
    }

    assert!(
        raw.is_empty(),
        "\n\nchrome built from ratatui directly:\n\n{}\n\n\
         Name what it is instead — `Surface::floating()`, `Surface::card()`, \
         `Rule::new(Edge::Right)`, `widget::fill(..)` — and let the widget \
         decide its hairline, its ground and its inset. Add a constructor to \
         `src/ui/widget/` if none of the existing ones says what yours \
         means; never rebuild one at the call site, which is exactly how \
         the twenty-seven drifted.\n",
        raw.join("\n")
    );
}

/// Every input a person sets a value with is a component of
/// `widget::form`: a stepper, a choice side by side, a box, a combo, a
/// list's check mark. Their glyphs are named nowhere else in the client,
/// so a screen cannot grow a control of its own beside the form's.
#[test]
fn form_inputs_are_drawn_from_the_form_components() {
    /// The glyphs only a form's input wears.
    const INPUT_GLYPHS: &[&str] = &[
        "Symbol::StepIncrease",
        "Symbol::StepDecrease",
        "Symbol::MarkToggleOn",
        "Symbol::MarkToggleOff",
    ];
    /// Where they legitimately appear, and why.
    const SANCTIONED: &[(&str, &str)] = &[
        ("src/ui/widget/form.rs", "the form components themselves"),
        ("src/ui/theme.rs", "where every glyph is resolved"),
    ];

    let root = repository_root();
    let mut drawn = Vec::new();
    for (path, contents) in production_sources(&root.join("src/ui")) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if SANCTIONED.iter().any(|(scope, _)| relative == *scope) {
            continue;
        }
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if INPUT_GLYPHS.iter().any(|glyph| code.contains(glyph)) {
                drawn.push(format!("  {relative}:{}", number + 1));
            }
        }
    }

    assert!(
        drawn.is_empty(),
        "\n\nan input drawn outside the form components:\n\n{}\n\n\
         Build it from `widget::form` — `form::key` with a `form::Control`, \
         `form::check` for a list of choices — and add a `Control` there if \
         none of them is the input you need. A control drawn at its call \
         site is how the settings form, the preferences and three lists of \
         choices came to wear four looks.\n",
        drawn.join("\n")
    );
}

/// Every frame the client draws reaches the terminal through
/// `TerminalSession::draw`, which takes out of it the controls ratatui lets
/// through (a bidi override a plugin's name carries). A second ratatui
/// `Terminal` would be a second way to the screen that skips that pass, so
/// only `src/ui.rs` constructs one; tests draw on a `TestBackend`, which
/// reaches no terminal.
#[test]
fn every_frame_reaches_the_terminal_through_one_session() {
    let root = repository_root();
    let mut constructed = Vec::new();
    for (path, contents) in production_sources(&root.join("src")) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if relative == "src/ui.rs" {
            continue;
        }
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if (code.contains("Terminal::new(") || code.contains("Terminal::with_options("))
                && !code.contains("TestBackend")
            {
                constructed.push(format!("  {relative}:{}", number + 1));
            }
        }
    }
    assert!(
        constructed.is_empty(),
        "\n\na ratatui Terminal constructed outside `src/ui.rs`:\n\n{}\n\n\
         Draw through `TerminalSession::draw`, which settles the controls a \
         frame still carries before it reaches the terminal.\n",
        constructed.join("\n")
    );
}

/// OSC 8 is written in one place, from a judged address: a sequence put in a
/// cell anywhere else would be one no rule of `src/ui/hyperlink.rs` holds.
#[test]
fn one_module_writes_the_terminals_link() {
    let root = repository_root();
    let mut writers = Vec::new();
    for scope in ["src", "crates"] {
        let mut files = Vec::new();
        collect_rust_files(&root.join(scope), &mut files);
        for file in files {
            let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
            let relative = file
                .strip_prefix(&root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            if source.contains("]8;") && !relative.ends_with("tests.rs") {
                writers.push(relative);
            }
        }
    }
    assert_eq!(writers, ["src/ui/hyperlink.rs"]);
}

/// A path that climbs two modules names its target by where the caller
/// sits, not by what it is.
///
/// `super::super::model::Route` reads differently from every file that
/// reaches the same item, and moves with the caller: a module nested one
/// level deeper, or a test lifted into a module of its own, silently names
/// something else or nothing. `crate::ui::model::Route` is the same item
/// from anywhere. One `super` stays: a child naming its own parent is the
/// relation a reader expects.
#[test]
fn no_path_climbs_two_modules() {
    let root = repository_root();
    let mut files = Vec::new();
    for scope in ["src", "crates", "tests"] {
        collect_rust_files(&root.join(scope), &mut files);
    }
    // Spelled in two halves so this file does not match itself.
    let needle = ["super", "super"].join("::");
    let mut climbing = Vec::new();
    for path in files {
        let Ok(contents) = fs::read_to_string(&path) else {
            continue;
        };
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains(&needle) {
                climbing.push(format!("  {relative}:{}", number + 1));
            }
        }
    }
    assert!(
        climbing.is_empty(),
        "\n\npaths climbing two modules:\n\n{}\n\n\
         Name the item from the crate root (`crate::ui::model::Route`), or \
         import it once at the top of the module.\n",
        climbing.join("\n")
    );
}

/// A widget knows neither client's model, and reaches nothing outside the
/// frame it draws into.
///
/// The other half of the vocabulary's bargain. `chrome_is_built_from_the_
/// widget_vocabulary` stops a screen building its own chrome; this stops
/// the vocabulary growing into a screen. A widget that named `TuiModel`
/// could not be drawn by the workspace client and vice versa, and the one
/// that had to be un-coupled by hand — `screen_header`, which took a
/// `model::Route` — was un-coupled only because somebody happened to look.
///
/// Reaching the filesystem, the environment or a process is the same
/// mistake one layer down: a widget is handed everything it draws, the way
/// `uze_extensions` is handed everything through its `Host`.
#[test]
fn a_widget_knows_no_model_and_reaches_nothing() {
    /// What a widget may not name, and why it matters.
    const FORBIDDEN: &[(&str, &str)] = &[
        ("TuiModel", "the management client's model"),
        ("WorkspaceModel", "the workspace client's model"),
        ("crate::ui::model", "either client's model module"),
        ("std::process", "a process"),
        ("std::fs", "the filesystem"),
        ("std::env", "the environment"),
        ("Command::new", "a process"),
    ];

    let root = repository_root();
    let mut reached = Vec::new();
    for (path, contents) in production_sources(&root.join("src/ui/widget")) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for (number, line) in contents.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for (needle, what) in FORBIDDEN {
                if code.contains(needle) {
                    reached.push(format!("  {relative}:{}: {needle} — {what}", number + 1));
                }
            }
        }
    }

    assert!(
        reached.is_empty(),
        "\n\nwidgets reaching past the frame they draw into:\n\n{}\n\n\
         A widget is handed what it draws. Take the words rather than the \
         model — `screen_header` takes a title and a subtitle, not a \
         `Route` — and let the caller, which is the only thing that knows \
         which client it is, do the asking.\n",
        reached.join("\n")
    );
}

/// Every `.rs` file a crate carries is a file that crate compiles.
///
/// `crates/uze-extensions/src/git.rs` was 2547 lines the compiler never
/// saw: the predecessor of the code surface, left behind by a rename that
/// removed its `mod` declaration. Clippy never linted it, its nine tests
/// never ran, and two doc comments still pointed readers at it — while the
/// architecture scans above walked it as production source, so its rules
/// were being enforced against a file that did not exist as far as the
/// binary was concerned. Dead code that *looks* live is worse than dead
/// code, because it is read and believed.
#[test]
fn every_source_file_a_crate_carries_is_one_it_compiles() {
    let root = repository_root();
    let mut crates: Vec<PathBuf> = vec![root.join("src")];
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        crates.extend(
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path().join("src"))
                .filter(|source| source.is_dir()),
        );
    }

    let mut orphans = Vec::new();
    for source in crates {
        let mut files = Vec::new();
        collect_rust_files(&source, &mut files);
        files.sort();
        // `#[path]` names a file the layout rules would not find. None is
        // used today; if one appears, this check has to learn about it
        // rather than quietly pass.
        let declared: String = files
            .iter()
            .filter_map(|path| fs::read_to_string(path).ok())
            .collect();
        assert!(
            !declared.contains("#[path"),
            "{} uses `#[path]`; teach this check to resolve it",
            source.display()
        );

        for path in &files {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            // The three roots, and the standalone binaries beside them,
            // are entry points rather than modules of anything.
            if matches!(&*stem, "lib" | "main" | "mod")
                || path.parent().is_some_and(|parent| parent.ends_with("bin"))
            {
                continue;
            }
            // Only a declaration at the top level of a file compiles a
            // sibling: `mod x;` nested inside an inline `mod tests { .. }`
            // names `tests/x.rs`, which is a different file entirely.
            let declaration = format!("mod {stem};");
            let inline = format!("mod {stem} {{");
            if !declared.lines().any(|line| {
                !line.starts_with([' ', '\t'])
                    && (line.trim_end().ends_with(&declaration) || line.contains(&inline))
            }) {
                orphans.push(format!(
                    "  {}",
                    path.strip_prefix(&root)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/")
                ));
            }
        }
    }

    assert!(
        orphans.is_empty(),
        "\n\nnothing declares these as modules, so nothing compiles them:\n\n{}\n\n\
         Either declare the module, or delete the file. A source file the \
         compiler never sees is still read — and believed — by everyone \
         grepping the crate.\n",
        orphans.join("\n")
    );
}

/// The package manager's half of `uze-application`, and the parts both
/// halves share. `uze-core` cannot name `uze-workspace` because its
/// manifest does not depend on it; `uze-application` depends on both, so
/// the same rule is held here, by file. `services/` and the workspace's own
/// read models (`overview.rs`'s machine snapshot, which carries the
/// workspace's prompt history) are the other half and are not listed.
const PACKAGE_MANAGER_APPLICATION: &[&str] = &[
    "crates/uze-application/src/application/lifecycle",
    "crates/uze-application/src/application/lifecycle.rs",
    "crates/uze-application/src/application/project_environment.rs",
    "crates/uze-application/src/application/context.rs",
    "crates/uze-application/src/application/earlier/regions.rs",
    "crates/uze-application/src/application/marketplace.rs",
    "crates/uze-application/src/application/marketplace_catalogue.rs",
    "crates/uze-application/src/application/authoring.rs",
    "crates/uze-application/src/application/freshness.rs",
    "crates/uze-application/src/application/offers.rs",
    "crates/uze-application/src/application/agent_context.rs",
    "crates/uze-application/src/application/doctor.rs",
    "crates/uze-application/src/application/read_models.rs",
];

/// The machine Overview reads every harness's files and spawns a
/// harness's own statistics command: that cost is paid only by the
/// workspace, on its own thread — the Overview's worker when it is asked,
/// and the workspace's background sync — never by a CLI command, the
/// runtime shim or a launch. The application is the one place it is
/// defined.
#[test]
fn only_the_workspace_collects_what_the_harnesses_carry() {
    let root = repository_root();
    let allowed = [
        "crates/uze-application/src/application/machine_overview.rs",
        "src/ui/worker.rs",
        "src/ui/orchestrator/reads.rs",
    ];
    let mut failures = Vec::new();
    // The integrations answer the two questions; everything that could ask
    // them is here.
    for scope in [
        "src",
        "crates/uze-core",
        "crates/uze-application",
        "crates/uze-workspace",
    ] {
        for (file, contents) in production_sources(&root.join(scope)) {
            let relative = file.strip_prefix(&root).unwrap_or(&file).to_path_buf();
            let relative = relative.to_string_lossy().replace('\\', "/");
            let calls = occurrences(&contents, "collect_machine_overview(")
                + occurrences(&contents, ".machine_inventory(")
                + occurrences(&contents, ".session_counts(");
            if calls > 0 && !allowed.contains(&relative.as_str()) {
                failures.push(format!("  {relative} collects ({calls} call(s))"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "the machine inventory is collected outside the workspace. Ask for it through \
         `Intent::CollectMachineOverview` or the workspace's background sync:\n{}",
        failures.join("\n")
    );
}

/// The package manager never depends on the workspace. In `uze-core` the
/// crate graph says so; in `uze-application`, which orchestrates both, this
/// does: a package-manager or shared file that names the workspace crate
/// is a package command that could fail, change or wait over the
/// workspace, which is what a person who only installs plugins must never
/// meet.
#[test]
fn the_package_manager_never_names_the_workspace() {
    let root = repository_root();
    let mut failures = Vec::new();
    for listed in PACKAGE_MANAGER_APPLICATION {
        let path = root.join(listed);
        assert!(path.exists(), "{listed} is listed but does not exist");
        let sources = if path.is_dir() {
            production_sources(&path)
        } else {
            let contents = fs::read_to_string(&path).unwrap_or_default();
            vec![(path.clone(), strip_test_modules(&contents))]
        };
        for (file, contents) in sources {
            let found = occurrences(&contents, "uze_workspace");
            if found > 0 {
                failures.push(format!(
                    "  {} names `uze_workspace` {found} time(s)",
                    file.strip_prefix(&root).unwrap_or(&file).display()
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "the package manager's half of uze-application reaches into the workspace. Move \
         the workspace's part into `services/` and have the workspace call the package \
         manager, never the reverse:\n{}",
        failures.join("\n")
    );
}

/// The package manager tells an extension from a plugin by the list its
/// marketplace names it in, asks `capability` whether its name is one an
/// extension may have, and knows nothing else of one: what it declares,
/// reaches or keeps is the workspace's to read.
#[test]
fn the_package_manager_names_no_extension_type() {
    let root = repository_root();
    let mut failures = Vec::new();
    for half in [
        "crates/uze-core/src/package",
        "crates/uze-core/src/delivery",
        "crates/uze-core/src/project",
        "crates/uze-application/src/application/lifecycle",
    ] {
        for (file, contents) in production_sources(&root.join(half)) {
            for named in ["capability::extension", "uze_contract", "extensions::"] {
                if occurrences(&contents, named) > 0 {
                    failures.push(format!(
                        "  {} names `{named}`",
                        file.strip_prefix(&root).unwrap_or(&file).display()
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "the package manager reads extensions:\n{}",
        failures.join("\n")
    );
}

#[test]
fn architecture_rules_hold() {
    let root = repository_root();
    let mut failures = Vec::new();

    for rule in RULES {
        let scope = root.join(rule.scope);
        assert!(
            scope.is_dir(),
            "rule `{}` scans {}, which does not exist",
            rule.name,
            scope.display()
        );
        let sources = production_sources(&scope);
        assert!(
            !sources.is_empty(),
            "rule `{}` found no production source under {}",
            rule.name,
            scope.display()
        );

        let mut seen: Vec<&str> = Vec::new();
        for (path, contents) in &sources {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            if rule
                .sanctioned
                .iter()
                .any(|(allowed, _)| *allowed == relative)
            {
                continue;
            }

            let found = occurrences(contents, rule.forbidden);
            let budget = rule
                .budget
                .iter()
                .find(|(file, _)| *file == relative)
                .map(|(_, count)| *count)
                .unwrap_or(0);

            if found > 0 {
                seen.push(
                    rule.budget
                        .iter()
                        .find(|(file, _)| *file == relative)
                        .map(|(file, _)| *file)
                        .unwrap_or_default(),
                );
            }

            if found > budget {
                failures.push(describe(
                    rule,
                    &relative,
                    &format!(
                        "names `{}` {found} time(s); the budget for this file is {budget}",
                        rule.forbidden
                    ),
                ));
            } else if found < budget {
                failures.push(describe(
                    rule,
                    &relative,
                    &format!(
                        "names `{}` {found} time(s), below its budget of {budget} — lower \
                         the budget to {found}. The number only ever goes down, so that \
                         progress shows up in the diff",
                        rule.forbidden
                    ),
                ));
            }
        }

        for (file, _) in rule.budget {
            if !seen.contains(file) {
                failures.push(describe(
                    rule,
                    file,
                    "carries a budget but no longer violates the rule (or no longer \
                     exists) — delete its budget entry",
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "\n\n{}\n",
        failures.join("\n\n----------------------------------------\n\n")
    );
}

fn describe(rule: &Rule, file: &str, problem: &str) -> String {
    format!(
        "architecture rule violated: {}\n\n  {file} {problem}.\n\n  Why: {}\n\n  Fix: {}",
        rule.name, rule.reason, rule.remedy
    )
}

/// Occurrences of `needle` outside line comments. Test modules are already
/// gone by the time this runs (see [`production_sources`]).
fn occurrences(contents: &str, needle: &str) -> usize {
    contents
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .map(|line| line.matches(needle).count())
        .sum()
}

/// Every `.rs` file under `scope` that is compiled into a release build,
/// with inline `#[cfg(test)] mod … { … }` blocks removed.
///
/// A fixture legitimately builds domain values; forcing it through the
/// facade would be worse code rather than better architecture. So a file
/// some other file declares under `#[cfg(test)]` is skipped outright, and
/// inline test modules are stripped from the ones that remain.
pub(crate) fn production_sources(scope: &std::path::Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    collect_rust_files(scope, &mut files);
    files.sort();

    let test_only: Vec<PathBuf> = files
        .iter()
        .flat_map(|path| test_module_declarations(path))
        .collect();

    files
        .into_iter()
        .filter(|path| !test_only.contains(path))
        .map(|path| {
            let contents = fs::read_to_string(&path).unwrap_or_default();
            (path, strip_test_modules(&contents))
        })
        .collect()
}

/// The files `path` declares as `#[cfg(test)] mod <name>;` — resolved
/// against both module layouts (`foo/bar.rs` beside `foo.rs`, and
/// `bar.rs` beside `mod.rs`).
fn test_module_declarations(path: &std::path::Path) -> Vec<PathBuf> {
    let Ok(contents) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = contents.lines().collect();
    let mut declared = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !is_test_gate(line) {
            continue;
        }
        let Some(next) = lines.get(index + 1) else {
            continue;
        };
        let trimmed = next.trim();
        let Some(name) = trimmed
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(';'))
        else {
            continue;
        };
        let Some(directory) = path.parent() else {
            continue;
        };
        let file = format!("{}.rs", name.trim());
        declared.push(directory.join(&file));
        if let Some(stem) = path.file_stem() {
            declared.push(directory.join(stem).join(&file));
        }
    }
    declared
}

/// `#[cfg(test)]`, or a `cfg` that compiles what follows only under test
/// (`all(test, unix)`).
fn is_test_gate(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("#[cfg(") && contains_word(line, "test") && !line.contains("not(test")
}

fn contains_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        boundary(before) && boundary(after)
    })
}

/// Whether `code` (a line with its comment cut off) is an attribute or a
/// `cfg!` that names a platform.
fn names_a_platform(code: &str) -> bool {
    let trimmed = code.trim_start();
    let gate = trimmed.starts_with("#[") || trimmed.starts_with("#![") || code.contains("cfg!(");
    gate && code.contains("cfg")
        && [
            "unix",
            "windows",
            "target_os",
            "target_family",
            "target_env",
            "target_arch",
        ]
        .iter()
        .any(|platform| contains_word(code, platform))
}

/// Whether `code` reads the build target at run time, where an attribute
/// would have been caught: a branch written as `consts::OS == "windows"` is
/// the same fork as a `cfg`. `uze_platform::target` is where a table that
/// picks an archive or a package reads it, as data.
fn reads_the_build_target(code: &str) -> bool {
    [
        "consts::OS",
        "consts::ARCH",
        "consts::FAMILY",
        "EXE_SUFFIX",
        "EXE_EXTENSION",
    ]
    .iter()
    .any(|constant| code.contains(constant))
}

/// Production code outside `uze-platform` names no platform: a crate that
/// needs to decide something per platform is missing a concept there, and
/// a `cfg` written where the decision is needed is how one platform's
/// behaviour grows a fork the other never sees (D3).
#[test]
fn only_uze_platform_names_a_platform() {
    let root = repository_root();
    let mut found = Vec::new();
    for scope in ["src", "crates"] {
        for (path, contents) in production_sources(&root.join(scope)) {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if relative.starts_with("crates/uze-platform/") || relative.contains("/tests/") {
                continue;
            }
            for line in contents.lines() {
                let code = line.split("//").next().unwrap_or_default();
                if (names_a_platform(code) || reads_the_build_target(code)) && !is_test_gate(line) {
                    found.push(format!("  {relative}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "\n\nplatform named outside uze-platform:\n\n{}\n\n\
         Add the concept to uze-platform (a value when the decision is data, a \
         function when it is behaviour) and call it from here.\n",
        found.join("\n")
    );
}

/// The portable shell is reached through `machine::portable_shell` alone:
/// it is a pinned 0.x crate, so a version bump touches one file, and the
/// tokio runtime it needs is the only one UZE builds, inside the
/// `uze shell -c` child rather than in a process that draws or serves.
#[test]
fn the_portable_shell_is_reached_through_one_module() {
    let root = repository_root();
    let mut found = Vec::new();
    for scope in ["src", "crates"] {
        for (path, contents) in production_sources(&root.join(scope)) {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if relative == "crates/uze-core/src/machine/portable_shell.rs" {
                continue;
            }
            for line in contents.lines() {
                let code = line.split("//").next().unwrap_or_default();
                if [
                    "deno_task_shell",
                    "runtime::Builder",
                    "tokio::main",
                    "LocalSet",
                ]
                .iter()
                .any(|name| code.contains(name))
                {
                    found.push(format!("  {relative}: {}", line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "\n\nthe portable shell or a tokio runtime outside machine::portable_shell:\n\n{}\n\n\
         Reach the shell through uze_core::portable_shell (uze_application::portable_shell \
         from src/).\n",
        found.join("\n")
    );
}

/// Whether the gate at `index` says why it is one: a comment beside it, or
/// one in the comments and attributes right above it (its doc comment
/// included), that names the platform or what only it has.
fn explains_its_platform(lines: &[&str], index: usize) -> bool {
    const NAMED: [&str; 5] = ["Unix", "Windows", "Linux", "macOS", "POSIX"];
    let names = |text: &str| NAMED.iter().any(|platform| text.contains(platform));
    if lines[index]
        .split_once("//")
        .is_some_and(|(_, comment)| names(comment))
    {
        return true;
    }
    lines[..index]
        .iter()
        .rev()
        .map(|line| line.trim())
        .take_while(|line| line.starts_with("//") || line.starts_with("#["))
        .any(|line| line.starts_with("//") && names(line))
}

/// A test gated to a platform says why, in the comments right above the
/// gate or beside it, naming the platform or what only it has: some
/// behaviour exists on one platform only (a mode bit, a symlink without
/// privilege, a FIFO), and a gate that does not say so cannot be told from
/// a test that was only ever written for one machine.
#[test]
fn a_test_gated_to_a_platform_says_why() {
    let root = repository_root();
    let mut files = Vec::new();
    for scope in ["src", "crates", "tests"] {
        collect_rust_files(&root.join(scope), &mut files);
    }
    let mut over = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.starts_with("crates/uze-platform/src/") {
            continue;
        }
        let contents = fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<&str> = contents.lines().collect();
        let unexplained = lines
            .iter()
            .enumerate()
            .filter(|(index, line)| {
                let code = line.split("//").next().unwrap_or_default();
                names_a_platform(code) && !explains_its_platform(&lines, *index)
            })
            .count();
        if unexplained > 0 {
            over.push(format!("  {relative}: {unexplained} without a reason"));
        }
    }
    assert!(
        over.is_empty(),
        "\n\ntests gated to a platform without saying why:\n\n{}\n\n\
         Say why in a comment above the gate, naming the platform or what only \
         it has, or let the test run on every platform through uze-platform's \
         concepts.\n",
        over.join("\n")
    );
}

pub(crate) fn strip_test_modules(contents: &str) -> String {
    let mut out = Vec::new();
    let mut lines = contents.lines().peekable();
    while let Some(line) = lines.next() {
        if is_test_gate(line)
            && let Some(next) = lines.peek()
            && next.trim_start().starts_with("mod ")
            && next.contains('{')
        {
            let opener = lines.next().unwrap_or_default();
            let mut depth = opener.matches('{').count() as i32 - opener.matches('}').count() as i32;
            while depth > 0
                && let Some(body) = lines.next()
            {
                depth += body.matches('{').count() as i32 - body.matches('}').count() as i32;
            }
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

fn collect_rust_files(directory: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

pub(crate) fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every path under `$UZE_HOME` is named in one place.
///
/// `UzeHome` is the map of what UZE owns, and it was *almost* the map: the
/// receipt ledger, the mutation lock, the superseded directory, the prompt
/// history, the logs and the binary's own ledger each joined their own name
/// onto `state_dir()` where they happened to be used. That is how a reader
/// comes to have no way to enumerate what UZE persists — which is what
/// makes a machine-wide sweep, and a rule every document inherits,
/// impossible to write.
///
/// The test finds the writers rather than checking a list somebody
/// maintains: a new `state_dir().join("…")` anywhere but the map fails it,
/// so the next document is named where every other one is.
/// `uze-platform` answers what the operating system can do, for a caller
/// that says what it wants. A name of UZE's own — a directory under
/// `$UZE_HOME`, a file or pipe called `uze-…` — composed in it is policy in
/// the mechanism, and escapes `every_path_uze_owns_is_named_in_the_map`,
/// which looks for the map's anchors and finds none here.
#[test]
fn uze_platform_names_no_path_of_uze_s_own() {
    let root = repository_root();
    let offenders: Vec<String> = production_sources(&root.join("crates/uze-platform/src"))
        .into_iter()
        .filter(|(_, source)| {
            source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .any(|line| {
                    line.contains("\"uze")
                        || line.contains("uze-{")
                        || line.contains("\".uze")
                        || line.contains("join(\"state\")")
                })
        })
        .map(|(path, _)| {
            path.strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string()
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "architecture rule violated: uze-platform names no path of UZE's own\n\n  \
         these compose one: {offenders:?}\n\n  \
         Fix: take the name or the directory from the caller, as \
         `endpoint::Address` does."
    );
}

#[test]
fn every_path_uze_owns_is_named_in_the_map() {
    /// The map itself, which is the one place these may be composed.
    const THE_MAP: &str = "crates/uze-core/src/machine/home.rs";

    /// `uze-terminal` depends on no other crate in this workspace by
    /// design — it is the local terminal runtime, and a pane surviving a
    /// client leaving is what that boundary buys. It therefore cannot ask
    /// `UzeHome` where the workspace goes and composes its own path. The
    /// durability *rule* it obeys is shared (`uze-document`); only the
    /// path is its own.
    const SANCTIONED: &[&str] = &["crates/uze-terminal/src"];

    let root = repository_root();
    let mut offenders = Vec::new();
    for scope in ["crates", "src"] {
        for (path, source) in production_sources(&root.join(scope)) {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            if relative.replace('\\', "/") == THE_MAP
                || SANCTIONED
                    .iter()
                    .any(|allowed| relative.replace('\\', "/").starts_with(allowed))
            {
                continue;
            }
            // Whitespace-insensitive: a chain broken over several lines by
            // `rustfmt` is the same composition, and the first version of
            // this test missed exactly one that way.
            let source: String = source.split_whitespace().collect::<Vec<_>>().join(" ");
            let source = source.replace(" .join(", ".join(").replace("() .", "().");
            for anchor in [
                "state_dir()",
                "cache_dir()",
                "runtime_dir()",
                "sources_dir()",
                "store_dir()",
                "logs_dir()",
            ] {
                let joined = format!("{anchor}.join(");
                let mut rest = source.as_str();
                while let Some(at) = rest.find(&joined) {
                    let tail = &rest[at + joined.len()..];
                    // A literal name is a path being composed here. A
                    // variable is a caller passing one the map already gave
                    // it, which is the map doing its job.
                    if tail.trim_start().starts_with('"') {
                        offenders.push(relative.clone());
                        break;
                    }
                    rest = &rest[at + joined.len()..];
                }
            }
            if directories_bound_and_joined(&source) {
                offenders.push(relative.clone());
            }
        }
    }
    offenders.sort();
    offenders.dedup();
    let unlisted = builders_missing_from_the_list(&root.join(THE_MAP));
    assert!(
        unlisted.is_empty(),
        "architecture rule violated: every path the map composes is in its list\n\n  \
         these builders and list entries do not match: {unlisted:?}\n\n  \
         Why: the list is what the health catalogue, its coverage test and a \
         sweep of the home read; a builder missing from it is a path none of \
         them knows.\n\n  \
         Fix: add it to `crates/uze-core/src/machine/home/owned.rs` with its \
         tier and form."
    );
    assert!(
        offenders.is_empty(),
        "architecture rule violated: every path UZE owns is named in the map\n\n  \
         these compose a path under $UZE_HOME themselves: {offenders:?}\n\n  \
         Why: a path built where it happens to be used is one nothing can \
         enumerate. A sweep of what UZE persists — and a durability rule every \
         document inherits — can only exist if one place knows them all.\n\n  \
         Fix: add the path to `{THE_MAP}` with the reason it exists, and call \
         that."
    );
}

/// The map's builders — every `pub fn name(&self …) -> …PathBuf…` it
/// declares — that `UzeHome::owned_paths()` does not list, and the listed
/// names no builder answers to. The home itself and the aggregate of
/// listed tenants compose nothing of their own.
fn builders_missing_from_the_list(map: &std::path::Path) -> Vec<String> {
    const NOT_A_PATH: &[&str] = &["root", "runtime_tenants", "keep_private", "ensure_layout"];
    let source = std::fs::read_to_string(map).unwrap();
    let source: String = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let builders: std::collections::BTreeSet<String> = source
        .match_indices("pub fn ")
        .filter_map(|(at, _)| {
            let rest = &source[at + "pub fn ".len()..];
            let (name, signature) = rest.split_once('(')?;
            let signature = signature.split('{').next()?;
            (signature.trim_start().starts_with("&self")
                && (signature.contains("PathBuf") || signature.contains("ScatteredProjectRecords")))
            .then(|| name.to_owned())
        })
        .filter(|name| !NOT_A_PATH.contains(&name.as_str()))
        .collect();
    let listed: std::collections::BTreeSet<String> = uze_core::home::UzeHome::owned_paths()
        .iter()
        .map(|owned| owned.name.to_owned())
        .collect();
    builders.symmetric_difference(&listed).cloned().collect()
}

/// Whether `source` binds one of the map's directories to a name and then
/// composes a literal under that name — the same composition as
/// `home.state_dir().join("tasks")`, one statement apart, which is how the
/// first version of the rule missed one.
fn directories_bound_and_joined(source: &str) -> bool {
    const DIRECTORIES: &[&str] = &[
        "state_dir()",
        "cache_dir()",
        "runtime_dir()",
        "project_dir(",
    ];
    let mut rest = source;
    while let Some(at) = rest.find("let ") {
        rest = &rest[at + "let ".len()..];
        let Some((name, binding)) = rest.split_once(" = ") else {
            break;
        };
        let name = name.trim_start_matches("mut ");
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let value = binding.split(';').next().unwrap_or_default();
        let called = value.rsplit_once('.').map_or("", |(_, call)| call);
        if DIRECTORIES
            .iter()
            .any(|directory| called.starts_with(directory))
            && joins_a_literal_under(source, name)
        {
            return true;
        }
    }
    false
}

/// Whether `name` — the whole identifier, not the end of a longer one —
/// has a literal joined onto it anywhere in `source`.
fn joins_a_literal_under(source: &str, name: &str) -> bool {
    let joined = format!("{name}.join(\"");
    source.match_indices(&joined).any(|(at, _)| {
        source[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !(before.is_alphanumeric() || before == '_' || before == '.'))
    })
}

/// The workspace crates `manifest` depends on outside its tests: every
/// `uze-…` key of a `[dependencies]` or `[target.….dependencies]` table.
fn workspace_dependencies(manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line.ends_with("dependencies]") && !line.contains("dev-dependencies");
            continue;
        }
        if in_dependencies
            && let Some((name, _)) = line.split_once('=')
            && name.trim().starts_with("uze-")
        {
            found.push(name.trim().to_owned());
        }
    }
    found
}

/// `uze-platform` answers what differs per operating system for `uze-core`,
/// `uze-git` and the terminal runtime alike, so it may depend on none of
/// them — and `uze-terminal`, which owns the panes and nothing of UZE's,
/// depends on no crate here but the two it obeys.
#[test]
fn the_platform_crate_is_a_leaf_and_the_terminal_reaches_only_it_and_documents() {
    let root = repository_root();
    let manifest = |crate_name: &str| {
        std::fs::read_to_string(root.join("crates").join(crate_name).join("Cargo.toml")).unwrap()
    };
    assert_eq!(
        workspace_dependencies(&manifest("uze-platform")),
        Vec::<String>::new(),
        "uze-platform names no workspace crate outside its tests"
    );
    let mut terminal = workspace_dependencies(&manifest("uze-terminal"));
    terminal.sort();
    assert_eq!(terminal, ["uze-document", "uze-platform"]);
}

/// `uze-extensions` depends on one UZE crate, the extension contract, and the
/// contract on none (ADR-041, amended): the door is exactly one type wide.
#[test]
fn an_extension_depends_on_the_contract_alone() {
    let root = repository_root();
    let manifest = |crate_name: &str| {
        std::fs::read_to_string(root.join("crates").join(crate_name).join("Cargo.toml")).unwrap()
    };
    assert_eq!(
        workspace_dependencies(&manifest("uze-extensions")),
        ["uze-contract"],
        "uze-extensions may name uze-contract and no other workspace crate outside its tests"
    );
    assert_eq!(
        workspace_dependencies(&manifest("uze-contract")),
        Vec::<String>::new(),
        "uze-contract names no workspace crate"
    );
}

/// A dots is made, brought and listed with no workspace running, so
/// `uze-dots` is built on the package manager alone, and only
/// `uze-application` is built on it: the workspace is handed what a
/// dots declares and never reads it (ADR-063).
#[test]
fn a_dots_is_built_on_the_package_manager_and_reached_through_the_application() {
    let root = repository_root();
    let manifest = |path: &std::path::Path| fs::read_to_string(path.join("Cargo.toml")).unwrap();
    let outside: Vec<_> = workspace_dependencies(&manifest(&root.join("crates/uze-dots")))
        .into_iter()
        .filter(|name| !["uze-core", "uze-document", "uze-git"].contains(&name.as_str()))
        .collect();
    assert!(
        outside.is_empty(),
        "uze-dots may depend on uze-core, uze-document and uze-git only, found {outside:?}"
    );

    let reaching: Vec<_> = fs::read_dir(root.join("crates"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("Cargo.toml").exists())
        .chain([root.clone()])
        .filter(|path| !path.ends_with("uze-application"))
        .filter(|path| workspace_dependencies(&manifest(path)).contains(&"uze-dots".to_owned()))
        .collect();
    assert!(
        reaching.is_empty(),
        "only uze-application may depend on uze-dots; take a read model from it: {reaching:?}"
    );
}

/// Every key of a dependency table in `manifest`, dev and target tables
/// included.
fn dependency_names(manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line.ends_with("dependencies]");
            continue;
        }
        if in_dependencies && let Some((name, _)) = line.split_once('=') {
            found.push(name.trim().to_owned());
        }
    }
    found
}

/// A script engine runs third-party code inside UZE's process, so exactly
/// one crate holds it (`extension-platform` D19): `uze-script`, which
/// builds the engine raw and bounded. A second crate naming `rhai` could
/// build one without those bounds, or hand a script a function no grant
/// registers. And `uze-script` reaches only the leaves it was given, so the
/// engine carries nothing of the domain to the scripts it runs.
#[test]
fn only_uze_script_names_the_script_engine() {
    let root = repository_root();
    let mut manifests = vec![("uze".to_owned(), root.join("Cargo.toml"))];
    for entry in fs::read_dir(root.join("crates"))
        .unwrap()
        .filter_map(Result::ok)
    {
        let manifest = entry.path().join("Cargo.toml");
        if manifest.exists() {
            manifests.push((entry.file_name().to_string_lossy().into_owned(), manifest));
        }
    }
    let mut failures = Vec::new();
    for (crate_name, manifest) in &manifests {
        let names = dependency_names(&fs::read_to_string(manifest).unwrap());
        if crate_name != "uze-script" && names.iter().any(|name| name == "rhai") {
            failures.push(format!("  {crate_name} depends on rhai"));
        }
    }

    let mut sources = Vec::new();
    collect_rust_files(&root.join("src"), &mut sources);
    collect_rust_files(&root.join("crates"), &mut sources);
    for file in sources {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.starts_with("crates/uze-script/") {
            continue;
        }
        let contents = fs::read_to_string(&file).unwrap_or_default();
        if occurrences(&contents, "rhai::") > 0 || occurrences(&contents, "use rhai") > 0 {
            failures.push(format!("  {relative} names rhai"));
        }
    }
    assert!(
        failures.is_empty(),
        "the script engine is uze-script's alone; ask it for a `Script` and an answer:\n{}",
        failures.join("\n")
    );

    let script_manifest = fs::read_to_string(root.join("crates/uze-script/Cargo.toml")).unwrap();
    let outside: Vec<_> = workspace_dependencies(&script_manifest)
        .into_iter()
        .filter(|name| !["uze-contract", "uze-platform"].contains(&name.as_str()))
        .collect();
    assert!(
        outside.is_empty(),
        "uze-script may depend on uze-contract and uze-platform only, found {outside:?}"
    );
}

/// A declared extension's question reaches the runner from one place: the
/// declared engine (`extension-platform` D3). `Host::answer` is the
/// grant to answer *a declaration of this extension*, and a built-in, which
/// has no manifest, has no declaration to name; the client passes a
/// question through and never makes one up.
#[test]
fn only_the_declared_engine_asks_a_source() {
    let root = repository_root();
    let mut failures = Vec::new();
    let mut extensions = Vec::new();
    collect_rust_files(&root.join("crates/uze-extensions/src"), &mut extensions);
    for file in extensions {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let declared = relative == "crates/uze-extensions/src/declared.rs"
            || relative.starts_with("crates/uze-extensions/src/declared/");
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let asks = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| line.contains(".answer(") || line.contains("Host::answer"));
        if asks && !declared {
            failures.push(format!("  {relative} asks the host to answer"));
        }
    }
    let mut client = Vec::new();
    collect_rust_files(&root.join("src"), &mut client);
    for file in client {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        // The host's own file takes the question to the runner, and is
        // the one place the client names the type.
        let passes_it_on = relative == "src/ui/extension_host.rs";
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let asks = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| {
                line.contains("Host::answer")
                    || line.contains("host.answer(")
                    || (!passes_it_on
                        && (line.contains("uze_extensions::Question")
                            || line.contains("uze_contract::Question")))
            });
        if asks {
            failures.push(format!("  {relative} makes up a question for the host"));
        }
    }
    assert!(
        failures.is_empty(),
        "only uze-extensions' declared engine asks `Host::answer`:\n{}",
        failures.join("\n")
    );
}

/// The review a person wrote for an agent is read and rewritten through
/// the host from one place, the review extension (`review-extension` D1, D6):
/// a declared extension may not read what an operator wrote about another
/// agent's work, nor a built-in other than the one that keeps it.
#[test]
fn only_the_review_extension_reaches_review_records() {
    let root = repository_root();
    let mut failures = Vec::new();
    let mut extensions = Vec::new();
    collect_rust_files(&root.join("crates/uze-extensions/src"), &mut extensions);
    for file in extensions {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        // A test module's double hands every call through to the host it
        // wraps; it is no caller.
        if relative.ends_with("tests.rs") {
            continue;
        }
        // `lib.rs` declares the host's methods and hands them through.
        let review = relative == "crates/uze-extensions/src/review.rs"
            || relative.starts_with("crates/uze-extensions/src/review/")
            || relative == "crates/uze-extensions/src/lib.rs";
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let reaches = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| line.contains("review_record("));
        if reaches && !review {
            failures.push(format!("  {relative} reaches a review record"));
        }
        let discards = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| line.contains(".restore_to_head("));
        // Only the review's discard job throws a change away; the rest of
        // the review reads and keeps what the operator wrote.
        let discard_job = relative == "crates/uze-extensions/src/review/extension.rs"
            || relative == "crates/uze-extensions/src/lib.rs";
        if discards && !discard_job {
            failures.push(format!("  {relative} throws a change away"));
        }
    }
    assert!(
        failures.is_empty(),
        "only the review extension reaches `Host::review_record` and `restore_to_head`:\n{}",
        failures.join("\n")
    );
}

/// What a declared extension says reaches the terminal only through
/// `Clean` (`extension-platform` D7, S14): the declared engine makes a
/// `view::Span` with `Span::clean`, which takes nothing but a `Clean`, and
/// never with `Span::new`, a struct literal, or by writing a span's text
/// afterwards. A built-in extension's text is the host's own and keeps
/// `Span::new`.
#[test]
fn the_declared_engine_builds_spans_only_through_clean() {
    let root = repository_root();
    let mut failures = Vec::new();
    let mut cleaned = 0;
    for (path, source) in &production_sources(&root.join("crates/uze-extensions/src")) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let declared = relative == "crates/uze-extensions/src/declared.rs"
            || relative.starts_with("crates/uze-extensions/src/declared/");
        if !declared {
            continue;
        }
        for line in source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            cleaned += line.matches("Span::clean(").count();
            // The contract's `Span` is where a node was written in a view
            // file, `Span { offset, len }`, and carries no text.
            let literal = line.contains("Span {") && !line.contains("offset");
            let rewritten = [
                ".text =",
                ".text.push",
                ".text.insert",
                ".text.replace_range",
            ]
            .iter()
            .any(|write| line.contains(write));
            if line.contains("Span::new(") || literal || rewritten {
                failures.push(format!("  {relative}: {}", line.trim()));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "the declared engine builds a `view::Span` only with `Span::clean(Clean, role)`, \
         so what an extension says is sanitized by type (D7):\n{}",
        failures.join("\n")
    );
    assert!(
        cleaned > 0,
        "the declared engine makes no span through `Span::clean`; the scan is reading the wrong files"
    );
}

/// An extension's program is started from one place, and confined from
/// one (`extension-programs-and-confinement`, task 5.4): the runner in
/// `uze-core`'s `machine::extension_program` is the only code that starts
/// the `__confine` helper, and the helper's own command the only caller of
/// `uze_platform::confine::enter`. A second spawn of an extension program
/// would be one that consent, pinning and the bounds never see.
#[test]
fn only_the_program_runner_starts_an_extension_program() {
    let root = repository_root();
    let mut failures = Vec::new();
    let mut files = Vec::new();
    for dir in ["src", "crates"] {
        collect_rust_files(&root.join(dir), &mut files);
    }
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains("/tests/") || relative.starts_with("crates/uze-testkit/") {
            continue;
        }
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let code: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        let names = |needle: &str| code.iter().any(|line| line.contains(needle));
        let runner = relative == "crates/uze-core/src/machine/extension_program.rs";
        // The helper's own command, where `main` hands over to it, and the
        // grammar that names it for the help.
        let helper = relative == "src/cli/confine.rs"
            || relative == "src/main.rs"
            || relative == "src/cli/grammar.rs"
            || relative == "src/command_performance.rs";
        if names("\"__confine\"") && !runner && !helper {
            failures.push(format!("  {relative} starts the confinement helper"));
        }
        let platform = relative.starts_with("crates/uze-platform/src/confine");
        if (names("confine::enter(") || names("confine::enter;"))
            && relative != "src/cli/confine.rs"
            && !platform
        {
            failures.push(format!("  {relative} enters a confinement"));
        }
        if names("uze_core::machine::extension_program::run(") || names("extension_program::run(") {
            let sanctioned =
                relative == "crates/uze-application/src/application/extensions/program.rs";
            if !sanctioned && !runner {
                failures.push(format!("  {relative} runs an extension program"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "only the program runner starts an extension's program, and only through `__confine`:\n{}",
        failures.join("\n")
    );
}

/// The project's `AGENTS.md` is the operator's: no UZE operation creates,
/// changes or appends to it, except the cleanup that takes out the regions
/// earlier releases wrote there. A production file that names the file and
/// also writes is a writer of it, and only the ones sanctioned below may be.
#[test]
fn a_retired_region_cleanup_is_the_only_writer_of_agents_md() {
    /// Each writer, and why it may write.
    const SANCTIONED: &[(&str, &str)] = &[(
        "crates/uze-application/src/application/earlier/regions.rs",
        "takes out the regions an earlier release wrote, once, in a main working tree",
    )];
    const NAMES: &[&str] = &["AGENTS_MD_FILE_NAME", "\"AGENTS.md\"", "agents_md"];
    /// What only ever rewrites an instruction file: naming `AGENTS.md`
    /// anywhere in the same file is enough.
    const REGION_WRITES: &[&str] = &[
        "text_region::attach",
        "text_region::detach",
        "text_region::reconcile",
        "text_region::converge",
        "text_region::remove_unconditionally",
    ];
    /// What writes any file: a writer of `AGENTS.md` when the file is named
    /// on the same line.
    const FILE_WRITES: &[&str] = &[
        "fs::write(",
        "write_atomic",
        "remove_file(",
        "OpenOptions",
        "fs::copy(",
        "fs::rename(",
    ];

    let root = repository_root();
    let mut offenders = Vec::new();
    for scope in ["crates", "src"] {
        for (path, source) in production_sources(&root.join(scope)) {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            if relative.contains("/tests/") {
                continue;
            }
            let names = |text: &str| NAMES.iter().any(|name| occurrences(text, name) > 0);
            let rewrites_regions = names(&source)
                && REGION_WRITES
                    .iter()
                    .any(|write| occurrences(&source, write) > 0);
            let writes_the_file = source.lines().any(|line| {
                names(line) && FILE_WRITES.iter().any(|write| occurrences(line, write) > 0)
            });
            if rewrites_regions || writes_the_file {
                offenders.push(relative);
            }
        }
    }
    for (sanctioned, _) in SANCTIONED {
        assert!(
            offenders.iter().any(|offender| offender == sanctioned),
            "{sanctioned} is sanctioned as a writer of AGENTS.md but writes none: drop it"
        );
    }
    offenders.retain(|offender| SANCTIONED.iter().all(|(file, _)| offender != file));
    assert!(
        offenders.is_empty(),
        "architecture rule violated: the retired-region cleanup is the only writer of AGENTS.md\n\n  \
         these name AGENTS.md and write: {offenders:?}\n\n  \
         Why: the file is the operator's. What only means something inside UZE reaches an \
         agent through its launch, and what a plugin tells every agent is an always_on rule.\n\n  \
         Fix: write nothing into AGENTS.md. A file that reads it and writes something else \
         says so by naming what it writes, not the file it read."
    );
}

/// Agent-bridge (ADR-059, amended): what UZE types into an agent's pane on
/// its own goes through `submit_notice`, whose callers are the project's
/// instructions and the extension bridge, each behind `may_submit`; an
/// extension reaches an agent only by asking the bridge.
#[test]
fn only_the_bridge_and_the_instructions_type_into_an_agent() {
    let root = repository_root();
    let mut files = Vec::new();
    collect_rust_files(&root.join("src"), &mut files);
    collect_rust_files(&root.join("crates/uze-extensions/src"), &mut files);
    let mut failures = Vec::new();
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains("/tests/") {
            continue;
        }
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let calls = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| line.contains(".submit_notice("));
        let sanctioned = relative == "src/ui/orchestrator/session/absorb.rs"
            || relative == "src/ui/orchestrator/declared/agent.rs";
        if calls && !sanctioned {
            failures.push(format!("  {relative} types into a pane"));
        }
        if relative.starts_with("crates/uze-extensions/") && source.contains("ClientRequest") {
            failures.push(format!("  {relative} speaks to the terminal server"));
        }
    }
    assert!(
        failures.is_empty(),
        "only the project's instructions and the extension bridge type into an agent:\n{}",
        failures.join("\n")
    );
}

/// A page opens by a press and by nothing else: the one thing that lets an
/// extension's answer carry an address is made where a terminal's event is
/// read, and the one way from that answer to a browser asks for it.
#[test]
fn a_gesture_is_made_where_input_is_read() {
    const MADE_IN: &str = "src/ui/gesture.rs";
    /// The client's loop, and the author's harness with the events it writes.
    const READ_IN: [&str; 2] = ["src/ui/orchestrator/session.rs", "src/ui/extension_test.rs"];
    const OPENED_IN: &str = "src/ui/worker.rs";
    let root = repository_root();
    let mut files = Vec::new();
    collect_rust_files(&root.join("src"), &mut files);
    collect_rust_files(&root.join("crates"), &mut files);
    let mut failures = Vec::new();
    let mut read = 0;
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains("/tests/") || relative.ends_with("tests.rs") {
            continue;
        }
        read += 1;
        let source = strip_test_modules(&fs::read_to_string(&file).unwrap_or_default());
        let names = |what: &str| {
            source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .filter(|line| line.contains(what))
                .count()
        };
        let made = names("of_a_press") - names("fn of_a_press");
        if made > 0 && relative != MADE_IN {
            failures.push(format!("  {relative} makes a gesture"));
        }
        let reads = names("gesture::of") + names("use crate::ui::gesture");
        if reads > 0 && !READ_IN.contains(&relative.as_str()) {
            failures.push(format!("  {relative} reads a gesture from an event"));
        }
        let platform = relative.starts_with("crates/uze-platform/");
        if names("open_web_page") > 0 && !platform && relative != OPENED_IN {
            failures.push(format!("  {relative} opens a page past the worker"));
        }
        if relative.starts_with("src/ui/orchestrator/declared") && names("open_link(") > 0 {
            failures.push(format!(
                "  {relative} opens an extension's page with no opening"
            ));
        }
        if relative == OPENED_IN {
            let opens = source
                .split("pub(crate) fn open_page(")
                .nth(1)
                .and_then(|rest| rest.split("\n}\n").next())
                .unwrap_or_default();
            if !opens.contains("opening: uze_extensions::contract::Opening") {
                failures.push("  `open_page` asks for no opening".to_owned());
            }
            // Its two definitions, one for a test, and the call in it.
            if names("page_opener()") != 3 || !opens.contains("page_opener()") {
                failures.push("  something else reaches a page's opener".to_owned());
            }
            if names("open_web_page(") != 1 {
                failures.push("  the machine's opener is called from two places".to_owned());
            }
        }
    }
    assert!(read > 100, "the walk read {read} files");
    for reader in READ_IN {
        let source = fs::read_to_string(root.join(reader)).unwrap_or_default();
        assert!(source.contains("gesture::of("), "{reader} reads none");
    }
    assert!(
        failures.is_empty(),
        "a page opens only by a press read from the terminal:\n{}",
        failures.join("\n")
    );
}
