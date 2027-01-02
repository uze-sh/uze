# plugin-authoring Specification

## Purpose
The deterministic authoring surface UZE exposes to an agent: scaffolding a marketplace as a registered, linked Git repository, scaffolding a plugin and its capabilities inside a chosen marketplace, and validating authored plugins and marketplaces offline — each a single-purpose verb under `uze agent …`, hidden from the person-facing `--help` and taught by the `uze:author` Skill.

## Requirements

### Requirement: Authoring verbs are deterministic, agent-facing, and unaliased for people
The system SHALL expose plugin authoring only as deterministic verbs under `uze agent …`: each verb takes its full input on the command line (or its defaults), performs exactly one artifact-producing step, prints a machine-readable answer, and never prompts interactively. The authoring verbs SHALL be hidden from `uze --help` like the rest of the `agent` grammar and SHALL NOT gain person-facing aliases, since a person's CLI surface carries only what a person performs by hand.

#### Scenario: An agent drives the full authoring loop without a person's input
- **WHEN** an agent runs `uze agent market create`, then `uze agent plugin create`, then `uze agent plugin check`, providing all arguments up front
- **THEN** each command performs its one step and exits zero with a summary an agent can parse, and no command ever waits for interactive input

#### Scenario: Authoring verbs stay off the person's help surface
- **WHEN** a person runs `uze --help` or `uze agent --help`
- **THEN** the authoring verbs are not listed; they are reachable by following the `uze:author` Skill, and no person-facing alias of them exists — browsing what a marketplace offers is `uze market`'s answer, not a second authoring spelling

### Requirement: The authoring verbs are documented for every agent
The authoring verbs SHALL be documented by the `uze:author` Skill, which the
official plugin delivers natively to every harness, so an agent reaches them
whether or not the workspace launched it. UZE SHALL NOT document them in a
project's files. None of the authoring verbs SHALL require an agent the
workspace launched.

#### Scenario: A project without a workspace policy documents authoring
- **WHEN** a project that declares no workspace policy reconciles its context
- **THEN** its `AGENTS.md` carries no text about the authoring verbs

#### Scenario: An agent started by hand authors a plugin
- **WHEN** an agent a person started by hand is asked to create a plugin and follows the `uze:author` Skill
- **THEN** every verb it names runs without asking for a launched agent

### Requirement: Marketplace scaffold creates a Git repository and registers it linked
The system SHALL, for `uze agent market create <name> [--at <dir>] [--description <text>]`, create a marketplace at the named directory: a `marketplace.json` with the given name, description and owner, an empty `plugins/` tree, a Git repository initialized with an initial commit (through the `uze-git` transport), and the marketplace registered in the machine registry with its source pointing at that directory **and linked to it**, so installs read the author's working tree from the first moment.

#### Scenario: Create a marketplace in one step
- **WHEN** an agent runs `uze agent market create tools --at ~/dev/tool-market --description "My tools"`
- **THEN** `~/dev/tool-market` is a Git repository containing `marketplace.json` and `plugins/`, an initial commit exists, and `uze market list` shows `tools` registered from that path and linked to it

#### Scenario: The scaffolded marketplace delivers uncommitted work
- **WHEN** the agent scaffolds a plugin into the linked marketplace and installs `<plugin>@tools` from that marketplace (machine scope) before any second commit
- **THEN** the install acquires the plugin's working-tree content, including files not yet committed

#### Scenario: Create refuses to collide with an existing name or directory
- **WHEN** the requested name is already registered, or the target directory exists and is not an empty directory
- **THEN** the command fails with a reason naming which precondition failed, and writes nothing

#### Scenario: A standalone marketplace is selected by naming its directory
- **WHEN** the agent already has a marketplace and passes `--market <name>` to a plugin-authoring verb
- **THEN** the verb resolves the name against the machine registry's own answer and fails with a clear reason when the name is unknown; no new verb exists to "select" a marketplace

### Requirement: A local marketplace is the project itself
With `--local`, the marketplace the verb creates is the project the command runs in: `marketplace.json` at the project root and the plugins in `--plugins-dir` (default `plugins/`), exactly the layout this repository itself is one in. The project's own repository SHALL be the marketplace's repository — the scaffold SHALL NOT initialize a repository, make a commit, or write any Git state; the project's own commit flow carries the bytes.

#### Scenario: A project becomes its own marketplace
- **WHEN** an agent runs `uze agent market create tools --local` inside a project
- **THEN** the project root carries `marketplace.json` (named `tools`) and `plugins/`, no commit was made by the scaffold, and `uze market list` answers for `tools`, linked to the project root

#### Scenario: The local marketplace delivers the project's working tree
- **WHEN** a plugin is scaffolded into the local marketplace and installed before the project commits anything
- **THEN** the install acquires the working-tree content, because the link reads the checkout, not history

### Requirement: A local marketplace is refused where it cannot be the project
A project that already carries a `marketplace.json` SHALL be refused with its name and the direction to add the plugin directly. `--plugins-dir` SHALL be confined to the project (same name rule as a package id). Running `--local` outside any project SHALL fail naming the frontier choice.

#### Scenario: A plugins directory outside the project is refused
- **WHEN** `uze agent market create tools --local --plugins-dir ../elsewhere` runs inside a project
- **THEN** the verb fails and writes nothing

#### Scenario: Outside any project
- **WHEN** `uze agent market create tools --local` runs where no project is found
- **THEN** the verb fails naming the frontier choice and writes nothing

#### Scenario: A project that is already a marketplace is refused, not extended
- **WHEN** `uze agent market create <name> --local` runs where `marketplace.json` already exists
- **THEN** the verb fails naming the existing marketplace and directing to `uze agent plugin create` instead

### Requirement: Plugin scaffold produces an installable plugin inside a marketplace
The system SHALL, for `uze agent plugin create <name> --market <name> [--description <text>] [--category <word>] [--hook] [--mcp]`, create `plugins/<plugin-name>/` inside the marketplace's checkout with: a `plugin.json` (name, description), a `skills/<skill-name>/SKILL.md` whose frontmatter carries the canonical `invoke: {model, user}` policy block, the optional capability file for each flag, and the matching `plugins[]` entry added to the marketplace's `marketplace.json`.

#### Scenario: Default scaffold is a skill plugin
- **WHEN** an agent runs `uze agent plugin create greet --market tools --description "Says hello"`
- **THEN** `plugins/greet/` exists with `plugin.json` and `skills/greet/SKILL.md`, the marketplace manifest names `greet → ./plugins/greet`, and the plugin is installable

#### Scenario: The entry the scaffold adds
- **WHEN** an agent runs `uze agent plugin create greet --market tools --category productivity`
- **THEN** the `greet` entry added to `marketplace.json` carries the plugin's `name`, `source` and `category`; without `--category` it carries `name` and `source` only

#### Scenario: Capability flags extend the scaffold
- **WHEN** the agent passes `--hook --mcp`
- **THEN** the scaffolded plugin additionally carries a `hooks.json` with one handler stub obeying the `HOOK_*`/exit-code contract and an `mcp.json` with one server stub, and `check` passes

#### Scenario: The instructions flag adds an instruction resource
- **WHEN** the agent passes `--instructions`
- **THEN** the command fails and names `--rules` with an `always_on` rule as the way a plugin speaks to every agent of a declaring project

### Requirement: A scaffolded plugin's description lives in its plugin.json
The description SHALL be written to `plugin.json` only.

#### Scenario: The description has one home
- **WHEN** an agent runs `uze agent plugin create greet --market tools --description "Says hello" --category productivity`
- **THEN** `plugins/greet/plugin.json` carries `"description": "Says hello"`, and the `greet` entry in `marketplace.json` carries `category` but no `description`

### Requirement: A plugin scaffold documents its files and overwrites nothing
Every scaffolded file SHALL carry commented documentation explaining its fields, and the scaffold SHALL refuse to overwrite an existing plugin of the same name.

#### Scenario: Scaffolded files explain themselves
- **WHEN** an agent scaffolds a plugin with every capability flag
- **THEN** each file written carries comments explaining its fields

#### Scenario: Scaffold never overwrites
- **WHEN** `plugins/<name>/` already exists in the marketplace
- **THEN** the command fails naming the existing plugin and writes nothing into it

### Requirement: Check validates authored plugins and marketplaces offline
The system SHALL, for `uze agent plugin check <path>` and `uze agent market check <path>`, validate the authored artifact without touching the Store, any harness or the network, and report every finding, including manifest parse errors, a plugin or marketplace name outside the name rule (with the corrected name), and absolute or `..`-shaped path references. A clean artifact SHALL exit zero; any finding SHALL exit non-zero with the reasons on the answer.

#### Scenario: A plugin that would fail at install fails check first
- **WHEN** an authored plugin's `plugin.json` names it `-starts-with-dash` and the agent runs `uze agent plugin check` on its directory
- **THEN** the command exits non-zero and names the invalid package name, before any install was attempted

#### Scenario: A clean authored plugin passes
- **WHEN** the agent scaffolds a plugin with `--hook --mcp` and runs `uze agent plugin check` on it
- **THEN** the command exits zero and reports what the plugin would deliver (one skill, one hook group, one MCP server)

#### Scenario: A plugin still shipping AGENTS.md
- **WHEN** a plugin carries an `AGENTS.md` at its root and the agent runs `uze agent plugin check` on it
- **THEN** the command reports that the file is not delivered and names an `always_on` rule as its replacement

### Requirement: Check holds each capability file to its contract
A check SHALL also report a `SKILL.md` missing required frontmatter, carrying a `name` that is missing, outside the name rule or different from the skill's directory, or carrying a malformed invocation policy; a `hooks.json` violating the handler contract (timeout bounds, deny exit code semantics); and a malformed `mcp.json`.

#### Scenario: A skill a harness would refuse by name
- **WHEN** a plugin's `skills/greet/SKILL.md` carries `name: hello`, `name: Greet_Skill`, or no `name`
- **THEN** `uze agent plugin check` exits non-zero and the finding says which, with the corrected name or the directory the name must equal

#### Scenario: A hook timeout out of bounds
- **WHEN** a plugin's `hooks.json` declares a handler timeout outside the allowed range
- **THEN** `uze agent plugin check` exits non-zero and names the handler and the bound

### Requirement: A marketplace check covers its entries and their plugins
A marketplace check SHALL also report each `plugins[]` entry whose `name` is outside the name rule, whose `source` does not resolve inside the marketplace or whose plugin fails its own check.

#### Scenario: A marketplace check covers its plugins
- **WHEN** the agent runs `uze agent market check` on a scaffolded marketplace whose one plugin has an invalid `hooks.json`
- **THEN** the command exits non-zero and the answer locates the finding in that plugin

#### Scenario: An entry whose source leaves the marketplace
- **WHEN** a `plugins[]` entry's `source` resolves outside the marketplace
- **THEN** `uze agent market check` exits non-zero naming the entry

### Requirement: A marketplace check warns on a describing field left on an entry
A marketplace check SHALL also warn, without failing, on each `plugins[]` entry that carries `description` or `keywords`, naming the entry, the field and the one action that resolves it: move it to the plugin's `plugin.json` when that file lacks the field, delete it when `plugin.json` already carries the same value, or keep one of the two in `plugin.json` when the values differ.

#### Scenario: A describing field left on an entry is moved
- **WHEN** the `greet` entry carries `"description": "Says hello"` and `plugins/greet/plugin.json` carries no `description`
- **THEN** `uze agent market check` exits zero and warns that `greet`'s `description` is not read and belongs in `plugins/greet/plugin.json`

#### Scenario: A duplicated describing field is deleted
- **WHEN** the `greet` entry and `plugins/greet/plugin.json` carry the same `description`
- **THEN** the warning says to delete it from the entry, since `plugin.json` already says the same

#### Scenario: Two different values are reconciled by hand
- **WHEN** the `greet` entry's `keywords` differ from those in `plugins/greet/plugin.json`
- **THEN** the warning names both, says the `plugin.json` value is the one shown, and asks to keep one of the two there and delete the entry's

### Requirement: The authoring loop ships as a Skill
The system SHALL ship the guided authoring script as a Skill in the official plugin (`plugins/uze/skills/author/SKILL.md`), whose frontmatter carries the canonical invocation policy permitting both model and user invocation, and whose body teaches the loop: marketplace create or select, plugin scaffold, capability flags, `check` before `install`, installing from the linked marketplace, iterating, and publishing by pushing the marketplace repository.

#### Scenario: An agent asked to create a plugin finds the guided script
- **WHEN** a person asks an agent with the official plugin installed to create a plugin for them
- **THEN** the agent has the `uze:author` Skill available and can invoke it (by policy, both model-triggered and user-triggered invocation are permitted)

#### Scenario: The Skill passes its own validation
- **WHEN** the official plugin is checked as any authored plugin
- **THEN** the `author` Skill's frontmatter (name, description, invocation policy) validates against the canonical Skill requirements

### Requirement: The authoring Skill rides the official plugin's normal delivery
The authoring Skill SHALL be delivered by the official plugin's normal Skill delivery — no integration change.

#### Scenario: Delivered like any other Skill
- **WHEN** the official plugin is installed on a detected harness
- **THEN** the `author` Skill reaches that harness by the same route as the plugin's other Skills, with nothing in any integration specific to it

### Requirement: Authoring verbs are classified and cheap
The system SHALL classify every new authoring leaf command in `command_performance.rs` as `Budgeted` (scaffold verbs are bounded file writes plus at most one Git commit; check verbs are read-only) or `JustifiedSlow` with a stated reason.

#### Scenario: An unclassified authoring command fails the suite
- **WHEN** an authoring leaf command is added without a performance classification
- **THEN** `cargo test` fails naming the command, as with every other leaf

### Requirement: Scaffolds refuse a name outside the rule
The system SHALL refuse `uze agent market create <name>` and
`uze agent plugin create <name>` when the name is not lowercase kebab-case
of at most 64 characters (see the `plugin` capability), before writing
anything, and the refusal SHALL name the corrected name when one can be
derived.

#### Scenario: A plugin named in another style
- **WHEN** the agent runs `uze agent plugin create My_Plugin --market tools`
- **THEN** the command fails, says `try \`my-plugin\``, and writes no file
