## MODIFIED Requirements

### Requirement: UZE writes only the declaration and agnostic artifacts into a project
Into a project's checkout UZE SHALL write only the declaration the operator
asked for (`agents.yaml`) and agnostic artifacts: files in an
open format, under a namespace UZE owns, that a harness reads without UZE.
Anything else UZE has to tell an agent SHALL reach it through the launch.

#### Scenario: Installing a project writes only what it owns
- **WHEN** `uze install` runs in a project that declares plugins, one of them shipping rules
- **THEN** the only files it creates or changes in the checkout are the plugin's rules namespace under `.agents/rules/` and the `.agents/rules.json` that registers it

#### Scenario: Launching an agent writes nothing into the checkout
- **WHEN** the workspace launches an agent in a project that declares a workspace policy
- **THEN** no tracked file of the project's checkout is created or changed by UZE, apart from what the project's own declared `setup` and `link` commands do
