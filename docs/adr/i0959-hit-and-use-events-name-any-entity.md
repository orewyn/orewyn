# i0959. The attack and interact events name any entity

Status: accepted

## Context

`orewyn:player/attack` named a player. Plugins also need hits and uses of armour stands, item frames, interaction entities and other entities (combat milestone).

## Decision

- The `target` of `attack` is a variant: a player's handle, or a description of an entity (type, plugin, the plugin's number, position). `interact-entity` has the same target and the hand.
- One event covers every entity, rather than an event for each kind, so a protection plugin subscribes once.
- A plugin's entities and NPCs are named by the plugin and its number, the pair that `host:entities` and `host:npcs` take. Other entities have no stable name yet; their type and position identify them. [ADR i1140](i1140-entities-are-named-by-uuid-for-stored-data.md) later added the UUID.
- A watched use waits for the plugins like a watched attack. A use that nobody watches applies at once.

## Consequences

The type of `PlayerAttack.target` changed, so plugins are changed and rebuilt. A block protection plugin cannot yet name a vanilla stand or frame across events other than by its position.
