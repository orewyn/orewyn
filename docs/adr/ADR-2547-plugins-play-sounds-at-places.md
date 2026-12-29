# ADR-2547. Plugins play a sound at a place for every player near

## Context

[ADR-0338](ADR-0338-plugin-sounds.md) lets a plugin play a sound to one player that it names. A block of a plugin, such as a piston, makes a sound that everyone near hears, and a claim call does not know who is near.

## Decision

`host:display/write` has `world-sound`, with a world, a place and the arguments of `sound`.

- Every player of the world who is closer than 16 blocks hears it, or 16 times the volume above 1, as for the sounds that the instance plays itself. The players are those near when the call is applied.
- A plugin plays at most 256 sounds a tick this way, apart from the 32 a player of `sound`.
- It is not a vanilla `sound` packet of the block tick's cues: the plugin says where and what, and no client is left out.

## Consequences

The sound is sent with the plugin's other changes, not after the changed blocks. A player who hid another, or whom a plugin hid, still hears a sound at a place. A plugin that must leave out the player who acted, whose client has played the sound already, calls `sound` for each other player.
