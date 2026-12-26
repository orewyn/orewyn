# ADR-0610. A plugin reads who is online, and the seed and age of a world

## Context

Commands such as `/say`, `/seed` and `/time query gametime` need every player, the seed and the ticks a world has run. A list kept from join events is lost on a hot reload.

## Decision

- `host:players/state` `online` gives every player of the instance as packed handles, since a contract cannot return a list of handles.
- `host:worlds/read` `seed` and `game-time` give the seed of a world and the ticks it has run.

## Consequences

A plugin with `host:worlds/read` can read the seed, from which terrain and ores can be worked out. An admin who does not want that does not grant it.
