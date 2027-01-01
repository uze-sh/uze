## MODIFIED Requirements

### Requirement: A linked source keeps the build's identity and unlinking restores it
While a marketplace is linked to a checkout, each of its packages' builds
SHALL keep its place, selector, enablement and receipts, SHALL record that
its source is linked, and SHALL be rendered again when the checkout changes.
After unlinking, the next resolution SHALL render each build again from the
commit installed before the link.

#### Scenario: An edit while linked
- **WHEN** a file changes in the linked checkout
- **THEN** the package's build is rendered again in place, and the harness still lists the same plugin, enabled as before

#### Scenario: Unlinking offline
- **WHEN** the marketplace is unlinked with no network, and its cached clone holds that commit's blobs
- **THEN** the next resolution renders the build again from that commit, and no project file changes
