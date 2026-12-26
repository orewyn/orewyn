# ADR-0466. Loaded display and interaction entities are shown

## Context

Display and interaction entities of a vanilla world must reach clients, as those that a plugin spawns do ([ADR-0261](ADR-0261-display-entity-data.md)).

## Decision

- The kernel runs them as entities of the store, like the mobs of a vanilla world, not as chunk data.
- `vanilla:anvil` reads vanilla's keys into synchronised data (`DisplayFormat`), beside the looks of mobs ([ADR-0463](ADR-0463-loaded-mobs-show-their-looks.md)). The kernel reads no NBT, and what orewyn saved itself wins.
- A key that is missing, has another form or names a block or item that the data does not have is left out, so the client shows vanilla's default. The NBT is written back as it was.
- A hit or use of an interaction entity within reach writes vanilla's `attack` or `interaction` (player and game time) into its NBT. Plugins hear the click by the events that they hear for any entity. Spectators cannot click.

## Consequences

- A `transformation` written as a matrix, or a rotation as an axis and an angle, is shown as none.
- An interaction entity that a plugin or a command spawned keeps no click until it is saved and loaded again.
- Each one is a tracked entity and costs as much as any other.
