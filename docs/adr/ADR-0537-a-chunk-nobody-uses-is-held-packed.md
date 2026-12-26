# ADR-0537. A chunk that nobody uses is held packed

## Context

A full chunk model is over ten times the size of its compressed form, and most chunks beyond the simulation distance are only looked at. The edge's frame, LZ4, the storage contract's chunk bytes (which lose data) and only a smaller model are rejected as the packed form.

## Decision

A chunk that has its model is *hot*. A *warm* chunk is held as a neutral packed form, zstd level 1, beside the edge's frame.

- **What is packed:** the containers of the chunk sections, the heightmaps and the light, as bytes of `orewyn_shared::world::codec` with no version, as they never leave the process. Everything else of `Chunk` moves over as the typed value it is.
- **One handle holds both forms.** The kernel's entry, the plugin snapshot and what the edge is sent hold it in place of `Arc<Chunk>`. It has the packed form, the model or both, and an identity that stands for the content. The edge's frame cache keys by that identity. A write makes a new identity and drops the packed form. The handle belongs to `model`, and the bounded zstd to `wire`. The kernel knows no packet bytes ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)).
- **Any read of a warm chunk works, on any thread.** The first one unpacks the model in place, and all readers share it. A warm chunk never answers "not loaded". A caller that only asks whether a chunk is `full` asks the status. A save, export or backup unpacks its own copy in its pool job and leaves the chunk warm, so a changed chunk may be warm.
- **A chunk is warm only if all hold:** it is at `full` with no step, light update or save under way; it is more than the simulation distance plus one chunk from every player, and no ticket makes it tick; nothing has read or written its model for 100 ticks; no template shares it. A waiting scheduled tick does not keep it hot.
- **It does not flap:** an unpacked chunk keeps its packed form until a write, so making it warm again only drops the model.
- **The tick does not wait.** Packing runs on the pool beside the tick, and the tick takes a result only if the identity is the same. When a player comes within the simulation distance plus one, the pool unpacks ahead. With one worker the tick thread packs at most 4 chunks a tick.
- **Replays record nothing of it,** as it changes no answer and no order ([ADR-0203](ADR-0203-replays-run-the-chunk-jobs-that-the-recording-counted.md)). Warm and hot chunks are never counted in anything that a plugin or client can see; a metric may.
- Hot chunks keep vanilla's paletted containers ([ADR-0186](ADR-0186-tables-are-shared-and-chunks-are-packed.md)).

## Consequences

- At the default distances ([ADR-0422](ADR-0422-settings-of-the-worlds.md)) no chunk in a standing player's view is warm; the gain is in chunks that wait out `worlds.unload-delay` and in worlds without storage.
- A failure to unpack is a defect of orewyn: the chunk counts as one that storage could not read, so it is logged and never saved over.
