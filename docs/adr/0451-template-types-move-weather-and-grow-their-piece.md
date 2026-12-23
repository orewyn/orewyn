# 0451. A template type can move, weather and grow its piece

Status: accepted

## Context

Igloos and ruined portals are template pieces ([ADR 0430](0430-template-pieces-and-their-shape-updates.md)) that do more than place a template. An igloo turns about its own pivot, keeps water out, and moves down onto the ground at each placement, so its saved box differs from the box it was laid out with. A ruined portal is placed by one chunk alone, runs five processors and then grows netherrack, magma, vines and leaves around itself.

## Decision

- `TemplateType` has default methods for the pivot, the waterlogging, the extra processors (as the JSON that the worldgen data writes), where the template goes and may write, what follows the placement, the box and restoring it. The piece itself stays one type.
- An igloo keeps how far it moved in the chunks, as a settled height ([ADR 0452](0452-a-piece-keeps-its-settled-height-in-the-chunks.md)).
- Every template piece replaces its jigsaw blocks with their final state, as vanilla does.
- In a decoration, a block keeps its block entity when only its state changes. A chest keeps its loot table when a neighbour changes its shape.
- A sign saves no filtered lines that say what its lines say.

## Consequences

A new template structure with its own rules adds one type. The growth of a ruined portal reaches 14 blocks from its centre, inside the chunks that the centre's decoration may write.
