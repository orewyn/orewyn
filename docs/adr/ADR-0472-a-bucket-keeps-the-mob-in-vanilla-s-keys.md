# ADR-0472. A bucket keeps its mob in vanilla's keys

## Context

The bucket of a fish, axolotl or tadpole must keep the mob's name and looks and give them back. The kernel reads no NBT. A component of orewyn's own is rejected, as vanilla could not read it.

## Decision

- `vanilla:anvil` translates both ways, beside the reader of a world's mobs ([ADR-0463](ADR-0463-loaded-mobs-show-their-looks.md)): the item's components from the mob's entity data and NBT, and the mob's NBT from the components, under vanilla's names. An unknown name is left out.
- A mob that leaves a bucket takes that NBT as its own.
- The kernel puts the item's components on the release, because a block provider knows the item by name only.

## Consequences

- A sulfur cube, which vanilla takes up with an empty bucket, stays where it is.
- A tadpole keeps its age in the bucket and in a save, but does not grow.
