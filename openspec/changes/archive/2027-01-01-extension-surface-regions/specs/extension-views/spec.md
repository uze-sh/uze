## MODIFIED Requirements

### Requirement: Surfaces occupy a view, a sidebar section or a drawer
A surface SHALL declare the slot `view` (full frame), `section` (collapsible
sidebar block) or `drawer` (docked right of the agent area, opened by a
gesture, covering no pane cell). The host SHALL own the geometry, fold a
section that does not fit, and head a `view` and a `drawer` by a header row
no body can cover, holding the surface's title unless its view's `header`
replaces or hides it (see `extension-surface-regions`). Other slots SHALL be
refused as not supported by this version.

#### Scenario: A section joins the sidebar
- **WHEN** an enabled extension declares a `section` surface
- **THEN** the sidebar shows it as a collapsible block titled by the extension, drawn from its view

#### Scenario: A full-frame surface is attributed
- **WHEN** an extension's `view` is open
- **THEN** a row holding the title its manifest gives it is drawn by the host and no part of the view covers it

#### Scenario: The pane narrows while a drawer is open
- **WHEN** the operator opens an extension's `drawer` from its button or key
- **THEN** the agent's pane, and its terminal, narrow by the drawer's column, and return to their width when it closes

#### Scenario: A drawer stays open while the operator types
- **WHEN** a `drawer` is open and the operator types into the agent's pane
- **THEN** the keystrokes reach the agent and the drawer stays open beside it
