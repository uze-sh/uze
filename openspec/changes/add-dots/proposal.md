## Why

**A project's repository should not have to carry UZE's files.** Not everyone
in a repository uses UZE, so `agents.yaml` and the copies of plugin rules are
either left uncommitted, and shared with nobody, or committed into somebody
else's review. And what a team shares across repositories (which ones belong
together, which plugins it uses, how its agents deliver) has no home in any of
them. ADR-063 decides the shape. This change makes its first half exist: the
repository a team shares, and the record of where this machine has its projects.

## What Changes

- **A solution**: a Git repository at `~/.uze/dots/<name>/` that a team shares.
  Its projects stay wherever each person keeps them.
- **`dots.yaml`** declares marketplaces with their plugins, one flat list for the
  machine, and the projects, by Git remote and never by path.
- **`state/clones.json`** records where this machine has each project. It is
  nobody else's, and it is what says a checkout belongs to a solution. One clone
  belongs to one solution.
- **`uze dots init <name>`** makes a solution. Run in a project, it references the
  clone that is there and moves nothing. **`uze dots add <git> [folder]`** brings one
  somebody shared and clones its projects into the folder, as `git clone` does.
  **`uze dots list`** names the solutions of this machine, and **`uze dots project
  add`** puts one more project in one.
- In a solution's own directory `uze add`, `remove`, `install` and `status` act on
  its `dots.yaml`.
- **Uninstalling keeps solutions**, and a purge refuses while one holds work that
  was not pushed.

`agents.yaml` is read as before by this change. A project in a solution goes on
taking its settings and its rules from its own files until the next two deliveries:
`add-solution-rules`, then `retire-agents-yaml`, which gives `dots.yaml` its
`workspace:` section and ends `agents.yaml`.

The third of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

- `dots`: the solution, its file, where its clones are, `uze dots`, and what
  uninstalling does to it.

### Modified Capabilities

- `command-grammar`: a solution's own directory is no project.

## Impact

- New crate `uze-dots`: the file, the solution and the clones record. It depends on
  `uze-core`, `uze-document` and `uze-git`, and not on `uze-workspace`.
- `uze-core`: `dots/` and `state/clones.json` in the map of the home.
- `uze-application`: a dots service, the root verbs in a solution's directory, and
  `uninstall`.
- `uze-integrations`: which files of its own each harness reads from a directory it
  is started in, to be listed for the person.
- `src/cli`: the verbs. `src/shim.rs`: the refresh before a launch. `install.sh` and
  `install.ps1`: a refused purge.
- Docs, journeys.
