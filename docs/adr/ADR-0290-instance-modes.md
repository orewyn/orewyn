# ADR-0290. One binary runs every instance mode

## Context

A cluster has proxy instances, which hold the player connections, game instances, which run worlds, and a service instance, which keeps shared data.

## Decision

- The key `mode` is `standalone` (the default), `proxy`, `game` or `service` ([ADR-0299](ADR-0299-service-instance-and-its-storage.md)). One binary, `orewyn`, runs them all, so an admin installs one file.
- A proxy dials the game instances of `cluster.games`, and dials again when a link ends. A game instance listens on `cluster.listen`, on loopback by default, and gives a link to proxies of its cluster only. One side dials, so a proxy can be added without a change to any game instance.
- A game instance binds no game port and runs no Java protocol code. A proxy starts no world.
- A listener that a mode does not open is refused in the config, not ignored.

## Consequences

The default binary holds the code of the Java protocol also on a game instance; the game build leaves it out ([ADR-0385](ADR-0385-game-build.md)).
