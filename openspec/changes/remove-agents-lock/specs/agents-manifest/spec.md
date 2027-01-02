## ADDED Requirements

### Requirement: The manifest is the whole declaration
`agents.yaml` SHALL hold everything a person decides about a project's
agent environment — which marketplaces it draws from, which plugins it
wants, and its isolation policy — and SHALL be the only file UZE asks a
person to write.

#### Scenario: A clone holds the whole declaration
- **WHEN** a person clones a project that commits `agents.yaml`
- **THEN** `uze install` needs nothing else from the project to know every
  marketplace, plugin and policy it declares

### Requirement: The manifest declares intent, never what was resolved
A declaration SHALL NOT carry a resolved revision, a version or an integrity
value, and a manifest carrying one SHALL be reported by name. The one way it
says which revision it wants is a marketplace's `ref:`.

#### Scenario: A resolved field in the manifest is rejected
- **WHEN** a manifest entry carries a `revision` or `integrity` field
- **THEN** the manifest is reported as malformed, naming the field and
  `ref:` as the pin that exists

### Requirement: The manifest alone anchors a consumer workspace
Workspace detection SHALL treat `agents.yaml` as the consumer anchor, so a
project that has declared an environment but never installed it is still a
workspace, and an `agents.lock` an earlier release left anchors nothing.

#### Scenario: A manifest is a consumer workspace
- **WHEN** a directory contains `agents.yaml`
- **THEN** it is detected as a consumer workspace rooted at that directory

#### Scenario: A leftover lock alone
- **WHEN** a directory contains `agents.lock` and no `agents.yaml`
- **THEN** it is not detected as a consumer workspace

## MODIFIED Requirements

### Requirement: A declaration that cannot be honored is refused, not accepted and ignored
The manifest SHALL refuse a field UZE does not act on, naming what does
carry the meaning instead. A plugin version SHALL be refused for as long
as nothing in a plugin or a marketplace catalog declares one.

#### Scenario: A cap of zero is refused rather than honored
- **WHEN** a manifest declares `workspace.slots: 0`
- **THEN** the manifest is reported as malformed, saying it would refuse
  every checkout, rather than loading a policy under which no isolated
  work can ever start

#### Scenario: A version is answered with what UZE can pin
- **WHEN** a plugin entry declares a `version:`
- **THEN** the manifest is reported as malformed, saying UZE does not
  resolve plugin versions yet and naming `ref:` as the pin that exists

## REMOVED Requirements

### Requirement: The manifest declares intent, never resolution
**Reason**: It sent what was resolved to `agents.lock`, which no longer exists.
**Migration**: None: the same fields are still refused, and the message names `ref:`.

### Requirement: The manifest anchors a consumer workspace
**Reason**: It was worded against `agents.lock`.
**Migration**: None: the manifest anchors a workspace as before.

### Requirement: The manifest is the authored source of intent
**Reason**: It was worded against the lock, as the other half of the declaration.
**Migration**: None: `agents.yaml` still holds everything a person decides.
