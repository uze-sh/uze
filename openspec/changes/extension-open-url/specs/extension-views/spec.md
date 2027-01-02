## MODIFIED Requirements

### Requirement: Nothing an extension supplies reaches the terminal unsanitized
Every string from a manifest, view or fixture SHALL be stripped of control,
format, zero-width, tag and bidirectional override characters after escapes
are decoded, and bounded in display width, before it is drawn. The one escape
sequence a view's content leads to, a link's, SHALL be written by the host
from an address it judged (see `extension-links`).

#### Scenario: An escape sequence is drawn inert
- **WHEN** a fixture holds a name `"\u001b]52;c;ZXZpbA==\u0007build"`
- **THEN** the surface shows `build` and the clipboard is unchanged

#### Scenario: A hyperlink sequence in data is not a link
- **WHEN** a fixture's text holds an OSC 8 sequence around a word
- **THEN** the word is drawn as plain text and the terminal is given no hyperlink
