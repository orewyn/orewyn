# i0794. The vanilla settings of the worlds

Status: accepted. It changes [ADR 0200](0200-player-visibility-and-game-modes.md): a new player in a world with no `game-mode` no longer joins as a spectator.

## Context

Vanilla has `pause-when-empty-seconds`, `spawn-protection`, `allow-flight`, `gamemode`, `force-gamemode`, `entity-broadcast-range-percentage`, `simulation-distance` and `difficulty`, and the management protocol changes each of them and `autosave`.

## Decision

- **Keys and defaults of vanilla**, and the live settings of [i0406](i0406-change-settings-and-rules-while-running.md).
- **`gamemode` is the default of the worlds.** A world's `game-mode` wins. The default world has none any more, so `gamemode` reaches it.
- **Simulation distance** stays `regions.simulation-distance-chunks`, with vanilla's default 10 in place of 2. A player's footprint, which regions are made of, is what ticks for it.
- **Difficulty** stays a key of each world. The management method reads the default world's and sets every world's.
- **Pause** skips the simulation, not the chunk loading, the events or the plugin systems, which vanilla has none of.
- **Floating** is checked only in a world with physics, which is where moves are checked ([ADR 0199](0199-movement-validation-behind-the-movement-event.md)).

## Consequences

This breaks two things that an admin may rely on: a world table with no `game-mode` now gives new players survival, and each player ticks a larger square. `gamemode = "spectator"` and `simulation-distance-chunks = 2` give the old behaviour.
