# ADR-0566. A plugin takes the name of a vanilla command

## Context

Vanilla commands that change a game move into plugins, which have to use vanilla's names without a prefix.

## Decision

- Only the commands that operate the instance are reserved: `help`, `list`, `stop`, `op`, `deop`, `kick`, the bans and the whitelist, `save-*`, `backup`, `pregenerate`, `profiler`, `instance`, `transfer` and `setidletimeout`.
- A plugin's command with another built-in name replaces the built-in one, for players, the console, signs, `execute` and functions. It gets the built-in's other names, such as `tp`, unless a plugin takes them too.
- A plugin that writes `execute <chain:text>` gives its clients the tree of vanilla's `execute`.
- When the plugin is turned off, the built-in command answers again.

## Consequences

An admin who installs a plugin with a vanilla name gets the plugin's command, with the plugin's levels, without a setting. Two plugins with one name stop the start.
