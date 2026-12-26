# i1529. Plugin generators answer searches and fill their chunks

Status: accepted

## Context

A native generator can be searched by `/locate`, place structures, find a spawn point, add entities and blend with the chunks of an older version. A plugin generator had `statuses`, `generate`, `spawn` and `dimension-types` only, and its spawn point was not asked, as plugins load after the worlds open.

## Decision

- Searching, placing and animals are a second engine contract, `orewyn:world-gen/structures`, which the generator's plugin may provide beside `orewyn:world-gen/api`. A generator without structures does not change.
- A generator adds entities and structure data under vanilla's keys in the chunk's opaque part (`Chunk::add_entity`, `Chunk::set_saved`). The host moves the entities into the chunk model when the chunk comes back, so they run at once, and gives a UUID where one is missing.
- The host asks a generator for the spawn point once the plugins have loaded, for a world whose config and storage give none.
- `host:old-chunks/read` gives the stored chunk of an older version. The plugin asks for the ones it blends with, so the kernel learns no distance of blending.

## Consequences

`place` returns blocks, block entities and entities; unlike a native generator it does not see the world it places into. Only the worlds of the config have old chunks to read. An old chunk that blending heights were computed for is not written back. A generator's block entity names its type under `id`.
