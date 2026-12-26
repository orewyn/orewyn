# ADR-0113. Accepted differences between orewyn's and vanilla's world upgrade

## Context

Upgrades are compared with vanilla's, and some differences are not worth removing.

## Decision

These differences are accepted:

- **Biomes.** Vanilla makes the biomes of a chunk from before 26.1 again and takes a few `lush_caves` cells from its current generator. orewyn zooms the biomes that the chunk had. The client test allows this in at most 1 of 5000 positions.
- **A neighbour that is not stored** repeats the biomes at the edge of the chunk. Vanilla generates it.
- **`level.dat`** keeps the generator copies of the seed from before 1.19, which vanilla drops when it next saves.
- **Trial spawners** from 1.21 keep their inline configs, where vanilla writes registry IDs.
- **Item stacks** of an entity are upgraded wherever their key is. Vanilla knows them by entity type and leaves a few in the old form.
- **Values that a running server changes** (times, `LastUpdate`, data pack lists) are not compared.
