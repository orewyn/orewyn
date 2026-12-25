# i1356. Tags are kept beside the entities

Status: accepted

## Context

Players and entities both take tags. An entity of the kernel is one struct, and a player is spread over the maps of the kernel's state.

## Decision

The kernel keeps one map from the ID of a player or an entity to its tags. The record of a player and of an entity carries them as vanilla's `Tags`, and a mob that turns into another keeps them.

## Consequences

The command and the selector treat players and entities alike. Whatever removes a player or an entity has to forget its tags, and whatever replaces one has to copy them. Falling blocks and the NPCs of plugins take no tags, as no selector finds them.
