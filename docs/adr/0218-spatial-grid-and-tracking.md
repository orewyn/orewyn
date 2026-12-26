# 0218. A grid of points per region, and tracking that reports once per entity

Status: accepted; [ADR 0665](0665-tracking-in-the-tick.md) wires it and gives each world, not each region, its tracker

## Context

The [entities milestone](../milestones/entities.md) needs entities that players see move, and one spatial grid and one tracking module that later milestones reuse. The store owns the entities ([data model](../design/data-model.md)); a second entity model is not wanted. Tracking must cost in proportion to what players can see, encode each update once and give the same result in every run.

## Decision

- `orewyn::kernel::grid::SpatialGrid` holds points (entity ID and position) in cells of 16 blocks, in an ordered map keyed by x, z, y. It has box, radius and nearest queries. Results are in ID order; a tie in `nearest` goes to the lower ID. A query on the position point, not a bounding box.
- `orewyn::kernel::tracking::Tracker` holds, for each entity, only what its watchers were last told and who they are. The caller gives it all entities and watchers of a region each tick, in ID order.
- The `Report` has one entry for each entity with news: the spawn state, one `Update`, and the lists of watchers that appear, see and disappear. The edge encodes each entry once.
- Watchers are filed each tick under squares of 128 blocks, and an entity is tested only against the watchers of its square. The tracker does not use the grid: a search of the grid for each watcher cost about ten times more per entity.
- Ranges, update intervals and the velocity flag of each entity type are one table (`tracking/table.rs`), read from the 26.4.1 jar. A test holds its names and order to the registry report.
- The update rules copy `ServerEntity.sendChanges`: the interval counter, relative moves in 1/4096 of a block, the full state after 400 updates, a change of ground contact or a ride, the forced position every 60 ticks, and the full position for a blocked item.
- Visibility copies `TrackedEntity.updatePlayer`: horizontal distance within the smaller of the type's range and the view distance, inside the player's chunk view.

## Differences from vanilla

- Vanilla tests visibility again only when the player moves or the entity changes section. orewyn tests every tick, so an entity that moves inside its section appears or goes at once.
- Vanilla also waits until the entity's chunk was sent. The wiring must do that.
- `broadcastToPlayer` (spectators), passenger lists, attributes and equipment are not the tracker's job yet.

## Consequences

- A tick costs about 60 to 90 ns per entity with one watcher (`cargo bench -p orewyn-kernel --bench tracking`), and grows with the pairs that see each other.
- A region merge or split starts new trackers, which spawn everything again, until the state moves with the entities.
- A new Minecraft version needs the table to be read from the jar again.
