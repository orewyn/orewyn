# ADR-3619. Restore places falling blocks, primed TNT, loose items and orbs

## Context

[ADR-0403](ADR-0403-schematics-hold-entities.md) had `restore` leave these out, because they change blocks or give items. Plugins now have to place them with their data, such as for `/summon`, and `spawn-item` already gives items under `host:entities/write`.

## Decision

- `restore` and `restore-tagged` place them, with the limits that they have for every entity.
- A falling block and primed TNT also need `host:blocks/write`. Items and orbs need only `host:entities/write`.
- The call fails where one of the four cannot be read. The other entities are left out silently, as before.
- A falling block with `TileEntityData` gives it to the block entity of the block that it lands as.
- A motion above 10 blocks a tick on an axis counts as none on every entity that is loaded this way, as in vanilla.

## Consequences

A schematic that holds dropped items places them again, so pasting it twice gives them twice. A plugin that wants no items takes them out of the list. Loose items and orbs that a plugin places may merge with others, and a merged stack has the `restore-tagged` tag of whichever entity stays.
