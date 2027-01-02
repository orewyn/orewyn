# ADR-3733. Plugins turn a player where it is, and its client does the sums

## Context

A plugin turned a player with a teleport, which also sets the position and stops a moving player for a moment. The server knows where a moving player is a few ticks late.

## Decision

`host:clients/manage` has `turn`, `look-at` and `look-at-entity`. They send `player_rotation` or `player_look_at`, so the client adds a relative angle to its own view and aims from its own position. The instance keeps the view that it expects until the client says its own. No teleport is raised and the movement check is not reset.

A turn by parts or towards something is a new link message, which an older proxy does not get. A turn to a yaw and a pitch stays the old message.

## Consequences

A move packet that the client sent before the turn can put the old view back until its next one. `look-at-entity` of an entity that the client does not show aims at the point where the instance has it.
