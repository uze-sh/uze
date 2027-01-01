## Why

A plugin is installed once per machine, in one version, for every project. A
lock in each project therefore never did what a lock does: two projects
locking two revisions still shared one, and `agents.lock` had become a floor,
a revision `uze install` raised an older machine to. It is one more file of
UZE's in a repository that should not have to carry any (ADR-063), and it
moves on its own in agents' checkouts.

## What Changes

- **BREAKING** UZE no longer writes or reads `agents.lock`.
- `uze install` installs what `agents.yaml` declares and this machine lacks,
  from the `ref:` each marketplace declares. It moves nothing already
  installed.
- `uze update` stays the one thing that moves a plugin, and it moves the
  machine's copy. A project that needs one revision declares it as `ref:`, a
  tag or a commit.
- A plugin this machine holds from another source or `ref:` than the project
  declares is named, never replaced.
- A plugin's rules copied into a project are compared with the plugin this
  machine has installed. That lasts until `retire-agents-yaml` stops copying them.
- An `agents.lock` an earlier release left is named as no longer read. UZE deletes
  nothing: the file is in the project's Git, and removing it is the person's.

`agents.yaml` is untouched: it leaves with `retire-agents-yaml`, once its settings
have another home.

The first of the eight deliveries of ADR-063.

## Capabilities

### New Capabilities

- `plugin-convergence`: how a project's declared plugins reach a machine, and
  what moves them, with no lock between the two.

### Modified Capabilities

- `command-grammar`: the root verbs and `install` maintain `agents.yaml` alone.
- `overview`: the project's state is read from `agents.yaml` and the Store.
- `marketplace-access`: the canonical identity is written to one project file.
- `checkout-accounting`, `work-shelf`: no lock left to tell apart from work.
- `binary-updates`: what `uze upgrade` leaves alone.

## Impact

- `uze-core`: `project/project_lock.rs` and its errors go;
  `project/rules/plugin.rs` compares with the installed package.
- `uze-application`: `project_environment.rs` loses reproduction, `rise_to_lock`,
  the lineage against the lock and the uze-version stamp; `plan`, `status`,
  `doctor` and the overview compare two things instead of three.
- `uze-workspace`: `checkout/git_facts.rs` stops reading pins.
- `src/`: what `install`, `update`, `status` and the overview print.
- Journeys in `02-packages`, `04-workspace` and `07-upgrade`; the docs pages that
  describe the pair; the `delivery-model` rule; `system-context.mmd`,
  `containers.mmd` and `install-sequence.mmd`.
- Open changes: `project-agent-environment`, `declare-built-in-marketplace-plugins`,
  `plugin-rules` and `plugin-freshness-and-linked-marketplaces` specify the lock. See
  design.md, Order.
