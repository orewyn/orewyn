# ADR-0234. Plugins render pictures beside the tick

## Context

A picture of some million rays costs far more than a plugin's time limit allows, orewyn has no client screen, and no Mojang texture may be in the repository ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Decision

- `host:images/render@0.1.0`, permission `host:images/render`. A plugin names a world and a view (position, angles, perspective or orthographic, size, distance, a highest y to draw) and gets a ticket. A thread of its own draws the picture, and the PNG file arrives in a later tick as a message from `host:images`.
- The thread gets the loaded chunks as the phase began. They are shared, not copied.
- The host draws natively: one ray for each pixel, each block a full cube with one colour that orewyn picked by its name, shaded by face. Water and glass let the ray through.
- Limits: 1024 pixels a side, 256 blocks of distance, 2 open renders for each plugin, 64 waiting in the instance.
- A recording keeps the picture, so a replay draws nothing.

A headless client is rejected: it needs Mojang's assets and a GPU.

## Consequences

Pictures have no block shapes, textures, light or entities. One thread draws all of them. Chunks that are not loaded show as sky.
