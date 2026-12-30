# ADR-3413. The commands that Orewyn provides

## Context

[ADR-0554](ADR-0554-orewyn-is-only-the-core.md) and [ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md) keep the commands that operate an instance in the core, because an instance without plugins must still be run. The owner wants Orewyn to provide `/version` and what belongs to the proxy, and no other command.

## Decision

- `/version` is the only command of an instance, and a plugin may replace it ([ADR-3187](ADR-3187-plugins-may-replace-the-version-command.md)).
- The proxy provides `/instance`, which moves players between instances, and `/proxy-version`, which shows what the proxy runs. No standalone or game instance has them.
- No other command is added to Orewyn.
- Vanilla's commands are Fallow's, also those that operate an instance: `help`, `list`, `stop`, `op`, `deop`, `kick`, the bans and the whitelist, `save-*`, `setidletimeout` and `transfer`.
- `backup`, `pregenerate` and `profiler` are no commands of Orewyn or Fallow. What they did stays as calls for plugins.
- Orewyn keeps what commands stand on: the registry, permissions, argument types and selectors, the console and RCON, the access lists and their check at login, saving, backups, pregeneration and the profiler. Plugins reach each of them through a call with a permission.
- Changing operators, bans or the whitelist is a permission of its own, because it can make anyone an operator.
- An admin can turn off every command, of Orewyn, Fallow or another plugin. A command that is off is never registered: it is in no command tree, completion or help, and nothing runs it.
- A plugin may take every command name.
- A built-in command that goes to Fallow stays, with fixes for its bugs, until Fallow passes the same tests. Then it is removed.

## Consequences

- An instance without plugins is run without commands: Ctrl+C or `SIGTERM` stops it, the config sets the time of backups, and the vanilla files and the management protocol hold operators, bans and the whitelist.
- RCON and the console of such an instance answer only `version`.
- Starting a backup, a pregeneration or the profiler by hand needs a plugin that calls them.
- An admin who upgrades past the removal installs a plugin to keep the vanilla commands, so the removal is a breaking change.
- The proxy reads command lines and checks who may run them.
- The tests of Orewyn cannot arrange a scene with a built-in command.
