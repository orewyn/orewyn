# i1154. A bucket keeps its mob in vanilla's keys

Status: accepted.

## Context

A water bucket takes a fish, an axolotl or a tadpole up ([issue 1154](https://github.com/orewyn/orewyn/issues/1154)). The item must keep the mob's name and looks, and give them back when the mob is let out. The kernel reads no NBT, and a mob of orewyn has its looks in its entity data.

## Decision

- `vanilla:anvil` translates both ways, beside the reader of a world's mobs ([ADR i1123](i1123-loaded-mobs-show-their-looks.md)): the components of the item from the mob's entity data and NBT, and the mob's NBT from the components. The names are vanilla's, so a bucket goes between orewyn and vanilla.
- A mob that leaves a bucket takes that NBT as its own, so it is saved and taken up again with its name and looks.
- A block provider knows the item by name only, so the kernel puts the item's components on the release.

Rejected: a component of orewyn's own with the mob's entity data. Vanilla could not read it, and a bucket from a vanilla world or from `/give` would show nothing.

## Consequences

- A sulfur cube, which vanilla takes up with an empty bucket, stays where it is.
- A tadpole keeps its age in the bucket and in a save, but orewyn does not grow it.

The security questions ([standards](../design/security.md)): the input is the components of an item, already decoded within the limits of its packet or region file. A name that vanilla does not know is left out. There is no new listener, packet, host import, queue or config key.
