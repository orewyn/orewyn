# i0202. Explosions

Status: accepted

## Context

TNT explodes, and later creepers, the Wither, end crystals and beds do. Protection plugins must be able to keep blocks from an explosion, and TNT in flight must survive a restart. The entity framework does not run yet ([ADR 0630](0630-falling-blocks.md)).

## Decision

- The kernel has one explosion service for everything that explodes. As vanilla's `ServerExplosion`, it finds the blocks with rays through the shell of a 16x16x16 cube and a Java random, hurts and pushes what is near, then takes the blocks in a random order. Explosions that are due in a tick run after the block and piston work, one after the other.
- Primed TNT is kept with the falling blocks of its world. A chunk saves it in its entity list as vanilla's `minecraft:tnt`.
- A taken block is one `orewyn:block/explode` event, with `from` the center block and `to` the block, through the pipeline of the block changes of [ADR 0510](0510-block-events-and-fluid-ticks.md). A block whose event a plugin watches is taken one tick later.
- The event protects blocks only. Damage to players is a hit like any other and raises `orewyn:player/damage`.
- `extract-data` writes the blast resistance of each state into `reports/behaviour.json`.

## Alternatives

- One event for each explosion: rejected. A plugin could cancel it only as a whole, so it could not protect the part of it that lies in its region or claim.
- The entity store for primed TNT: rejected until the entity framework runs, as for falling blocks.

## Consequences

- Creepers, end crystals, beds and anchors call the same service.
- A watched explosion costs one event for each block that it takes.
- A TNT explosion reaches at most 9 blocks in one tick, inside the merge buffer of one section ([ADR 0065](0065-region-merge-split-and-keys.md)); a test checks the reach.
- For a given seed the rays take vanilla's set of blocks, which recordings check. A running world seeds its own random source, so two servers do not take the same blocks.
- Extracted data from before this change has no blast resistance: run `cargo xtask extract-data` again.
- Not built, each with its upgrade path: dispensers that light TNT ([issue 680](https://github.com/orewyn/orewyn/issues/680)); flaming arrows ([issue 643](https://github.com/orewyn/orewyn/issues/643)); explosions that push thrown projectiles (the projectile store gets the same push as falling blocks); priming `unstable` TNT by breaking it (read the block state when it is dug); blast protection that shortens the knockback (the explosion knockback resistance attribute, with enchanting in the loot and stations milestone); pushing and breaking minecarts (the cart store gets the same push as falling blocks); destroying armour stands and item frames, and the true sizes of non-player entities for the push (the sizes of the entity types); netherite items that survive (the item's damage resistances); damage to mobs (mobs have no health yet); pistons and water that push primed TNT (the entity framework); an `explosions` benchmark ([issue 702](https://github.com/orewyn/orewyn/issues/702)).
- The six questions of the [security standards](../design/security.md): no new packet from a client, host import, listener or config key. The entity list of a saved chunk was already read; an entry that is not readable stays untouched. A player lights TNT only within reach. Each primed TNT was a TNT block or a saved entity of a loaded chunk, so their number is bounded by the world. At most 128 explosions run in one tick, and the rest wait for the next one.
