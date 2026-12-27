# ADR-0685. A default game mode that was set is kept

## Context

A plugin that sets the game mode of new players expects the next player to have it, also after a restart. [ADR-0495](ADR-0495-the-save-and-settings-commands.md) kept what `/defaultgamemode` set until the instance stops, and orewyn never writes its config file ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)).

## Decision

- `/defaultgamemode` and `set-default-game-mode` write the mode to `data/orewyn/default_game_mode.dat` in the save of the default world. This replaces that part of ADR-0495 for `defaultgamemode`; `setidletimeout` is unchanged.
- At the start, a saved mode replaces the config's `gamemode`.
- The `GameType` of `level.dat` is not read: every vanilla save has one, so it would always hide the config.
- The management protocol's `serversettings/game_mode/set` keeps ADR-0317: it lasts until the instance stops.

## Consequences

After a command or a plugin set the mode, an edit of `gamemode` has no effect until the file is deleted. A default world that is not stored in a folder (`vanilla:anvil`, `linear:storage`), or a read-only one, keeps nothing. A recording names the saved mode it started with, so a replay does too.
