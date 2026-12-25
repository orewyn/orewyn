# i1010. Data that plugins store on players is in the player file

Status: accepted

## Context

Issue [#1010](https://github.com/orewyn/orewyn/issues/1010) is the part of [#525](https://github.com/orewyn/orewyn/issues/525) about players: typed values that are saved with a player and can be reached while the player is away. The keys, values, sharing and limits are those of [ADR i0800](i0800-data-that-plugins-store.md).

## Decision

- The values are kept under `orewyn:data` in `players/data/<uuid>.dat` of the default world. A save of the player keeps the keys it does not know, so it keeps them. Vanilla ignores the key and drops it when it saves the player. Removing the file removes the values.
- A player is named by UUID. A plugin reads and writes the values whether the player is online or not.
- A write needs a player who is online or has a file. orewyn does not make a file for a UUID that was never here, because vanilla would load it as a player at `0 0 0`. A new player who is online is saved first.
- Writes apply at the end of the tick, one write of the file for each player. A read takes the file as it is.
- An instance that keeps no players refuses both. A read-only world keeps what it had.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are two functions of `host:data/read` and `write` behind the same permissions. A UUID that does not parse is refused, entries are checked as for chunks, and the file is read with the limits of the player data reader. There is no new file, listener or config key, and the default grants nothing. A plugin with `host:data/read` can read what other plugins stored on any player who was ever here, as it can on chunks.

Each call reads the player file on the tick thread, as statistics do. Keeping the values of online players in memory is the upgrade path when it shows in a profile.
