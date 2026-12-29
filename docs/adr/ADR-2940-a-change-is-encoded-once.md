# ADR-2940. A change that many clients get is encoded once

## Context

Each connection built, encoded and compressed the packets of a changed chunk section, block entity, light update or appearing entity again, so N viewers cost N encodes of the same bytes.

## Decision

- The kernel shares one `ChunkChange` and one `EntitySpawn` among all viewers, as it shares an entity's update. `PlayerCommand::ChunkChanged` and `Tracked::Spawn` hold an `Arc`.
- The edge frames each once, caches the frames by the address of the value, and queues them for every viewer. Only encryption is done for each client.
- A client that is told something else gets frames of its own: one with fake blocks in the chunk, and each viewer of an NPC, whose skin may be the viewer's.

## Consequences

- A proxy gets a change for each player over the link, so its edge still encodes it for each. Its chunks are shared.
- A light section is copied from the chunk into the packet and from the packet into the frame: the generated codecs own their bytes, and codecs are not written by hand.
