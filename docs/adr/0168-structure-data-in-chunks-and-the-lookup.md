# 0168. Structure data reaches chunks as opaque NBT; the lookup stays a library function for now

Status: accepted; the host service is now built ([ADR 0390](0390-structure-searches-run-beside-the-tick.md))

## Context

Vanilla keeps a chunk's structure starts and references under its `structures` key. The chunk model has no place for them, `orewyn-vanilla-gen` must not know NBT, and a new field of `Chunk` would change the chunk byte format that every contract shares. The structures milestone also asks for `nearest(world, structure, position, radius)` as a host service.

## Decision

- The generator describes the data with the neutral types of `orewyn_shared::world::structures`. `orewyn_anvil::structures_opaque` turns them into the compound that goes into the chunk's opaque part, which storage already writes back unchanged. The server hands that function to `VanillaOverworld`.
- Only jigsaw starts and their references are written. The other types have no pieces yet, and vanilla treats a start without pieces as broken.
- `WorldStructures::nearest` is the lookup. The host service waits until something calls it (`/locate` in the chat and commands milestone), so no contract is added before a user of it exists.

## Consequences

A world that orewyn saves carries its jigsaw structures for vanilla to read and place. Structures of the other types are missing from chunks that orewyn generated, even when vanilla finishes them. The host service and the skill text that the structures milestone lists are still open.
