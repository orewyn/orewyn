# ADR-0518. Plugins name placed entities by UUID

## Context

A minigame or lobby needs to find and change the stands, frames and carts of its map. Those have no plugin number and live in chunk data ([ADR-0262](ADR-0262-placed-entities-live-in-their-chunk.md)).

## Decision

- `host:entities/read.placed` lists the armour stands, item frames, paintings, end crystals, minecarts and boats of the loaded chunks within a radius of a point, nearest first, each with UUID, type, place, rotation, frame turn and items. The kernel publishes them at the end of each tick once a plugin imports the call.
- `host:entities/write` changes them by UUID: `turn-stand`, `dress-stand` and `set-frame`. A change applies at the end of the tick and does nothing when the entity is gone or of another kind, so no handle goes stale.
- `dress-stand` also fills slots that `DisabledSlots` shuts, and `set-frame` drops nothing.
- A turn is written back into the entity's stored NBT, which otherwise is saved verbatim.

## Consequences

- The kernel copies every placed entity, cart and boat of the loaded chunks each tick while a plugin imports `placed`.
- Plugins cannot pose a stand's limbs, change paintings, or move or empty carts and boats.
