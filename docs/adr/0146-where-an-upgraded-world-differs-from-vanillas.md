# 0146. Where an upgraded world differs from vanilla's

Status: accepted

## Context

The parity check compares orewyn with the vanilla server's upgrade of worlds from 1.18.2, 1.19.4, 1.20.6, 1.21.1 and 26.4. `--forceUpgrade` output is compared with the fixers' output; what a client sees is compared with the world after vanilla loaded it.

## Decision

These differences are accepted:

- **Biomes.** When vanilla loads a chunk from before 26.1 it makes the biomes again and takes a few cells of `lush_caves` from the current generator. orewyn zooms the biomes that the chunk had, with the world seed, as vanilla does. The client test allows vanilla to have `lush_caves` where orewyn has the old biome, in at most 1 of 5000 positions.
- **A neighbour that is not stored** repeats the biomes at the edge of the chunk. Vanilla generates it.
- **`level.dat`** keeps the generator copies of the seed from before 1.19, which vanilla drops when it next saves.
- **Trial spawners** from 1.21 keep their inline configs, where vanilla writes registry IDs.
- **Item stacks** of an entity are upgraded wherever their key is, on any entity. Vanilla knows them by entity type, so it leaves a few, such as a thrown snowball's, in the old form ([ADR i0191](i0191-entity-data-is-upgraded-as-it-loads.md)).
- **Values that a running server changes** (times, `LastUpdate`, data pack lists) are not compared.

## Consequences

Each is named in the code with a `ponytail:` comment or in the test that ignores it. Upgrade paths: ask the world's generator for biomes; a table of vanilla's trial configs.
