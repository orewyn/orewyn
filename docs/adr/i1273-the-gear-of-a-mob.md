# i1273. The gear of a mob is kept typed and saved through its NBT

## Context

The gear of a mob is seen, protects, drops and can be picked up. The kernel keeps an entity of another program as its NBT ([ADR i1036](i1036-entities-are-saved-with-their-chunk.md)), and `summon` and spawn eggs give a mob NBT too.

## Decision

- The kernel keeps a typed `Gear` for a mob: its slots ([ADR i1330](i1330-a-dispenser-puts-gear-on-mobs.md)), their drop chances and whether it picks up.
- It is read from the NBT wherever a mob gets NBT and written back into it on save, through `ContainerFormat`. The saved entity and the chunk formats have no field for it.
- A mob that names an item the data does not have gets no gear, so its NBT is written back as it was.

## Consequences

A mob with an unknown item shows none of its gear.
