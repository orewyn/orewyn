# 0430. One template piece for coded structures, with vanilla's shape updates

Status: accepted

## Context

End cities and woodland mansions, and later igloos, ruined portals and others, are coded structures whose pieces are each one structure template (`TemplateStructurePiece`). Vanilla places them without `knownShape`, so fences, stairs, panes and walls take their shape from the neighbours, which may belong to another piece or to the terrain.

## Decision

- `features::template_piece::TemplatePiece` is the one piece for them: template, position, turn, mirror, ignored blocks and box. A `TemplateType` adds the saved piece ID and keys and the handling of data markers. It sits in `features`, beside the jigsaw piece, because template placement is private to it.
- `Placement::known_shape` is off for these pieces. Placement then runs `updateShapeAtEdge` over the faces of the placed blocks and `updateFromNeighbourShapes` for each placed block. Both use the `updateShape` rules of generation (`features::promote::update_shape`), which post-processing uses too, so the module `worldgen` does not depend on `blocks`.
- Jigsaw and feature templates keep `known_shape` on.
- A data marker that spawns a mob draws from the region random source what the mob's `finalizeSpawn` draws, although the mob is not spawned: plants decorated later in the chunk (pale moss carpets) draw from the same source.

## Consequences

A new template structure adds a layout and a `TemplateType`. A block that the generation rules lack keeps the shape of its template; its rule goes in `features::promote`, as for wall banners. Entities of data markers (shulkers, the elytra item frame, evokers, vindicators, allays) are not generated yet.
