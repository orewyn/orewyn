# ADR-2535. The attributes that plugins change are saved

## Context

A base value or modifier that a plugin set was gone when the player left or the mob unloaded, while vanilla saves what `attribute` changes. A mob heeded only `max_health`, `jump_strength` and `step_height`.

## Decision

- The base values and modifiers that plugins set on a player are saved in the `attributes` list of its player data, as vanilla writes it, and are there at its next join. On reading, a base that is a player's own counts as none that was set, and the modifier of a status effect is left out, as the saved effect gives it again.
- Those of a mob are saved with its chunk in the `orewyn` compound, and are there when it loads again.
- A value lasts until it is reset or removed, also when the plugin that set it is gone.
- A mob heeds `max_health`, `movement_speed`, `jump_strength`, `step_height`, `gravity`, `safe_fall_distance` and `fall_damage_multiplier`. Its mind chooses its pace, which the instance changes by the part that `movement_speed` changed from the mob's own, or from that of its type. A rider's client is told of the speed, jump strength and health of its mount.
- A mob's `movement_speed` and `jump_strength` count up to 2 blocks per tick.

## Consequences

- The `attributes` list of a mob that vanilla saved is still not read, and vanilla does not see what plugins changed of a mob that Orewyn saved.
- A mob whose provider says neither its own speed nor that of its type keeps the pace that its mind chooses.
- A player's fall does not heed the two fall attributes on the server.
- A plugin that sets a value for a player at each join stays right: it replaces the saved one.
