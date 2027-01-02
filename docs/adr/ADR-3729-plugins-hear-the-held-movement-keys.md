# ADR-3729. Plugins hear the movement keys that a player holds

## Context

A plugin that steers its own vehicle, or runs a minigame by keys, must know which keys are held. `toggle-sneak`, `toggle-sprint` and `jump` tell what the player does, and say nothing of the four directions.

## Decision

- One event, `orewyn:player/input`, in the `change` case of the plugin body ([ADR-0360](ADR-0360-player-change-events.md)), with the seven keys that are held now. It has no field, so plugins only react.
- The edge passes the keys of `player_input` to the kernel as one client change. The kernel takes the sneak and forward keys from it, and raises the event only when a key differs from the last one and a plugin watches.
- `host:clients/read` `held-keys` reads the keys that the client last said.

## Consequences

- The keys are the client's word. A client that moves without saying so is not seen.
- The event carries no earlier state: a plugin that needs the key that changed keeps the last keys.
- The client's packet budget and its share of the queue of client changes bound what one player raises ([security](../design/security.md)).
- A replay made before this change, with a sneak or forward change, does not load.
