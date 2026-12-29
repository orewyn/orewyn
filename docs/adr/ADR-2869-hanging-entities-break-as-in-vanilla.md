# ADR-2869. Item frames and paintings break as in vanilla, and plugins decide for players

## Context

A frame or a painting only broke by a player's hand. Vanilla also breaks it when its support goes, and by projectiles and explosions, which would let a player get past the plugins that protect them ([ADR-0581](ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

## Decision

The kernel breaks them by vanilla's rules: a look at the support every 100 ticks, each entity at its own tick, a hit of a projectile and an explosion that takes blocks. What a player who is online caused raises `orewyn:player/break-hanging`, or `edit-stand` for an item that a shot takes out, as their hand does, wherever the player is.

## Consequences

A plugin that protects frames from a hand protects them from that player's arrows and TNT. A dispenser, a mob, the TNT of a player who left and a lost support raise no such event: `projectile-hit` can cancel a shot, but nothing cancels those explosions or a fall. A frame or painting that loses its support stays up to 100 ticks, as in vanilla.
