# 0330. One piece interface for all structures

Status: accepted

## Context

orewyn built jigsaw pieces and mineshaft boxes as two unrelated lists, and no structure placed a block. Six groups of structures are to be ported in parallel, each with layout, blocks and saved data.

## Decision

- Every start is a list of pieces behind one trait, `structure::piece::StructurePiece`: its box, `post_process` for the chunk being decorated, the jigsaw data the beardifier needs, and its saved form. `AfterPlace` is `Structure.afterPlace`.
- The decoration of a chunk places, in each generation step and before that step's features, the starts of every structure of the step that reach the chunk. The random source is seeded once per structure with its index among all structures of the step. Starts of one structure come in the order of vanilla's long set of references.
- `FeatureWorld` holds the structures of the seed, so the terrain it makes adapts to them too.
- Coded pieces share `structure::coded::Frame`: local coordinates, the block writers of `StructurePiece` and the move to the ground. `StateRegistry::rotate` and `mirror` turn block states property by property instead of block class by block class.
- A chunk saves a start only when all of its pieces have a saved form.

## Consequences

A new structure adds pieces and nothing else in the decoration, the beardifier or storage. A block with a property that turns in a new way needs a case in `turn.rs`. A piece must write only inside the chunk box and keep nothing that depends on which chunk was decorated first.
