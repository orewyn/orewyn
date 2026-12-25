# i1126. Loaded display and interaction entities are shown

Status: accepted. It lifts a limit of [ADR i1036](i1036-entities-are-saved-with-their-chunk.md).

## Context

The display and interaction entities of a vanilla world were kept and written back, but not run, so no client saw them ([issue 1126](https://github.com/orewyn/orewyn/issues/1126)). A plugin can already spawn both and set their data ([ADR i0189](i0189-display-entity-data.md)).

## Decision

- The kernel runs them as entities of the store, like the mobs of a vanilla world.
- `vanilla:anvil` reads vanilla's keys into synchronised data (`DisplayFormat`), beside the looks of mobs ([ADR i1123](i1123-loaded-mobs-show-their-looks.md)): the kernel reads no NBT, and what orewyn saved itself wins.
- A key that is missing, has another form or names a block or an item that the data does not have is left out, so the client shows vanilla's default. The NBT stays as it was and is written back.
- A hit or a use of an interaction entity within reach writes vanilla's `attack` or `interaction` (player and game time) into its NBT, so vanilla finds it. Plugins hear the click by the events that they hear for any entity.

Rejected: chunk data, as armour stands are. The store already tracks, saves and clicks these entities.

## Consequences

Known limits, each a shortcut:

- A `transformation` written as a matrix, or a rotation as an axis and an angle, is shown as none. Vanilla writes neither.
- An interaction that a plugin or a command spawned keeps no click until it was saved and loaded again.
- Each is an entity that the instance tracks, so a world with thousands of displays costs what that many entities cost.

The security questions ([standards](../design/security.md)): the input is the entity NBT of a world that the instance loads, already decoded within the limits of the region files. A click comes over the packet that uses or attacks any entity, is checked for the world, the reach and spectator mode, and replaces one fixed key. There is no new listener, packet, host import, queue or config key.
