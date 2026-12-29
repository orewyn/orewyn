# ADR-2769. Acts and tags reach minecarts, boats and placed entities

## Context

[ADR-2734](ADR-2734-selectors-and-riding-reach-chunk-entities.md) let selectors and riding reach the entities that live with their chunk. No other act of `host:entities/any` reached them, and `tag` did not write their saved `Tags`. This record replaces those two limits of it.

## Decision

- Every act of `host:entities/any` that applies to them does: `teleport`, `turn`, `remove`, `kill`, `push`, `equip` of an armour stand, `add-tag`, `remove-tag` and `tags`. `kill` removes, without drops.
- Their tags are the `Tags` of their saved data, so they are saved and unloaded with the chunk. `tag` writes them too.
- A teleport stays in the world of the entity. A cart or boat in another world would have another UUID.
- Damage, effects and attributes are those of players and mobs, and do nothing to them.
- No host import is new.

## Consequences

- A plugin that reads `tags` makes the instance read the saved data of every minecart, boat and placed entity of the loaded chunks each tick.
- A pushed minecart or boat moves only while its chunk ticks. A placed entity has no velocity.
