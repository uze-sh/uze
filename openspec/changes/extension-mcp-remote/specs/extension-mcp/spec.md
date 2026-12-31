## MODIFIED Requirements

### Requirement: The server is the one a harness is handed
The host SHALL reach the server named by the extension's own plugin, or by
the plugin an `mcp` node names, from that plugin's `mcp.json` with
`${PLUGIN_ROOT}` resolved: started over stdio when the entry names a
command, called over HTTP when it names a `url`. It SHALL refuse a server
the plugin does not deliver or a plugin not installed.

#### Scenario: A server of another plugin
- **WHEN** an extension declares `mcp "rtc" plugin="tracker@acme"` and that plugin is installed
- **THEN** calls to `rtc` reach the server `tracker@acme` delivers

#### Scenario: A remote entry
- **WHEN** a plugin's `mcp.json` declares `gitlab` with `url` `https://gitlab.com/api/v4/mcp` and its extension calls a granted tool of `gitlab`
- **THEN** the call is sent to that URL and no process of the plugin is started
