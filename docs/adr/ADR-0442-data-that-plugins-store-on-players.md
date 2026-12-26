# ADR-0442. Data that plugins store on players is in the player file

## Context

Plugins need values that are saved with a player and reachable while the player is away. Keys, values, sharing and limits are those of [ADR-0424](ADR-0424-data-that-plugins-store.md).

## Decision

- The values are kept under `orewyn:data` in `players/data/<uuid>.dat` of the default world. A save of the player keeps keys it does not know. Vanilla ignores the key and drops it when it saves the player. Removing the file removes the values.
- A player is named by UUID, and a UUID that does not parse is refused. A plugin reads and writes the values whether the player is online or not.
- A write needs a player who is online or has a file. orewyn makes no file for a UUID that was never here, because vanilla would load it as a player at `0 0 0`. A new online player is saved first.
- Writes apply at the end of the tick, one write of the file for each player. A read takes the file as it is.
- An instance that keeps no players refuses both. A read-only world keeps what it had.
- The permissions are those of `host:data/read` and `write`, and the default grants nothing.

## Consequences

- A plugin with `host:data/read` can read what other plugins stored on any player who was ever here.
- In a cluster, plugins read the stored values of online players only ([ADR-0458](ADR-0458-a-game-instance-holds-its-players.md)).
- Each call reads the player file on the tick thread.
