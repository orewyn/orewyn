# i1367. Plugins name placed entities by UUID

Status: accepted

## Context

A minigame or lobby needs to find the armour stands, item frames, paintings and carts of its map and change them. A plugin names the entities that it spawns by number. Those that players or a map placed have no number, and they live in chunk data ([ADR i0190](i0190-placed-entities-live-in-their-chunk.md)), not in the store.

## Decision

- `host:entities/read.placed` lists those of the loaded chunks within a radius of a point, with minecarts and boats, nearest first. Each has its UUID, type, place, rotation, frame turn and items. The kernel publishes them at the end of each tick once a plugin imports the call.
- `host:entities/write` changes them by UUID: `turn-stand`, `dress-stand` and `set-frame`. A change applies at the end of the tick and does nothing when the entity is gone or of another kind, so a plugin needs no handle that can go stale.
- A plugin is not a player: `dress-stand` also fills slots that `DisabledSlots` shuts, and `set-frame` drops nothing.
- A turn is written back into the entity's stored NBT, which otherwise is saved verbatim.

## Consequences

- A lobby or minigame can use the stands and frames that its map was built with.
- The kernel copies every placed entity, cart and boat of the loaded chunks each tick while a plugin imports `placed`.
- Posing a stand's limbs, changing paintings and moving or emptying carts and boats are not built.
