# ADR-0813. Plugins read eye heights by UUID

## Context

A plugin that aims at an entity, as `/rotate ... facing entity <target> eyes` does, needs how high its eyes are. The value follows the pose of a player and the size of a mob, which only the instance knows.

## Decision

`host:entities/any` has `eye-height(uuid)`, a read that decide may call. It answers from a table by UUID, which the instance publishes once a plugin imports the call. A player's height comes from their pose, a mob's from its type and size, and any other entity's from its type, all as version 26.4.1 has them.

## Consequences

- The answer is what the last tick left.
- It is `None` for an entity that a chunk holds and no tick runs, such as a placed item frame, and for a type whose size the instance does not list, such as a painting.
- A baby is half its grown size, as its hitbox is, and the `scale` attribute changes neither.
- The permission is the one that also acts on any entity, so a plugin that only aims asks for more than it uses.
