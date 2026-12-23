# 0660. Plugins render pictures beside the tick

Status: accepted

## Context

A plugin cannot take a picture of a world: for a map on a web page, a preview of an arena or a share of a build. A plugin could read the blocks and draw in its own sandbox, but a picture of some million rays costs far more than its time limit allows. orewyn has no client, so there is no screen to capture, and no Mojang texture may be in the repository ([ADR 0012](0012-vanilla-data-not-committed.md)).

## Decision

- `host:images/render@0.1.0`, permission `host:images/render`. A plugin names a world and a view (position, angles, perspective or orthographic, size, distance, a highest y to draw) and gets a ticket. A thread of its own draws the picture, and the PNG file arrives in a later tick as a message from `host:images`, as a structure search answers ([ADR 0390](0390-structure-searches-run-beside-the-tick.md)).
- The thread gets the loaded chunks as the phase began. They are shared, not copied, so the call costs little in the tick.
- The host draws natively: one ray for each pixel, each block a full cube with one colour that orewyn picked by its name, shaded by face. Water and glass let the ray through.
- Limits: 1024 pixels a side, 256 blocks of distance, 2 open renders for each plugin, 64 waiting in the instance.
- A recording keeps the picture, so a replay draws nothing.

## Alternatives

- Draw in the plugin from `host:blocks/read`: no new host code, but it cannot finish within the limits of a call.
- A headless client: it needs Mojang's assets and a GPU.

## Consequences

`ponytail:` no block shapes, textures, light or entities; upgrade path: shapes from the collision data and light from the chunk. One thread draws all pictures; upgrade path: the rows of a picture on a job pool. Chunks that are not loaded show as sky; upgrade path: the renderer reads them as `host:blocks/read.fetch` does ([ADR 0641](0641-plugins-fetch-unloaded-chunks.md)), off the tick thread.
