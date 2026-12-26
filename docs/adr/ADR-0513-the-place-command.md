# ADR-0513. The place command

## Context

Map makers and data packs build with `place`, and world generation, jigsaw blocks and structure blocks already place features, pieces and templates.

## Decision

- Each form of `place` takes the existing path. `template` is a structure block's load, `jigsaw` its Generate button, `feature` runs as a sapling's tree does, on a copy of the loaded chunks around the position, and `structure` is a start of the world's generator (`WorldGenerator::place_structure`) placed into such a copy.
- The copy lives in `vanilla::worldgen`, so the block rules and the generator use it.
- A placed structure ignores biomes, as in vanilla, and seeds each chunk as its decoration would, so one start gives the same blocks.
- The vanilla templates that `extract-data` keeps as JSON are read back as structures, so `place template` and structure blocks load them.
- The layout of a placed structure is worked out on the tick, while `locate` searches on a thread of its own.

## Consequences

A placed feature sees plains. Placed structures and jigsaws bring the entities of their pieces ([ADR-0546](ADR-0546-placed-pieces-bring-their-entities.md)).
