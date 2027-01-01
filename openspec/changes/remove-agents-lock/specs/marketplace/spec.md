## MODIFIED Requirements

### Requirement: A Git marketplace is cached as a repository, and acquired from it

A marketplace registered from a Git source SHALL be kept under the cache
tier as a repository rather than as a copied file tree, cloned without blobs
so that every commit and tree is present and file content is fetched only
for what is checked out.

A source that does not support the filter SHALL still work, and a checkout
pinned to any commit SHALL still be reachable — the repository keeps its
whole history.

#### Scenario: A pinned commit is still reachable
- **WHEN** a marketplace is declared with a commit as its `ref:` that is not
  the head of any branch
- **THEN** that commit is checked out from the cached repository
