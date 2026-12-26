# ADR-0639. Plugins act on any entity

## Context

A plugin that provides `kill`, `teleport`, `damage`, `effect`, `attribute` or `item` gets targets from a selector, but `host:entities/write` changes only its own entities, by number.

## Decision

- `host:entities/any` names a player or an entity by its UUID and teleports, turns, removes, kills, damages and pushes it, changes its effects and attributes, and equips it.
- It has a permission of its own, `host:entities/any`, so an admin can tell a plugin that runs its own entities from one that can touch everyone's.
- Each call applies at the end of the tick, in the order asked, and does nothing when no entity has the UUID by then.
- Each act takes the path of the game: damage and effects raise their events, a kill drops loot, and a removal raises `entity-removed`, also for another plugin's entity.

## Consequences

- NPCs, placed entities, carts, boats and falling blocks are not reached; placed entities have the calls of [ADR-0518](ADR-0518-plugins-name-placed-entities-by-uuid.md).
- A mob heeds the attributes `max_health`, `jump_strength` and `step_height` only, and loses them when it unloads. A plugin's mob without a body cannot be damaged or equipped.
- Effects of mobs raise no `effect-change`, as before.
