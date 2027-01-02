## 1. Order

- [ ] 1.1 `open-solutions` and `sign-delivered-commits` are in main, with no release cut since the first (none is until `ask-finished-workers` lands), and the decisions marked for review (R1 to R11) are confirmed or changed, and design.md updated

## 2. Gates, measured before the rest is built on them

2.6 and 2.7 are research, and not work of this change's pull request: their result is written in
design.md before any code of it.

- [ ] 2.1 Lab contract check, per harness and release: the refusal of R1 for the file tool, the shell and a native subagent, with an unlocked control that writes. The shell is allowed what a maestro really has for reading, and not one command. Where a headless turn ends at the first refusal, declare it
- [ ] 2.2 Lab contract check, per harness and release: a worker asks, ends its turn, and its session is resumed with the answer in its checkout. Feasibility is measured (design.md)
- [ ] 2.3 Per harness, the posture of R3 as launch options: the project's build and tests run, a command nobody approved is refused, and a write outside the checkout is refused. With a real model once, on a project that builds
- [ ] 2.4 Lab contract check, per release, and on macOS and Windows: with the roots of decision 3 a worker commits, and its writes to hooks, config, `main` and the person's files are refused, with an unrestricted control that writes. Codex and Claude Code by their sandbox. OpenCode and Antigravity by their permission rules, recorded as such. A reftable repository is refused where folders are what is opened
- [ ] 2.5 Per harness, the refusal of a maestro's writes to what R2 names, while the rest of the directory is writable
- [ ] 2.6 Gate, research: with real models, a set of ambiguous requests repeated on each harness: how many are delegated, done by the maestro, or given to a native subagent. Record the rate and the wording that got it, how many tasks held something the request did not say (R5), how many workers each request got, how many maestros asked before overlapping a checkout they were told of (18), and how many ended their turn with a worker waiting (R9)
- [ ] 2.7 Gate, research: per harness, whose instructions, skills and rules a worker's own native subagent has
- [ ] 2.8 Lab contract check, per harness: a command the maestro runs has the key of its launch before and after the conversation is cleared, compacted and resumed (R7)
- [ ] 2.9 Lab contract check, per harness and release, and once each with a real model: the maestro's conversation is resumed after its space was closed and opened, after the terminal server restarted, and after it was cleared before either; and where it cannot be, a new one starts and says so (22)
- [ ] 2.10 Put the results in design.md, with the platform of each, and name there the harnesses where the maestro is not offered or is offered with a stated limit

## 3. The maestro

- [ ] 3.1 The maestro of a solution's space: its harness asked once, in the sidebar's column when one of this machine is opened (`open-solutions` 2.1), and as a field of the dialogs that clone one (2.6 there) and make one (3.2 there); its row always there; started by itself whenever the space is opened, in its last conversation where there is one (22), in the solution's directory with no checkout, branch or delivery. It waits for the yes `add-dots` asks over the solution's harness configuration, as any launch there. Starting a second goes to the first
- [ ] 3.2 Compose its section of the context: the map of the projects with the cut rule and the checkouts UZE made in each (18), that it coordinates and never edits code, that its native subagents only read, to pass a request on and mark what is open, to start only as many workers as the task needs, to go on waiting while one is unfinished, and the `team` verbs
- [ ] 3.3 Deny it writes in the projects, with a refusal naming `uze agent team add`, and in what R2 names, where a harness can carry that; make only the request directory of UZE's writable; report where a limit is not enforced
- [ ] 3.4 The record of who the maestro is (R7), in `state/dots/<name>/`. Tests: a conversation cleared, a second start, the old launch refused, unfinished and finished workers found by the next one, and a restart, which keeps the key
- [ ] 3.5 `add` in the place of `new` in a solution's space, over the adding of `open-solutions` 2.4. No key, menu or recent opens an agent there
- [ ] 3.6 A maestro that is not running (23): the row says so, enter starts it, and nothing else does. No menu, key or tab of the strip closes it alone. Tests: the harness left, one that fails at once, a restart after each, and a program that fails to start after a restart, whose pane holds a shell
- [ ] 3.7 Lab contract check, per harness: the maestro's instructions arrive, no project's do, and a distant project can be read

## 4. The process that starts workers

- [ ] 4.1 A pane the terminal server keeps and its clients do not list: one additive field of its protocol and state, and nothing of agents. Restored after a restart as its program or not at all, never as a shell. The layering test still holds
- [ ] 4.2 `uze agent team serve <dots>`, hidden, refused inside an agent UZE launched, holding the solution's lock. Started with the solution's space and by a client that finds one without it, and ended when the space is closed
- [ ] 4.3 `state/dots/<name>/` in `UzeHome`: the lock, `requests/`, the maestro's record, and `workers/<id>/` with its record and a directory it reports to. The `persistence-tiers` rule lists them. Requests are checked there for the cap, the grant and the project, and taken once
- [ ] 4.4 The record with a guarded transition table. The process ends its workers' trees through `uze-platform` before it ends, per the `ending-processes` rule, and a record that says running with the lock free is interrupted (R10). A waiting one stays waiting. Tests: a killed worker, the process stopped and killed with two workers alive and none left behind, the terminal server ended, the space closed with one running and one waiting, and the cap freed in each
- [ ] 4.5 Before the turn starts, prove in the worker's environment that `uze agent work` answers (R6)

## 5. The worker

- [ ] 5.1 The headless turn per harness inside `IntegrationPort`, in a checkout of the pool, with its task in the launch, the posture of 2.3, the roots of decision 3, signing off for the process and said on screen, and its ending recorded from the harness's own exit status
- [ ] 5.2 `uze agent team add --project --task`, with `--from`, and the refusals the spec names
- [ ] 5.3 `uze agent work done` and `waiting`, bounded. `uze agent work name` in a worker records the name, and UZE renames the branch after the turn
- [ ] 5.4 `team answer`: one atomic resume of the session with its first posture. `team list`, `show` and `wait`, the last with a cursor per caller
- [ ] 5.5 State changes appended to the launch's journal, and a summary shown as inert, quoted text
- [ ] 5.6 `[team] max_workers` in `config.toml`, eight when absent, in `Only on this machine` of Settings, its documentation saying that as many builds at once can exhaust a small machine. The first grant asked in the client and kept per solution, saying what a delivery runs and with whose authority
- [ ] 5.7 Lab, per harness: start, wait, answer, and a worker in a project other than the one the maestro read first
- [ ] 5.8 Classify every verb in `command_performance.rs`

## 6. Its work

- [ ] 6.1 The comparison of decision 3, taken before the start and after each turn, kept with the record, and taken again after a write of UZE's own. Delivery holds on `config`, hooks and `info` until the person goes on; a branch that moved is shown and holds nothing. Tests: a hook, a config key, an entry of `info/`, `main` moved by the person and by UZE's own landing, another agent's branch, and nothing
- [ ] 6.2 Every Git call goes through `crate::git`, as for any agent
- [ ] 6.3 The push keeps what the remote answers, and the address in it is kept with the worker and shown as inert text. `on_publish` is not sent to a worker (15)

## 7. The client

- [ ] 7.1 Workers under their maestro in the sidebar and in the focused layout's menu, in the two-line row there is (19), the five states of R11, the maestro's second line summing them up, per the `design-system` skill
- [ ] 7.2 A worker in front: the strip over its checkout, no `…`, and its record in the pane (20). Nothing typed there goes anywhere. With the maestro in front, the strip over the solution's repository
- [ ] 7.3 The click on a finished worker's status: deliver, or a shell in its checkout (R4), with its hint. No instruction is sent to a worker, and a review's comments for one are kept
- [ ] 7.4 The row above the maestro's pane (21), kept out of the size its harness is given. Tests: blank, one item, more than fit, each item's target, a question with the maestro working, stopped and not known, and the pane's size the same through all of it
- [ ] 7.5 When a worker leaves the tree, and what recent lists (R8)

## 8. Proof, docs and records

- [ ] 8.1 Journey: in a solution of two projects a maestro starts a worker in each, the client closes and returns, one that waits is answered, one that did not commit is committed in the shell its status opens, each is delivered and its address is on its record, the harness is left and enter brings the maestro back to both, the space is closed with one running and opened again with the maestro in its conversation and that one interrupted, with nothing of the solution's in either project and no file of either clone touched
- [ ] 8.2 Docs: the maestro's page, with what a worker's launch does not restrict; `agent-cli.mdx`, the page of `config.toml`, the glossary, the `cli-commands` rule and `AGENTS.md`, for what was added
- [ ] 8.3 Redraw `agent-lifecycle.mmd` and `workspace-components.mmd`. Run `make artifacts` and `cargo test -p uze-extensions`

## 9. Remove what this leaves unused

This change only adds: `uze agent work split|join|list`, `services/work.rs` and
`checkout/subagent.rs` keep their callers and their names.

- [ ] 9.1 No stand-in of the proof of concept for the command that starts a worker, in the Lab or elsewhere, since the command exists
- [ ] 9.2 No `#[allow(dead_code)]` or `#[allow(unused…)]` is added, and each `pub` item of the modules touched has a caller outside its own file and its tests
- [ ] 9.3 `openspec validate --all --strict`, `make check`, the journeys touched and the Lab's contract legs
