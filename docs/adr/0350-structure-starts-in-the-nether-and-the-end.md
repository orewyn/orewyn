# 0350. Structure starts in the Nether and the End

Status: accepted

## Context

[ADR 0167](0167-structure-starts-and-templates.md) computed structure starts for the overworld only. The generation points assumed its heights (Y -64 to 319, sea level 63), and the server ran no structure step for `vanilla:nether` and `vanilla:end`.

## Decision

- A generation point reads its heights from the dimension. The noise range and the sea level come from the noise settings (vanilla's `WorldGenerationContext`), and the limits of the level come from the dimension type (`LevelHeightAccessor`).
- A dimension tries only the structure sets that have a biome its biome source can give (`possibleStructureSets`). Without this, a Nether chunk would compute stronghold ring positions and lay out mineshafts.
- The server runs the structure step for all three vanilla stems.
- Fortresses, nether fossils and end cities record where they start, not their pieces. Bastion remnants are jigsaw structures, so they have pieces and save chunk data.
- The test data is a second output of `reference/StructureReference.java`, `structure_dims.txt`, with the generation point of each start, because a start without pieces has no box to compare.

## Consequences

Nether fossils, fortresses and end cities save no chunk data and shape no terrain until their pieces are built. Nether fossils have `beard_thin` terrain adaptation, so the terrain around them differs from vanilla until then.
