# ADR-0164. A grid of points, and tracking that reports once per entity

## Context

Entities that players see move need one spatial grid and one tracking module. The store owns the entities. Tracking must cost in proportion to what players can see, encode each update once and give the same result in every run.

## Decision

- `orewyn::kernel::grid::SpatialGrid` holds points (entity ID and position) of one world in cells of 16 blocks, with box, radius and nearest queries. Results are in ID order; a tie in `nearest` goes to the lower ID. Queries test the position point, not a bounding box.
- The tracker (`orewyn::kernel::entity_tracking`) holds, for each entity, only what its watchers were last told and who they are. It does not use the grid: watchers are filed each tick under squares of 128 blocks, and an entity is tested only against the watchers of its square.
- A report has one entry for each entity with news: the spawn state, one update, and the watchers that appear, see and disappear. The edge encodes each entry once.
- Ranges, update intervals and the velocity flag of each entity type are one table from the vanilla jar. A test holds its names and order to the registry report.
- The update rules copy `ServerEntity.sendChanges` and visibility copies `TrackedEntity.updatePlayer`.
- Visibility is tested every tick, not only when the player moves or the entity changes section as in vanilla.
- The tracker is wired as [ADR-0239](ADR-0239-tracking-in-the-tick.md) says.

## Consequences

A tick grows with the pairs that see each other. A new Minecraft version needs the table read from the jar again.
