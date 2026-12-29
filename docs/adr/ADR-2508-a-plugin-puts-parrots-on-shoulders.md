# ADR-2508. A plugin puts parrots on shoulders

## Context

Vanilla keeps a parrot on a player's shoulder as data of the player, not as an entity, and no contract could set it. When a parrot gets on and off is vanilla behaviour, which is not core.

## Decision

- `host:entities/write` gets `move-to-shoulder` and `take-off-shoulder`, and `host:players/state` gets `shoulder`.
- The instance keeps the entity with the player, saves it in vanilla's `ShoulderEntityLeft` and `ShoulderEntityRight`, and shows its variant to clients.
- Only a parrot goes onto a shoulder. It comes back with its UUID.
- Nothing takes it off by itself.

## Consequences

- Without a plugin that takes it off, a parrot that a vanilla server saved on a shoulder stays there.
