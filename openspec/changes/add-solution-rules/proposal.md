## Why

A plugin's rules reach a project today as copies in its repository, which is exactly
what a project should not have to carry (ADR-063). With a solution and a record of
where its projects are cloned (`add-dots`), the rules engine can read them from where
UZE already keeps the plugin.

## What Changes

- **A solution's own rules reach the agents of its projects**: the files directly under
  its `.agents/rules/`, and the rules of the plugins `dots.yaml` declares, read from the
  installed plugin in the Store. Nothing is copied into the project nor the solution.
- **What is only for the maestro goes in the solution's `AGENTS.md`**, its skills and its
  agents, which reach no project.
- **`state/clones.json` names the folders**: for each solution, the rule folder of
  every plugin its `dots.yaml` declares. The engine looks a checkout up there.
- A project's own rules come first, then the solution's, then the plugins'. All are added
  and none replaces another.
- **Antigravity gets them too, in the launches UZE makes.** Two hooks in the directory UZE
  already adds to a launch ask the same engine for glob rules, the project's own included,
  which that harness applies nowhere today. The other rules are files there.
- **Outside a solution**, the rules of the plugins the person installed with `uze add`
  apply, in every project, and those that came only through a solution do not. Inside one,
  the person's own do not apply, and `uze status` names them.
- What a harness or a platform does not apply is reported, and never as delivered.

Rules go on being copied into a project that declares plugins in its own `agents.yaml`,
until `retire-agents-yaml` removes both.

The fourth of the ten deliveries of ADR-063.

## Capabilities

### New Capabilities

- `solution-rules`: the rules of a solution and of its plugins, read where they are by its
  projects' agents, and the person's own plugins' outside a solution.

### Modified Capabilities

- `project-rules`: a harness that applies no glob rule is given them by the launch.
- `plugin-rules`: a plugin a person added brings its rules to their projects with no copy.

## Impact

- `plugins/uze/engine/rules` and the integrations that carry it, from branch
  `test/dots-poc`, changed as design.md says.
- `uze-dots`: the rule folders in the clones record. `uze-core` and `uze-application`: who
  asked for each installed package.
- `uze-core`: the reader of rules that `rules check` and `status` use answers the same
  set as the engine.
- `uze-integrations`: the rules and the two hooks written into the directory added to an
  Antigravity launch, in one `hooks.json` with the notes' hook.
- The Lab, journeys, docs.
