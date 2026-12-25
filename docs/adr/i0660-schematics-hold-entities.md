# i0660. Schematics hold entities

Status: accepted

## Context

A schematic export dropped the entities of its box, and no plugin call could place an armour stand or an item frame with what it holds ([issue 660](https://github.com/orewyn/orewyn/issues/660)). Satchel, not the SDK, pastes blocks now ([ADR i0552](i0552-the-sdk-stands-without-satchel.md)), but it can only place what the host lets a plugin place.

## Decision

- `orewyn::schematic::Schematic` reads and writes the `Entities` list. A version 3 file is written; a version 2 file reads too.
- An export takes every entity that is saved with a chunk and is in a block of the box, with its riders. A hanging entity is in the block that it occupies. Positions and `block_pos` count from the lowest corner of the box, as block entities do.
- `host:entities/write.restore`, permission `host:entities/write`, places saved entities through the code that a structure load uses: each gets a new UUID, one in a chunk that is not loaded or that cannot be read is left out.
- A plugin's data is not trusted as the server's own: orewyn's keys (the owner, its components and values, synced data) are taken off, so a plugin cannot write another's data or send clients data that was never checked. Falling blocks, primed TNT, loose items and orbs are left out, because they change blocks or give items, which other permissions cover.
- At most 4 MiB and 4096 entities, riders counted, for each plugin and tick, with riders stacked at most 4 deep. `Ctx::restore_entities` queues behind the builds that wait and splits the list over ticks.

Rejected: placing by hit box as a structure block does, because a schematic is a box of blocks, and two boxes side by side would both take an entity on the border. Rejected: a call for each kind of entity (armour stand, frame, painting), because the saved form already says everything and the reader of chunk data checks it.

## Consequences

A schematic exported by a plugin can hold the values that plugins stored on its entities, and placing it does not restore them. A plugin entity comes back as an ordinary one. A plugin does not learn the numbers of the entities it places. Nothing limits how many entities a plugin adds over many ticks, as with the blocks it sets. The data of a file of an older game version is not upgraded.
