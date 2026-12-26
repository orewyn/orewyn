# ADR-0271. The kernel has one explosion service

## Context

TNT, creepers, end crystals and beds explode. Protection plugins must be able to keep blocks from an explosion, and TNT in flight must survive a restart.

## Decision

- Everything that explodes calls one explosion service of the kernel. As vanilla's `ServerExplosion`, it finds the blocks with rays through the shell of a 16x16x16 cube and a Java random, hurts and pushes what is near, then takes the blocks in a random order. Explosions that are due in a tick run after the block and piston work, one after the other.
- Primed TNT is kept with the falling blocks of its world, not in the entity store. A chunk saves it in its entity list as vanilla's `minecraft:tnt`.
- A taken block is one `orewyn:block/explode` event, with `from` the center block and `to` the block, through the pipeline of the block changes. It is one event for each block, so that a plugin can protect the part of an explosion that lies in its claim. A block whose event a plugin watches is taken one tick later.
- The event protects blocks only. Damage to players is a hit like any other and raises `orewyn:player/damage`.
- `extract-data` writes the blast resistance of each state into `reports/behaviour.json`.
- A player lights TNT only within reach. At most 128 explosions run in one tick, and the rest wait for the next one.

## Consequences

- A watched explosion costs one event for each block that it takes.
- For a given seed the rays take vanilla's set of blocks. A running world seeds its own random source, so two instances do not take the same blocks.
