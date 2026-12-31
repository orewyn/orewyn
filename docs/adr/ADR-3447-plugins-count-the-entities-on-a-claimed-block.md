# ADR-3447. Plugins count the entities on a claimed block

## Context

A plugin that claims a weighted pressure plate must know how many entities are on it, of any type. `count-entities` ([ADR-2573](ADR-2573-plugins-spawn-natural-mobs-from-block-hooks.md)) takes one type. The host already notes which entities reach into each block that asks for them, and the built-in redstone reads that list.

## Decision

`host:blocks/level` gets `entities-on`, which counts from that list: the entities that reach into a box of one block, all of them, the living, arrows, minecarts or those that stand on it. It needs `host:entities/read`.

A count of every entity in any box was rejected. It would read all entities of the world in each call, and it would give a plugin and the built-in redstone two answers for one plate.

## Consequences

- Only a block that is claimed with `entity-contact` has a count.
- The list has its limits: the entity types that it knows, each where it is at the end of the tick.
