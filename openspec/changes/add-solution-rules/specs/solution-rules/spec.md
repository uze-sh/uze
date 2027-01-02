## Purpose

Hands the rules of a solution, and of the plugins it declares, to the agents that
work in its projects, read where they are, with no copy in any repository.

## ADDED Requirements

### Requirement: A solution's plugin rules are read from the installed plugin
An agent working in a checkout of a solution's project, or in the solution's own
directory, SHALL be handed the rules of the plugins the solution declares, as their
triggers say, each named by where it is, on every harness the rules engine serves and
whether or not UZE launched it. They SHALL be read from the plugin as this machine has
it installed, and copied into no project and no solution.

#### Scenario: A matching file
- **WHEN** an agent in a worktree of `back` edits a file the `web` plugin's glob rule matches
- **THEN** it is handed that rule once in the session, and neither `back` nor the solution has a changed file

#### Scenario: A harness started by hand
- **WHEN** a person starts a harness the engine serves in `back`, without the workspace
- **THEN** its agent is handed the same rules

#### Scenario: The plugin is updated
- **WHEN** `uze update` moves `web` to a revision whose rule changed
- **THEN** the next session in `back` is handed the new text, with no other command

### Requirement: Only a solution's own projects are handed its rules
The engine SHALL hand over a solution's rules, its own and its plugins', only in a
checkout that belongs to it, as `dots` says, by this machine's record. Where the record is missing, cannot
be read or has a shape the engine does not know, it SHALL hand over the checkout's own
rules alone.

#### Scenario: An undeclared clone beside a project
- **WHEN** an agent edits a matching file in a repository no solution declares, next to one that is declared
- **THEN** it is handed no rule of the solution, and none of a plugin only the solution brought

#### Scenario: The record cannot be read
- **WHEN** the record does not parse
- **THEN** no rule of a solution or a plugin is handed over, and the agent's call proceeds

### Requirement: Outside a solution only the person's own plugins bring rules
In every checkout of no solution, an agent SHALL be handed the rules of the plugins
the person installed with `uze add`, after the checkout's own, wherever it was run.
Those of a plugin installed only for a solution, or with nobody on record as asking,
SHALL NOT reach it, and `uze status` there SHALL name that plugin and `uze add`.

#### Scenario: The person's plugin
- **WHEN** the person ran `uze add web@acme` and an agent in a repository of no solution edits a file `web`'s rule matches
- **THEN** it is handed the rule, and the repository has no changed file

#### Scenario: Installed from inside another project
- **WHEN** the person ran `uze add web@acme` in `blog` and an agent works in `notes`, neither of a solution
- **THEN** the rules of `web` apply in both

#### Scenario: A plugin that came with a solution
- **WHEN** `web` was installed because `acme` declares it, and nobody ran `uze add` for it
- **THEN** an agent in a repository of no solution is not handed its rules, and `uze status` there says so

### Requirement: Where a plugin's rules apply is said to the person
Adding a plugin that ships rules, and inspecting one, SHALL say in one line where its rules apply, once and not for each harness. It SHALL name the command that brings them to every project only for a plugin nobody added. Removing a plugin from a project while its rules go on applying there, because the person added it, SHALL say so and name the command that takes them away.

#### Scenario: A plugin the person added
- **WHEN** the person adds a plugin that ships rules, or inspects it later
- **THEN** one line says its rules apply in every project outside a dots, and names no command

#### Scenario: A plugin only a project declared
- **WHEN** the person inspects a plugin that came with a project's declaration
- **THEN** the line says its rules apply only where it is declared, and names `uze add`

#### Scenario: Removed from a project and kept on the machine
- **WHEN** the person removes from a project a plugin they added
- **THEN** the report says its rules still apply there, and names `uze remove <plugin> -m`

### Requirement: The person's own rules stop at a solution
In a solution's directory and projects, no agent SHALL be handed the rules of a plugin
the person installed and the solution does not declare, and `uze status` there SHALL
name each such plugin and say its rules are left out.

#### Scenario: Inside a solution
- **WHEN** the person installed `web`, `acme` does not declare it, and an agent works in `acme`'s project `back`
- **THEN** neither that agent nor the maestro is handed a rule of `web`, and `uze status` in `back` names `web` as left out

#### Scenario: The person's and the solution's
- **WHEN** the person installed `web` and `acme` declares it too
- **THEN** its rules are handed over once in `back`, as the solution's

### Requirement: A project's own rules come first
Every rule that applies SHALL be handed over, whatever its file name: the project's
first, then the solution's, then its plugins'. None SHALL replace another. Where the project still holds a
registered copy of that plugin's rules, the copy alone SHALL be handed over, and
status SHALL name it.

#### Scenario: The same file name
- **WHEN** `back`, the solution and the `web` plugin each have a rule in `ui.md`, and all match
- **THEN** the agent is handed the three: `back`'s, then the solution's, then the plugin's

#### Scenario: A copy from before
- **WHEN** `back` holds committed copies of `web`'s rules and their entry in its `rules.json`
- **THEN** each rule is handed over once, from `back`, and `uze status` says the plugin's own are not used there

### Requirement: The solution's own rules apply in every project of it
The rules directly under a solution's `.agents/rules/` SHALL be handed to an agent
working in any of its projects, as to one in the solution's directory, as their
triggers say, with globs read against the checkout the agent is in. What the
solution's `.agents/rules.json` registers SHALL NOT be handed to its projects.

#### Scenario: An always-on rule of the solution
- **WHEN** the solution's `.agents/rules/language.md` is always on and an agent starts in `back`
- **THEN** that agent is handed it, and so is the maestro, with no file added to `back`

#### Scenario: A glob rule of the solution
- **WHEN** the solution has a rule for `**/*.sql` and an agent in a checkout of `back` edits `db/init.sql`
- **THEN** it is handed that rule once in the session

#### Scenario: A folder the solution registers
- **WHEN** the solution's `rules.json` registers `.agents/rules/team/` and an agent works in `back`
- **THEN** the rules of that folder are not handed to it

### Requirement: What is only for the maestro reaches no project
A solution's `AGENTS.md`, skills and agents SHALL be given only to an agent working
in the solution's directory.

#### Scenario: An instruction for the maestro
- **WHEN** the solution's `AGENTS.md` says how to split work, it has a skill, and an agent starts in `back`
- **THEN** that agent is given neither

### Requirement: A harness that asks no engine is given the rules by its launch
Where a harness reads rules itself and takes more from a directory added to its launch, a
launch UZE makes SHALL give it there the always-on and on-demand rules of the solution and
its plugins, as files written again at each launch. Where it applies no glob rule, that
launch SHALL also hand over the matching ones, the project's included, by the model call
after the tool's. Each rule SHALL arrive once.

#### Scenario: An always-on rule with the launch
- **WHEN** the workspace launches such a harness in `back`, and the solution and a plugin each have an always-on rule
- **THEN** the agent's first request carries both, and `back` has no changed file

#### Scenario: A glob rule after a write
- **WHEN** an agent launched so writes a file that a glob rule of `back`, one of the solution and one of a plugin match
- **THEN** the next model call carries the three, each once

#### Scenario: Several tools before the next call
- **WHEN** the agent touches files of two rules before the model is called again
- **THEN** that call carries both, and no other conversation is given either

#### Scenario: With the notes of the workspace
- **WHEN** the same launch also hands over the workspace's notes
- **THEN** the agent is given both

### Requirement: What a harness does not apply is said
Where a harness, a platform or the way it was started applies some or none of a
solution's rules, UZE SHALL report which triggers do not reach the projects there, and
why, and SHALL NOT report them as delivered.

#### Scenario: A harness that is signed out
- **WHEN** a harness takes what a launch carries only while signed in, and the person is signed out
- **THEN** status reports its rules as reaching it only in part, and says that its glob rules, and every rule from outside the checkout, need the sign-in

#### Scenario: Started by hand
- **WHEN** a harness whose launch brings the rules is started without the workspace
- **THEN** status says the solution's rules reach it only through UZE

#### Scenario: A platform the engine does not run on
- **WHEN** a solution with rules is installed on Windows while the engine has no build for it
- **THEN** status reports the rules the engine brings as not delivered there
