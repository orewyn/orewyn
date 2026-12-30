# ADR-3413. Version is the only command of Orewyn

## Context

[ADR-0554](ADR-0554-orewyn-is-only-the-core.md) and [ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md) keep the commands that operate an instance in the core, because an instance without plugins must still be run. The owner wants Orewyn to provide no command but `/version`.

## Decision

- `/version` is the only command that Orewyn provides, and a plugin may replace it ([ADR-3187](ADR-3187-plugins-may-replace-the-version-command.md)). No other command is added.
- Vanilla's commands are Fallow's, also those that operate an instance: `help`, `list`, `stop`, `op`, `deop`, `kick`, the bans and the whitelist, `save-*`, `setidletimeout` and `transfer`.
- Vanilla has no `backup`, `pregenerate`, `profiler` or `instance`. An example plugin of the guides provides them.
- Orewyn keeps what the commands stand on: the registry, permissions, argument types and selectors, the console and RCON, the access lists and their check at login, saving, backups, pregeneration and the profiler. Plugins reach each of them through a call with a permission.
- Changing operators, bans or the whitelist is a permission of its own, because it can make anyone an operator.
- A plugin may take every command name.
- A built-in command stays, with fixes for its bugs, until a plugin passes the same tests. Then it is removed.

## Consequences

- An instance without plugins is run without commands: Ctrl+C or `SIGTERM` stops it, the config sets the time of backups, and the vanilla files and the management protocol hold operators, bans and the whitelist.
- RCON and the console of such an instance answer only `version`.
- An admin who upgrades past the removal installs a plugin to keep the commands, so the removal is a breaking change.
- The tests of Orewyn cannot arrange a scene with a built-in command.
