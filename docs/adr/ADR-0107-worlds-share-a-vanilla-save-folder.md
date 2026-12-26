# ADR-0107. Worlds of different dimension types share a save folder

## Context

A vanilla save holds the overworld, the Nether and the End in one folder, and in orewyn each is a world.

## Decision

- Worlds with different dimension types can have the same `path`. Two worlds with the same storage, path and type are refused.
- `vanilla:anvil` uses `dimensions/<namespace>/<name>/` for the chunks of the world's type and holds one session lock for each folder.
- The worlds share the seed of the save. The spawn point of `level.dat` belongs to the overworld: another dimension neither reads nor sets it, and overworlds open first.

## Consequences

A save made without an overworld has the default spawn point in `level.dat`.
