# 0167. Structure starts are computed in the generator crate, from templates converted to JSON

Status: accepted

## Context

Milestone 0.1.5 needs the structures of every chunk before the features step can place them. A structure start depends on the structure set's placement, on the biome at its generation point, on terrain heights and, for jigsaw structures, on the size and jigsaw blocks of structure templates. The templates are gzip NBT files inside the server jar, which the data generator does not write, and `loam-vanilla-gen` must not depend on `loam-protocol`, which holds the NBT codec.

## Decision

- `loam_vanilla_gen::structure` holds placements, structure sets, generation points, template pools and the jigsaw assembly. It reads terrain through `TerrainGenerator::base_column`, which runs the noise and aquifer of one column, as `getBaseColumn` does.
- `cargo xtask extract-data` unpacks `data/minecraft/structure` from the jar and converts each template to JSON (`size`, `palettes`, `blocks`, block entity `nbt`). Entities are dropped. The generator reads JSON only, so no second NBT codec and no new dependency is needed.
- Parity is checked against `reference/StructureReference.java`, which runs the server's own `ChunkGeneratorStructureState`, `StructureSet` and `JigsawPlacement` over three seeds, and commits only positions, boxes and template names ([ADR 0133](0133-recorded-vanilla-results-as-test-data.md)).
- Pieces are built for jigsaw structures only. For the other types a start records where and which, not what it is made of.

## Consequences

Stronghold, temple, ship and the other coded pieces can be added one module at a time. Until then they have no bounding box, so they make no references and shape no terrain. The mineshaft is tested for its biome at y 50 instead of after its corridors move it; where a cave biome lies between the two, Loam can start one that vanilla does not. The Nether and End structures are not generated, because their terrain is not ported.
