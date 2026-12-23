# 0440. The ocean structures

Status: accepted

## Context

Ocean monuments, ocean ruins, shipwrecks and buried treasure are the structures of the sea. Monuments are about two thousand lines of box writes in vanilla. Ruins and shipwrecks are templates that find their height only when a chunk is decorated, and vanilla keeps that height in the piece.

## Decision

- The monument is one piece, as in vanilla: a graph of rooms drawn from the structure's random source, a shell, and rooms that place tables of boxes (`structure::monument`). The rooms are not saved; a saved monument is its building.
- Ruins and shipwrecks are pieces over the shared template placement (`features::ocean`, [ADR 0331](0331-one-template-placement-for-features-and-structures.md)). Their template names and layout draws are in `structure::ocean`.
- A shipwreck keeps the height that the first chunk to place it found, as vanilla does, because the beached one draws from that chunk's random source. A ruin measures its height again in every chunk, as vanilla does.
- The elder guardians of a monument and the drowned of a ruin are not spawned: generation writes no entities yet. The drowned marker still leaves water or air, as vanilla does.

## Consequences

The blocks, loot tables and saved piece data match vanilla in the `structures` parity set; `anvil_structure_blocks_parity` compares them. Monuments are empty of guardians until generation can write entities.

## Open differences

Over the three reference seeds two blocks differ: one-block holes in an iceberg beside the monument of seed 12345 (chunk 110, -85). They differ the same way with no monument placed, so they belong to terrain generation; `anvil_structure_blocks_parity` allows a one-block hole in solid iceberg ice until the cause is found.

A template leaves a tall seagrass half without its other half, which the shape updates of the placement turn into air ([ADR 0430](0430-template-pieces-and-their-shape-updates.md)). The recorded chunks may hold water there, or air where orewyn has water, because vanilla's fluid ticks run or not before it saves; the test allows air next to water under the sea level.
