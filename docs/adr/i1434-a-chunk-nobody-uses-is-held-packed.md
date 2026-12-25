# i1434. A chunk that nobody uses is held packed

Status: accepted

## Context

The kernel holds each loaded chunk as a full model of about 34 KB, and the edge keeps its frame of 2.6 to 2.8 KB once it was sent. Most chunks beyond the simulation distance are only looked at ([#330](https://github.com/orewyn/orewyn/issues/330)). [#1407](https://github.com/orewyn/orewyn/issues/1407#issuecomment-8069486790) measured the forms that such a chunk can take, on generated and lit overworld chunks with no features:

| Form | Bytes | To make it | Back to a model |
|---|---|---|---|
| Model, as today | 33,500 to 33,900 | | |
| zstd level 1 | 2,800 to 3,050 | 0.07 ms | 0.04 ms, and 0.055 ms for the containers |
| LZ4 | 5,000 to 5,600 | 0.036 ms | 0.021 ms, and the same 0.055 ms |
| The edge's frame | 2,600 to 2,800 | made already | 0.05 ms, and the same 0.055 ms |

Four facts of the code shape the decision:

- **Three places hold the model**: the kernel's entry, the snapshot that plugins read (`Worlds`), and, by a weak pointer, the edge's frame cache, which uses the address of the model as its key. Packing the entry alone frees nothing, and dropping the model loses the frame.
- **The chunk bytes of the storage contract (`encode_chunk`) are not lossless.** They leave out entities, falling blocks, claims and plugin data.
- **Reads come from anywhere**: plugins on any thread, light, the spawn cycle, mobs, projectiles. A list of the callers that must first make a chunk hot would never be complete.
- **The default simulation distance is 10, as is the default view distance** ([ADR i0794](i0794-settings-of-the-worlds.md)). #330 and #1407 assumed 2.

## Decision

**A chunk that nothing uses is held as a neutral packed form, zstd level 1, beside the edge's frame** (option 2 of [#1434](https://github.com/orewyn/orewyn/issues/1434)). Such a chunk is *warm*; one that has its model is *hot*.

**What is packed.** The containers of the chunk sections, the heightmaps and the light, which are nearly all of the bytes. Everything else of `Chunk` (block entities, ticks, entities, claims, plugin data, the opaque part, status) moves over as the typed value it is. So nothing can be lost, a new field of `Chunk` needs no codec, and the status is read without unpacking. The bytes are those of `orewyn_shared::world::codec` for these three parts, with no version: they never leave the process.

**One handle holds both forms.** The entry, the plugin snapshot and what the edge is sent hold the same handle in place of `Arc<Chunk>`. It has the packed form, the model, or both, and an identity that stands for the content. The frame cache keys by that identity, so a frame outlives the model. A write makes a new identity and drops the packed form. The handle belongs to `model`, which the kernel and the edge both may use; the bounded zstd of `storage::zstd` moves to `wire`, where `model` can reach it. The kernel still knows no packet bytes ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)).

**Any read of a warm chunk works, on any thread.** The first one unpacks the model in place, and all readers share it. A warm chunk never answers "not loaded", and no caller asks for heat first. A hot read costs one atomic load more than today. A caller that only asks whether a chunk is `full` asks the status. Work that passes over every chunk once (a save, an export, a backup) unpacks a copy for itself in its pool job and leaves the chunk warm, so a changed chunk may be warm and is saved from there.

**What makes a chunk warm.** All of these hold:

- it is at `full`, and no step, light update or save of it is under way;
- it is more than the simulation distance plus one chunk from every player, and no ticket makes it tick;
- nothing has read or written its model for 100 ticks;
- no template shares it, since the template holds the model anyway.

A waiting scheduled tick does not keep a chunk hot, unlike #330 asks: it waits in the kernel's queue and cannot run there, and an ocean would never be warm.

**It does not flap.** The extra chunk of distance and the 100 ticks are the margin. Besides, a chunk that was unpacked keeps its packed form until a write, so making it warm again only drops the model. That costs 3 KB for each such hot chunk.

**The tick does not wait for it.** Packing runs on the pool beside the tick, and the tick takes a result only if the identity is still the same. When a player comes within the simulation distance plus one, the pool unpacks ahead, a whole chunk of walking before the chunk ticks. A read that comes sooner, as after a teleport, unpacks where it is, 0.1 ms for a chunk. With one worker there is no pool: the tick thread packs at most 4 chunks a tick.

**Replays record nothing of it.** Whether a chunk is warm changes no answer and no order, so it is no input of the kernel, unlike the chunk jobs of [ADR 0402](0402-replays-run-the-chunk-jobs-that-the-recording-counted.md). Warm and hot chunks must never be counted in anything that a plugin or a client can see; a metric may.

**Hot chunks keep vanilla's paletted containers** ([ADR 0266](0266-tables-are-shared-and-chunks-are-packed.md)). Making them smaller is [#328](https://github.com/orewyn/orewyn/issues/328), which does not depend on this: the fixed part and the heightmaps first, and block storage under 4 bits only after it is measured on chunks with features.

## Options that lost

- *The edge's frame as the warm form*: no second copy and 3 KB less for each chunk that was sent. But the kernel would need the edge to read its own world, a second protocol variant would need a second reader, a chunk that was never sent has no frame, and the packet lacks two heightmaps.
- *LZ4*: saves about 0.05 ms for each chunk there and back, off the tick, for 2.2 to 2.6 KB more for as long as the chunk stays.
- *zstd level 3 or 9*: 2 to 11 % smaller for 1.2 to 5 times the CPU.
- *The storage contract's chunk bytes*: they lose data, as above.
- *Only a smaller hot model*: ends near 20 KB. Worth doing, but no substitute at a high view distance.

## Consequences

A warm chunk with its frame takes about 6 KB in place of about 36 KB, plus its block entities and entities as they are.

What that gives depends on the two distances. For one player who stands still, counted from the squares and the figures above:

| View distance | Simulation distance | Warm chunks | Chunk memory |
|---|---|---|---|
| 10 (default) | 10 (default) | 0 of 441 | unchanged |
| 10 | 5 | 272 of 441 | about half |
| 16 | 10 | 560 of 1,089 | about 0.6 times |
| 32 | 10 | 3,696 of 4,225 | about 0.3 times |

At the defaults the gain is in the chunks that wait out `worlds.unload-delay` behind a moving player and in the ones that a world without storage keeps. For a player who stands still at the defaults, only #328 cuts chunk memory.

The spawn cycle reads chunks of a player's whole footprint, which is made of sections of 8 by 8 chunks, so at a small simulation distance it keeps more chunks hot than the table says. #330 measures how many.

The compressed sizes are for terrain with no features. #330 measures them with features and entities before it sets a budget.

Every use of `Arc<Chunk>` outside a job changes to the handle: about 20 files. A failure to unpack is a defect of orewyn; the chunk then counts as one that storage could not read, so it is logged and never saved over.
