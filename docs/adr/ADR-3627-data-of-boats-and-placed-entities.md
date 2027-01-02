# ADR-3627. Plugins change the data of boats and placed entities through `host:nbt`

## Context

[ADR-0727](ADR-0727-plugins-read-and-change-data-as-nbt.md) gave plugins what vanilla's `/data` does, but boats, armour stands, frames, paintings, end crystals and cushions live with their chunks and answered that there is no such entity.

## Decision

`host:nbt` reads and changes each of them as the compound that a save writes, without `id`. `UUID` and `Passengers` stay. A boat shows the UUID that plugins know it by. What hangs is placed by its block, face and variant, as vanilla does. A move goes only to a loaded chunk.

## Consequences

A boat's leash does not change through its data. A move into a chunk that is not loaded is refused, where vanilla would move the entity there. `Motion` of a placed entity is kept and saved, but nothing moves by it.
