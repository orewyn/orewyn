# i1354. The place command

Status: accepted

## Context

Map makers and data packs build with `place`. World generation, jigsaw blocks and structure blocks already place features, pieces and templates, each through its own path into the running world.

## Decision

- Each form of `place` takes the path that already exists. `template` is a structure block's load, `jigsaw` its Generate button, `feature` runs as a sapling's tree does, on a copy of the loaded chunks around the position, and `structure` is a start of the world's generator (`WorldGenerator::place_structure`) placed into such a copy.
- The copy lives in `vanilla::worldgen`, so that both the block rules and the generator use it.
- A placed structure ignores biomes, as vanilla's does, and seeds each chunk as its decoration would, so that the same start gives the same blocks.
- The vanilla templates that `extract-data` keeps as JSON are read back as structures, so that `place template` and structure blocks load them.
- The layout of a placed structure is worked out on the tick. One command of an operator can afford that; `locate` searches on a thread of its own because a search can take seconds.

## Consequences

- A generator plugin places no structures until the contract has a call for it.
- A placed structure or jigsaw brings the entities of its pieces ([ADR i1479](i1479-placed-pieces-bring-their-entities.md)). A placed feature sees plains; the upgrade path is the chunks' biomes.
- The recording in `tests/vanilla/blocks/cases/place_command.json` holds `template`, `jigsaw` and `feature` to vanilla. Its recorder now fixes the level seed.
