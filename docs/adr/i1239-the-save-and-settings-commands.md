# i1239. The save and settings commands

Status: accepted

## Context

Admins and their scripts run vanilla's `save-off`, `save-all flush` and `save-on` around a copy of the world, and `setidletimeout` and `defaultgamemode` to change two settings. The live settings behind them exist ([ADR i0406](i0406-change-settings-and-rules-while-running.md)).

## Decision

- The commands have vanilla's names, levels and messages.
- `save-all` saves on the tick before the next command runs, so `flush` is taken and changes nothing.
- `save-off`, `save-on`, `setidletimeout` and `defaultgamemode` change the live settings. As every live setting, the value lasts until the instance stops; vanilla writes the last two to disk.
- A game instance has no `setidletimeout`: its proxy holds the players' connections and the key.

## Consequences

- A script written for a vanilla server runs unchanged over RCON.
- `save-all` holds the tick while it writes. Upgrade path: saves off the tick ([issue 318](https://github.com/orewyn/orewyn/issues/318)), after which only `flush` waits.
