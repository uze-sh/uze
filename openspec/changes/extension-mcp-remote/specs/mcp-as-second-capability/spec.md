## MODIFIED Requirements

### Requirement: MCP attachment is generated harness configuration, not filesystem discovery
The system SHALL attach an MCP server by producing the harness's own
configuration entry through its documented management surface, distinct from
the symlinks used for Agent Skills. The entry SHALL reference the UZE
store's copy of a server the package carries, the URL of a remote one, or
`uze agent mcp` where the operator sends a remote one through UZE, and SHALL
NOT duplicate the server as a second permanent installation.

#### Scenario: Same package, two different generated configurations
- **WHEN** the same UZE-store MCP resource is attached to both Claude Code
  and Codex
- **THEN** each harness receives its own native configuration entry
- **AND THEN** both entries reference the same underlying UZE-store-owned
  server executable

#### Scenario: A remote server through UZE
- **WHEN** the operator sends a remote server through UZE
- **THEN** each harness's entry runs `uze agent mcp` for it in place of the URL

### Requirement: No literal secret is written by UZE into generated configuration
The system SHALL NOT write a literal secret value into any configuration
file or CLI invocation it generates for an MCP server. Where a server needs
a credential, the entry MAY name an environment variable through the
harness's own mechanism, never its value. The credential of a remote server
the operator signed in to from UZE SHALL stay in the machine's secret store.

#### Scenario: Conformance fixture requires no secret
- **WHEN** the conformance MCP fixture is attached to either harness
- **THEN** its generated configuration entry contains no secret value
- **AND THEN** attachment succeeds without any credential being read by UZE

#### Scenario: An entry for a server through UZE
- **WHEN** a signed-in remote server is delivered through UZE
- **THEN** the entry names the variables of the launch's key and holds no
  value of them and no token
