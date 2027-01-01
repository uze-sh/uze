## ADDED Requirements

### Requirement: The copies are committed, and owned by the folder they are in
The copies SHALL be ordinary project files meant to be committed. UZE SHALL
NOT add them to any ignore file. A copy's owner SHALL be derived from the
project alone: the plugin whose namespace contains it, declared by the
project. A folder of a plugin the project does not declare SHALL be named by
`uze status` and left in place.

#### Scenario: A clone without UZE still has the rules
- **WHEN** a project with committed plugin rules is cloned on a machine without UZE and opened with Antigravity
- **THEN** Antigravity applies the plugin's rules from the checkout

#### Scenario: A plugin taken out of the declaration by hand
- **WHEN** a person deletes a plugin from `agents.yaml` and runs `uze status`
- **THEN** its folder keeps its files, and is named as the rules of a plugin the project does not declare

## MODIFIED Requirements

### Requirement: A project that declares the plugin receives its rules in its checkout
When a project declares a plugin that ships rules, `uze <plugin>@<market>`
and `uze install` SHALL copy the rules, byte for byte, into a location under
`.agents/rules/` namespaced by the plugin's identity. They
SHALL never write into the project's own rules or another plugin's. The
copies SHALL be delivered by the project's rules route on every harness, as
the project's own rules are. Nothing about them SHALL be delivered to a
location a harness reads for every project.

#### Scenario: Rules land in the declaring project only
- **WHEN** project A runs `uze acme-conventions@acme` and project B on the same machine does not declare it
- **THEN** A's `.agents/rules/` contains the plugin's rules in the plugin's namespace
- **AND** an agent editing a matching file in B receives none of them, on any harness

#### Scenario: The project's own rule with the same file name is untouched
- **WHEN** the project already has `.agents/rules/ui.md` and the plugin ships `rules/ui.md`
- **THEN** both exist, the project's file is unchanged, and both are delivered

### Requirement: An edited copy is reported, never overwritten
When a copy's bytes differ from the installed plugin's rule, `uze status`
SHALL report it, naming the file. `uze install` and `uze update` SHALL
refuse to overwrite or remove a copy that differs from the plugin they
found installed, SHALL name it, and SHALL report the rest of the
operation's outcome. A copy missing from the namespace SHALL be restored by
`uze install`. A file there that the plugin does not ship SHALL be reported
and left in place.

#### Scenario: A hand edit survives install
- **WHEN** someone edits `.agents/rules/<plugin namespace>/ui.md` and runs `uze install`
- **THEN** the file keeps their edit and install reports that it differs from the installed plugin

#### Scenario: A deleted copy is restored
- **WHEN** a copy is deleted and `uze install` runs
- **THEN** the copy is restored from the installed plugin

### Requirement: Updating and removing a plugin carries its rules
`uze update <plugin>` SHALL replace the plugin's copies with its rules at the
revision it installs. That includes adding new rules and removing rules the
new revision no longer ships, after inspecting that each copy it replaces or
removes is the one the revision before it shipped. `uze remove <plugin>` in
a project SHALL remove the plugin's namespace under `.agents/rules/` after
the same inspection, and SHALL leave the plugin's machine-wide capabilities
to the rules that already govern them.

#### Scenario: An update is a reviewable diff
- **WHEN** `uze update acme-conventions` installs a revision that changes `rules/ui.md` and deletes `rules/legacy.md`
- **THEN** the working tree shows `ui.md` modified and `legacy.md` deleted in the plugin's namespace, and nothing else changed

#### Scenario: Removing the plugin removes its rules only
- **WHEN** `uze remove acme-conventions` runs in a project with its own rules and the plugin's
- **THEN** the plugin's namespace is gone and the project's own rules are unchanged

## REMOVED Requirements

### Requirement: The copies are committed and verified against the lock
**Reason**: There is no lock to verify them against.
**Migration**: Copies are compared with the plugin this machine has installed, as `plugin-convergence` says, and are not verified where it is not installed.
