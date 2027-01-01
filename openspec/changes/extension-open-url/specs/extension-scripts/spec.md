## ADDED Requirements

### Requirement: A host to request is granted as it is reached
A `net:<host>` grant whose every label is a number SHALL be accepted only as an
IPv4 address of four decimal parts. Any other number SHALL be refused by the
check at its line, with what to write instead. A name with a label that is not
a number, `localhost` and a single label SHALL be accepted as before.

#### Scenario: An address in four decimal parts
- **WHEN** a manifest wants `net:127.0.0.1`
- **THEN** the check accepts it

#### Scenario: Another spelling of an address
- **WHEN** a manifest wants `net:127.1`, `net:0x7f.0.0.1` or `net:2130706433`
- **THEN** the check refuses it at that line and asks for four decimal parts
