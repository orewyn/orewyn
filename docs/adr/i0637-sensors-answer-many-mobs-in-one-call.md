# i0637. Sensors answer many mobs in one call

Status: accepted

## Context

A plugin's mobs run their goals and brains in the plugin ([ADR i0205](i0205-goals-and-brains-run-in-the-mob-s-own-code.md)), so their sensors need the world from the host, and one call for each mob would cross the boundary thousands of times a tick. Vanilla's two sensors that the others build on, `NearestLivingEntitySensor` and `PlayerSensor`, run every 20 ticks and test range, visibility and line of sight.

## Decision

- `host:sensors/query` has one function, `sense`: a world and a list of queries in, a ticket out. A query names an entity of the plugin, its follow range and, if it has one, its attack target.
- The kernel answers at the end of the tick, after the plugins' entity changes and block writes, and the answers arrive in the next tick at `#[orewyn::sensed]`, as those of paths do. An answer is therefore the same on any worker count below the limit.
- Each mob gets the two lists of vanilla's sensors, the living entities in its box and the players within follow range, nearest first, each marked with what vanilla's `isEntityTargetable` and `isEntityAttackable` say. The species rules of vanilla mobs, such as who never attacks whom, stay with the mob.
- The line of sight is `clip` of `orewyn:physics/api`, which projectiles use too, so that the physics that owns the block shapes answers it.
- The living entities of a world go into one spatial grid in each tick that asks. The mobs of one call look as pool jobs.
- Limits: a plugin asks about at most 4,096 mobs in a tick (`busy` past that; the count is over all copies of the plugin, as that of waiting paths is, so which copy is refused at the limit depends on which asked first), a follow range is at most 128, and each list holds at most its 256 nearest.

## Consequences

- A sensor's answer is one tick late, against a scan rate of 20 ticks.
- The crowd is built again in each tick that asks, at a cost that grows with the entities of the world. The grids of the regions can take its place once they hold sizes.
- The work of one tick is bounded by the limits but not by a budget: 4,096 mobs in one dense crowd cast up to 256 lines of sight each, and a large answer counts against the memory of the plugin. A plugin with many mobs spreads them over its ticks, as vanilla's scan rate does.
- The sizes of the living entity types are a table copied from the server jar.
- The rules are read from the classes of 26.4.1 and tested by hand-written cases; no recording of vanilla holds them yet.
