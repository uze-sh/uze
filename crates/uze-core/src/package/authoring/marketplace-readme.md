# <marketplace name>

A marketplace of plugins for coding agents (skills, portable hooks, MCP
servers, rules) and of extensions for the uze workspace. uze reads this repository through its own
registry — the same files every harness's mechanism is generated from.

    uze market add <this directory>
    uze add <plugin>@<this market>

The `plugins/` tree holds one directory per plugin, each with a
`plugin.json` naming it and whatever capabilities it carries. `uze add -m
<plugin>@<this market>` delivers it; editing the files is what an update
re-reads.

The `extensions/` tree, when there is one, holds one directory per extension,
each with an `extension.kdl`. They are installed from the Marketplace in
`uze workspace`.
