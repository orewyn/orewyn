# ADR-3414. A plugin takes the name of any command

## Context

`/version` is to be the only command that Orewyn provides (#3413), so plugins must be able to take `help`, `list`, `stop`, `op` and the others that [ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md) reserves. A `help` also has to show the commands of other plugins, which a plugin could not learn.

## Decision

- No name is reserved. A plugin's command with the name of a built-in command replaces it for players, the console, RCON, signs, `execute` and functions, as ADR-0566 says for the others. The built-in command answers again when the plugin is turned off.
- `vanilla:commands` still turns off only the built-in commands that change a game.
- `host:commands/run.list` gives a plugin the commands that a source may run, those of every plugin among them, each with its aliases, description and ways. The level is bounded as that of `run`. The permission is `host:commands/run`.
- The answer comes as a message, as that of `resolve` does. A plugin gets at most 64 lists in a tick.

## Consequences

An admin who installs a plugin that takes `stop` or `op` gets the plugin's command on the console too. A signal still stops the instance. Two plugins with one name stop the start.
