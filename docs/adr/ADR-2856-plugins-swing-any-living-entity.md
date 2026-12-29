# ADR-2856. Plugins swing any living entity

## Context

`/swing` takes any living entity, a hand, an animation and a duration. A plugin could swing only its own NPCs and, through entity events, its own mobs.

## Decision

`host:entities/any` gets `swing(uuid, off-hand, animation, duration)`. Players, mobs and armour stands swing, everyone who watches them gets the swing, and a player gets their own, as vanilla's command sends it. Other entities ignore the call, as they do the other calls of the interface that do not fit them.

## Consequences

- The instance keeps no swing in progress, so it sends every swing that is asked for. Vanilla drops one that comes in the first half of another.
- The call answers nothing, so a plugin that reports how many swung counts the living entities itself.
- NPCs keep `host:npcs/write.animate`.
