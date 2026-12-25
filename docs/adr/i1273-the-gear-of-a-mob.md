# i1273. The gear of a mob is kept typed and saved through its NBT

Status: accepted

## Context

A mob wears and holds items that players see, that protect it, that drop and that it takes from the ground. The kernel keeps an entity of another program as its NBT and writes it back ([ADR i1036](i1036-entities-are-saved-with-their-chunk.md)), and `summon` and spawn eggs give a mob NBT too.

## Decision

The kernel keeps a typed `Gear` for a mob: six slots, their drop chances and whether it picks up. It is read from the entity's NBT wherever a mob gets NBT, and written back into that NBT when it is saved, through `ContainerFormat`. The saved entity and the chunk formats have no new field.

A mob that names an item the data does not have gets no gear, so its NBT is written back as it was.

## Consequences

Every source and every world format carries gear without a change of its own. A mob with an unknown item shows none of its gear. Slots that orewyn does not run, such as saddles and body armour, stay in the NBT until the mobs that wear them are built.
