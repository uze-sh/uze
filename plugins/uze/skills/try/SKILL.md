---
name: try
description: Sets up a project to try uze's workspace extensions in — gsd, focus, contributions, and a showcase of every component — so the person sees what extensions do in the workspace without wiring anything of their own. Use when the person asks to try uze, to see example extensions or plugins, to set up a demo or playground project, or invokes /uze:try or $uze:try directly.
invoke:
  model: true
  user: true
---

> This skill runs `uze`. If `uze` is not on `PATH`, UZE is not installed here and nothing below applies.

# UZE — trying the extensions

uze's own marketplace, `uze`, built into uze, offers three extensions of the
workspace, `gsd`, `focus` and `contributions`, and examples of each kind: the
`showcase` and `surfaces` extensions and the `pingpong` plugin. An extension
needs a project with something in it to show: `contributions` draws a
repository's commit history, `gsd` a GSD plan in `.planning/`. This Skill makes
that project, which recommends the three. The person then opens the workspace,
the only place an extension is installed from, and takes the offer.

| Extension | Where it shows | What it does |
|---|---|---|
| `gsd` | bar, drawer, band | a GSD milestone in phases; asks the agent for the next step, and takes a checkpoint's answer over its pane. Its steps need GSD itself, installed by the person |
| `focus` | bar, drawer | a pomodoro, with the last seven days |
| `contributions` | bar, drawer | a map of twenty weeks of commits; click a day for its commits |
| `showcase`, `surfaces` | bar, drawer, band, sidebar | every component an extension can draw and every place it can stand, from fixtures; for a person who wants to build one |
| `pingpong`, a plugin | the harness | one of every capability a plugin delivers; its MCP server is built from a uze checkout |

## Steps

1. **uze is there.** `uze --version`. Without it, stop and point the person
   to <https://uze.sh>: installing uze is theirs to do.
2. **Where.** The person's directory if they named one, else `~/uze-try`.
   It must be new or empty: never reuse a directory with something in it.
3. **Make the project.** Run the `demo.py` beside this file with Python 3:
   `python3 <this skill's directory>/demo.py <directory>`. It makes a Git
   repository with twenty weeks of commits, a GSD milestone in `.planning/`
   and an `agents.yaml` recommending the three, touches nothing outside the
   directory, and prints its path.
4. **More, only when asked.** When they want to see what an extension can
   draw, or to build one, name `showcase@uze` after the directory in step 3,
   or add it to `workspace.recommends` in the `agents.yaml`: its doors fill the bar, so not otherwise. Leave
   `pingpong` out unless they ask (`uze add pingpong@uze`, from inside the
   directory): its server is not in a release, and its hooks and MCP server
   ask the person to trust them. Never run `uze add` on an extension: it
   refuses, since only the workspace installs one.
5. **Hand over.** The workspace is a terminal UI the person runs, never
   you. Tell them, in this order:
   - `cd <directory> && uze workspace`;
   - open an agent there: the workspace offers the extensions the project
     recommends. Installing them runs nothing; then it offers to enable
     them, with what each one may reach (`showcase` runs nothing, and draws
     once installed);
   - where each one shows, from the table above.

Answer with the directory and the command to run, nothing else.
