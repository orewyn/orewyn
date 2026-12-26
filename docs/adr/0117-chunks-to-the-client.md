# 0117. Chunks to the client

Status: accepted

## Context

Track A of the overworld milestone sends chunks. The kernel knows no Java packet ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)); the edge knows no chunk loading.

## Decision

- The kernel keeps, for each client, the chunks that it queued (`Stream`). Each tick it queues `ViewCenter`, `Forget` and `Chunks` commands with neutral `Arc<Chunk>` values, nearest first, at most 32 chunks a tick. Only chunks at `full` are sent. A world that loads no chunks sends none, so the void worlds of earlier milestones behave as before.
- The edge turns a chunk into one `level_chunk_with_light` by copying the paletted containers with no repacking: two shorts (blocks that are not air, fluids), the block container, the biome container, as in the 1.21.5 format where the data array has no length prefix. It sends the heightmaps that the client reads (world surface, ocean floor, motion blocking, without leaves). Light sections that are all zero go in the empty masks; sections that are not lit go in neither.
- The edge holds the queue and paces it: one batch between `chunk_batch_start` and `chunk_batch_finished` at a time, sized by the rate in the client's `chunk_batch_received` (9 chunks a tick before the first answer, as vanilla). A chunk that the kernel forgets while it still waits is dropped without a packet.
- The view distance and simulation distance in the join packet come from the config.
- `ponytail:` block entities are not sent, because the chunk model keeps their NBT with no type. Upgrade path: map the NBT `id` to the block entity type registry in the edge.
- The test client decodes chunk packets into the chunk model and answers each batch, so tests ask it for the block, biome and light at a position.

## Consequences

The wire format follows the wiki for the current version and is checked only against the test client until a vanilla client has joined an orewyn world. The vanilla client check belongs to the acceptance criteria of the overworld milestone.
