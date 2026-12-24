# i0193. Generation writes structure entities from one list

Status: accepted

## Context

An end city ship hangs an item frame with an elytra ([issue 193](https://github.com/orewyn/orewyn/issues/193)). Until now generation wrote one kind of entity, the chest minecart of a mineshaft, from a list of its own ([ADR i0762](i0762-mineshaft-chest-minecarts.md)), which foresaw a general list with the second kind.

## Decision

- A decoration's `ChunkData` keeps one list of `StructureEntity` values, a chest minecart or an item frame, and `ChunkChanges` carries what a decoration added to it.
- The generator writes each into the chunk model of its kind: minecarts as saved carts, frames into `Chunk::placed` ([ADR i0190](i0190-placed-entities-live-in-their-chunk.md)).
- A frame that generation hangs has no saved NBT, so storage writes its stack from the typed field.
- Its UUID comes from its block and face, so that a chunk generated again holds the same entity and the structure's random draws nothing more than vanilla's.

## Consequences

A new kind of structure entity is a variant and one conversion. Mobs still need their types first. The armour stands of village templates need template entities, which generation read later ([ADR i0882](i0882-template-armour-stands.md)). The UUID of a frame differs from vanilla's, which is random.
