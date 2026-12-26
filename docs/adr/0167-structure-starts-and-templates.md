# 0167. Structure starts are computed in the generator crate, from templates converted to JSON

Status: accepted

## Context

The structures milestone needs the structures of every chunk before the features step can place them. A structure start depends on the structure set's placement, on the biome at its generation point, on terrain heights and, for jigsaw structures, on the size and jigsaw blocks of structure templates. The templates are gzip NBT files inside the server jar, which the data generator does not write, and `orewyn-vanilla-gen` must not depend on `orewyn-protocol`, which holds the NBT codec.

## Decision

- `orewyn_vanilla_gen::structure` holds placements, structure sets, generation points, template pools and the jigsaw assembly. It reads terrain through `TerrainGenerator::base_column`, which runs the noise and aquifer of one column, as `getBaseColumn` does.
- The generator reads the templates as `cargo xtask extract-data` converts them to JSON ([ADR 0211](0211-structure-templates-are-extracted-as-json.md)), the same files that features read. No second NBT codec and no new dependency is needed.
- Parity is checked against `reference/StructureReference.java`, which runs the server's own `ChunkGeneratorStructureState`, `StructureSet` and `JigsawPlacement` over three seeds, and commits only positions, boxes and template names ([ADR 0133](0133-recorded-vanilla-results-as-test-data.md)).
- Pieces are built for jigsaw structures, and mineshafts get their piece boxes, because their height and so their biome test depend on them. For the other types a start records where and which, not what it is made of.

## Consequences

Stronghold, temple, ship and the other coded pieces can be added one module at a time. Until then they have no bounding box, so they make no references and shape no terrain. The server places structures in the overworld only; the Nether and End structures are not generated yet.
