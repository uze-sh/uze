## MODIFIED Requirements

### Requirement: By default, only the program is removed
Without `--purge`, uninstall SHALL remove the binary, the workspace links into
`$UZE_HOME` and the generated, remembered and shim directories. It SHALL keep
the package sources, the vendor stores, the records and the operator's
authored files, the solutions among them, and say where those are. Every delivered plugin then keeps working, and a reinstalled
UZE resumes with no network and no new delivery. Its report SHALL say how to
remove every trace later.

#### Scenario: Default uninstall
- **WHEN** `uze uninstall --yes` completes
- **THEN** every harness still loads every UZE-delivered plugin, and its hooks and rules still run
- **AND** `$UZE_HOME` holds only `sources/`, `store/`, `state/` and the authored files

#### Scenario: Reinstalled
- **WHEN** UZE is installed again after a default uninstall, offline
- **THEN** `uze status -m` lists every delivered plugin as installed, and no harness is delivered to again

### Requirement: The installers delegate to uninstall
The installers' uninstall option SHALL run `uze uninstall` with the same
choice of mode when the binary is present. Otherwise it SHALL remove only
what the installer placed, and say how to remove the rest. It SHALL NOT
delete `$UZE_HOME` itself. A purge UZE refuses SHALL be refused by them, with
its message and a non-zero exit.

#### Scenario: Windows installer purge
- **WHEN** `install.ps1 -Uninstall -Purge` runs with `uze` installed
- **THEN** it runs `uze uninstall --yes --purge`, and every delivered plugin is detached before `$UZE_HOME` is removed

#### Scenario: A purge that is refused
- **WHEN** `install.sh --uninstall --purge` runs with work in a solution that was not pushed
- **THEN** it shows what `uze uninstall` refused and the command that forces it, and exits non-zero

### Requirement: Purge removes every trace by receipt
With `--purge`, uninstall SHALL detach every receipt whose artifact still
matches, removing each harness's readers before the material they read,
and SHALL then remove `$UZE_HOME`. It SHALL first stop, with nothing detached,
where a solution holds what nobody else has, unless `--force` is given. An artifact that drifted, conflicts or
cannot be inspected, or a registration whose vendor CLI is missing, SHALL be
left and listed.

#### Scenario: Everything matches
- **WHEN** `uze uninstall --yes --purge` runs where nothing UZE wrote was edited
- **THEN** no harness configuration or discovery file names `$UZE_HOME`, and `$UZE_HOME` is gone
- **AND** the vendor registries list no UZE marketplace, plugin or MCP entry, and Codex's configuration holds no entry for a UZE plugin

#### Scenario: The operator's Codex hooks keep their trust
- **WHEN** the operator has trusted Codex hooks of their own and purge removes UZE's
- **THEN** each of the operator's hooks is still trusted

#### Scenario: An edited skill
- **WHEN** a delivered skill directory was edited by hand
- **THEN** purge leaves it, lists its path, and removes everything else

#### Scenario: Interrupted on OpenCode
- **WHEN** a purge is interrupted while detaching OpenCode
- **THEN** OpenCode either still runs `uze.ts` with all its documents, or no longer loads `uze.ts`

#### Scenario: A vendor CLI is gone
- **WHEN** the Codex binary was removed before a purge
- **THEN** Codex's registrations are listed as left, and its files are not edited by hand

#### Scenario: Work in a solution
- **WHEN** `uze uninstall --yes --purge` runs with a solution holding a commit that was not pushed
- **THEN** it exits non-zero naming it and `--force`, and no harness lost a plugin
