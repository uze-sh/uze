## MODIFIED Requirements

### Requirement: A project that declares the plugin receives its rules in its checkout
When a project declares a plugin that ships rules, `uze <plugin>@<market>`
and `uze install` SHALL copy the rules, byte for byte, into a location under
`.agents/rules/` namespaced by the plugin's identity. They
SHALL never write into the project's own rules or another plugin's. The
copies SHALL be delivered by the project's rules route on every harness, as
the project's own rules are. No rule SHALL be written to a location a harness
reads for every project.

#### Scenario: Rules land in the declaring project only
- **WHEN** project A declares `acme-conventions@acme` and runs `uze install`, no person added the plugin, and project B on the same machine is in no solution and does not declare it
- **THEN** A's `.agents/rules/` contains the plugin's rules in the plugin's namespace
- **AND** an agent editing a matching file in B receives none of them, on any harness

#### Scenario: The project's own rule with the same file name is untouched
- **WHEN** the project already has `.agents/rules/ui.md` and the plugin ships `rules/ui.md`
- **THEN** both exist, the project's file is unchanged, and both are delivered

### Requirement: Machine-scope installation does not deliver rules
Adding a plugin for the machine SHALL deliver its other capabilities as
before and SHALL write its rules into no project and no harness's
configuration. The person who adds it is who asked for it, so its rules SHALL
be read from the installed plugin where `solution-rules` says the person's own
apply, and the report SHALL say so.

#### Scenario: Machine install reports the rules route
- **WHEN** a person adds a plugin with rules with `uze add <plugin>@<market> -m`
- **THEN** the report says its rules apply in every project outside a dots
- **AND** no `.agents/rules/` is created anywhere
