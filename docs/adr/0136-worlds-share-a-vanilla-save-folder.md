# 0136. Worlds share a vanilla save folder

Status: accepted

## Context

A vanilla save holds the overworld, the Nether and the End in one folder, with one `level.dat` and one `session.lock`. In orewyn each is a world with its own config table.

## Decision

- Worlds with different dimension types can have the same `path`. Two worlds with the same storage, path and type are refused.
- `vanilla:anvil` uses `dimensions/<namespace>/<name>/` for the chunks of the world's type and holds one session lock for each folder.
- The seed of the save is shared. The spawn point of `level.dat` belongs to the overworld: another dimension neither reads nor sets it, and the server opens overworlds first.

## Consequences

`path` can point at a vanilla save and open its Nether. A save that was made without an overworld has the default spawn point in `level.dat`.
