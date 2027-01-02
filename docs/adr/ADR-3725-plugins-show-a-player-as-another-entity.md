# ADR-3725. Plugins show a player as another entity

## Context

Prop hunt and similar games show a player as a mob or a block. A plugin that hides the player and moves an NPC after them lags and loses hits.

## Decision

- `host:display/write` gets `disguise-player`, `clear-player-disguise`, `disguise-player-for-all` and `clear-player-disguise-for-all`. The kind and the look are those of `host:npcs/write.look` ([ADR-0382](ADR-0382-npcs-of-any-entity-kind.md)), checked by the same code. No new permission.
- The kernel keeps the rules as it keeps outlines ([ADR-0383](ADR-0383-plugins-outline-entities-for-viewers.md)): by viewer and player, per plugin, a call for everyone replacing what was said for single viewers, the last call winning. They end when the plugin stops or the disguised player leaves.
- The player is tracked as the player that it is. A viewer's client makes the entity again with the same entity ID, and the edge writes the other kind into the packets of that viewer. A hit or use therefore needs no translation.
- The edge sends a disguise only what its kind has: the entity data of every entity, that of living entities for a living kind, and no arm swing, equipment, attributes or item pickup for what is not alive. The client would end the connection for those.
- The hitbox of the instance stays that of the player, and reach is checked against it alone. The viewer's client picks with the box of the kind, so a larger box grants no hit from farther away, and a smaller one only makes the player harder to hit.
- The tab list entry stays, as does the locator bar. A plugin that wants them gone uses the tab list calls or the world's game rule.
- A player cannot look like an ender dragon: a client numbers a dragon's parts after it, over the IDs of other players.

## Consequences

A client cannot click some kinds, such as an item, a display or an experience orb, so a viewer cannot hit a player who looks like one. A viewer's client also predicts the collisions of a kind that has them, such as a boat, which the instance does not. A disguised player has no name above its head, unless the look gives one, and plugin teams, which name players, do not reach it.
