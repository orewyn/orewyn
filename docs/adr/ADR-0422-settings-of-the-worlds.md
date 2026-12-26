# ADR-0422. The settings of the worlds are vanilla's

## Context

Vanilla has `pause-when-empty-seconds`, `spawn-protection`, `allow-flight`, `gamemode`, `force-gamemode`, `entity-broadcast-range-percentage`, `simulation-distance` and `difficulty`, and the management protocol changes each of them and `autosave`.

## Decision

- Keys and defaults are vanilla's, and they are live settings ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)).
- `gamemode` is the default of the worlds; a world's `game-mode` wins. The default world sets none, so a new player there joins in survival.
- Simulation distance is `regions.simulation-distance-chunks`, default 10 as in vanilla. A player's footprint is what ticks for them.
- Difficulty is a key of each world. The management method reads the default world's and sets every world's.
- Pause skips the simulation, not chunk loading, events or plugin systems.
- Floating is checked only in a world with physics, where moves are checked ([ADR-0150](ADR-0150-movement-validation-behind-the-movement-event.md)).
