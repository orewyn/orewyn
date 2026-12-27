# ADR-0721. A plugin gives the facts of a loot roll

## Context

`/loot` rolls with a tool, a block, a mob or a place. The host cannot answer for a mob in the world during a plugin call: the wool, size and fire of a mob live only in the tick.

## Decision

- `host:loot/tables.roll-with` takes a table and a record of facts that the plugin gives, and answers the stacks at once.
- A fact that is absent is false in a condition, as in vanilla ([ADR-0126](ADR-0126-the-loot-context-is-plain-borrowed-data.md)).
- The host adds only what it knows without the tick: the properties of the block state, the components of the tool and the biome at the position.
- The roll puts nothing in the world. A plugin drops or gives the stacks with the calls it has for items.

## Consequences

One call serves `mine`, `kill` and `loot`, and the stacks can be given as well as dropped. The host does not read the components of a block entity or the state of a live mob, so a roll for one holds what the plugin knows.
