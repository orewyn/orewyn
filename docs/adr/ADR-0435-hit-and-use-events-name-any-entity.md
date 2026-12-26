# ADR-0435. The attack and interact events name any entity

## Context

Plugins need hits and uses of armour stands, item frames, interaction entities and other entities, not only players.

## Decision

- The `target` of `attack` is a variant: a player's handle, or a description of an entity (type, plugin, the plugin's number, position). `interact-entity` has the same target and the hand.
- One event covers every entity, so a protection plugin subscribes once.
- A plugin's entities and NPCs are named by the plugin and its number, the pair that `host:entities` and `host:npcs` take. The description also carries the UUID ([ADR-0471](ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).
- A watched use waits for the plugins like a watched attack. A use that nobody watches applies at once.
