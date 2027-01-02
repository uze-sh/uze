## ADDED Requirements

### Requirement: Overview reports the project's state from its declaration and the Store
The system SHALL report the workspace project half as semantic states, not file facts: `Environment` ∈ {NotConfigured, Invalid, InstallRequired, Ready}, `Context` ∈ {None, Ready, Issue}, and a `Plugins` quantity. The state SHALL be computed by the Application layer; the TUI SHALL render it verbatim and never re-derive it from the declaration's bytes.

#### Scenario: Plain directory
- **WHEN** the cwd declares no plugin and holds no `marketplace.json`
- **THEN** Environment is `NotConfigured`, Context is `None`, Plugins shows none, and no MARKETPLACE column is rendered

#### Scenario: AGENTS.md only
- **WHEN** the cwd contains `AGENTS.md` and no anchors
- **THEN** Environment is `NotConfigured` and Context is `Ready`

#### Scenario: Valid declaration, everything installed
- **WHEN** the declaration parses and every declared plugin is installed in the Store
- **THEN** Environment is `Ready` and Plugins shows the installed quantity with no warning indicator

#### Scenario: Valid declaration, nothing installed
- **WHEN** the declaration parses and no declared plugin is installed
- **THEN** Environment is `InstallRequired` and Plugins shows a `! 0/N installed` divergence

#### Scenario: Valid declaration, partially installed
- **WHEN** the declaration parses and some declared plugins are missing
- **THEN** Environment is `InstallRequired` and only the missing plugins are reported as missing

#### Scenario: Malformed declaration
- **WHEN** a declaration exists but cannot be parsed
- **THEN** Environment is `Invalid`, Plugins is unknown, and `Ready` is never emitted

#### Scenario: Ready is never emitted with a known unsatisfied requirement
- **WHEN** any declared plugin is missing from the Store
- **THEN** Environment SHALL NOT be `Ready`

## MODIFIED Requirements

### Requirement: Overview mixes project and marketplace contextually
The system SHALL show PROJECT and/or MARKETPLACE blocks based on the workspace kind: consumer → PROJECT only, marketplace → MARKETPLACE only, both anchors → both blocks, neither → the PROJECT three-row empty state. The blocks SHALL always render vertically (PROJECT above MARKETPLACE), never side-by-side. The empty state SHALL be compact (no verbose onboarding).

#### Scenario: Hybrid workspace
- **WHEN** the workspace root holds both a declaration of plugins and `marketplace.json`
- **THEN** both blocks are rendered, each with its own honest state, PROJECT above MARKETPLACE

#### Scenario: Marketplace-only workspace hides PROJECT
- **WHEN** only `marketplace.json` exists
- **THEN** no PROJECT column is rendered

#### Scenario: Nested workspace nearest anchor wins
- **WHEN** the cwd is inside a nested consumer under a marketplace root
- **THEN** the consumer state is reported for the nearest anchor

## REMOVED Requirements

### Requirement: Overview reports semantic project state
**Reason**: Its states were read from `agents.lock`, which no longer exists.
**Migration**: None for a person: the same states are reported from the declaration and the Store, as the requirement above says.
