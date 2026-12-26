# ADR-0255. The kernel ticks and enforces the world border

## Context

The kernel moves players and changes blocks, so it enforces the border, and it must not depend on the vanilla providers.

## Decision

- The border is `orewyn_shared::world::border`; `orewyn::vanilla::rules` re-exports it.
- The kernel reads the border of a world the first time it needs it, through `orewyn::model::rules::SavedBorder`, and ticks it while it moves. A change is saved at once; a moving border is saved at vanilla's autosave interval and at shutdown. Worlds of one dimension of a save share it.
- The edge sends the whole border with `initialize_border` when a player enters a world and after each change.
- A move from inside to outside the border is refused and the player set back. A player who is already outside moves freely, and a spectator passes. A block outside cannot be broken, placed, used or poured into. Commands and plugins are not limited.
- The way through a Nether portal is clamped into the destination's border.
- The environment step harms players outside the border ([ADR-0267](ADR-0267-environment-damage-reads-the-blocks-around-a-player.md)).

## Consequences

A world with no physics provider keeps its border. A replay does not record borders and starts from the default one.
