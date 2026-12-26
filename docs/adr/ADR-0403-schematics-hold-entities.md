# ADR-0403. Schematics hold entities

## Context

A schematic is a box of blocks, and a plugin can place only what the host lets it place. The saved form of an entity already says everything, so there is no call for each kind.

## Decision

- `orewyn::schematic::Schematic` reads and writes the `Entities` list. It writes version 3 and also reads version 2.
- An export takes every entity that is saved with a chunk and is in a block of the box, with its riders. A hanging entity is in the block that it occupies. Entities are chosen by block, not hit box, so that of two boxes side by side only one takes an entity. Positions and `block_pos` count from the lowest corner of the box.
- `host:entities/write.restore` (permission `host:entities/write`) places saved entities through the code of a structure load. Each gets a new UUID; one in a chunk that is not loaded, or that cannot be read, is left out.
- A plugin's data is not trusted as the instance's own: orewyn's keys (owner, components and values, synced data) are taken off, so a plugin cannot write another's data or send clients unchecked data. Falling blocks, primed TNT, loose items and orbs are left out, because they change blocks or give items, which other permissions cover.
- At most 4 MiB and 4096 entities, riders counted, for each plugin and tick, with riders stacked at most 4 deep. `Ctx::restore_entities` queues behind the builds that wait and splits the list over ticks.

## Consequences

- A schematic can hold the values that plugins stored on entities, but placing it does not restore them. A plugin entity comes back as an ordinary one.
- A plugin does not learn the numbers of the entities it places, and nothing limits how many it adds over many ticks.
- The data of a file of an older game version is not upgraded.
