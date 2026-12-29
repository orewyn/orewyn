# ADR-2854. The world spawn point and its angle are saved

## Context

`/setworldspawn` and `set-spawn` moved the spawn point until the instance stopped, and had no yaw or pitch. Vanilla keeps one spawn point for a save in `level.dat`, while each Orewyn world, also each dimension of a save, has its own.

## Decision

- The spawn point has a yaw and a pitch. `set-spawn` of `host:worlds` 0.6.0 takes both, and `ctx.set_world_spawn` takes a `Rotation`.
- A spawn point that is set while the instance runs is saved at once. The overworld of a save writes it into `Data.spawn` of `level.dat`, as vanilla does. Any other dimension writes `data/orewyn/spawn.dat` in its own folder. A saved world also writes it into its record.
- A `spawn` of the config still wins at the next start, as a `difficulty` of the config does.

## Consequences

- Vanilla does not read the spawn point of another dimension: it starts players at the spawn point of the overworld.
- A Slime or Polar world keeps no spawn point, and a conversion into one loses the angle.
- A plugin built against `host:worlds` 0.5.0 must be built again.
