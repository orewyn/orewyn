# ADR-0744. The mind that names a mate chooses the type of the baby

## Context

A plugin runs the mobs of a world ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)). The core bred two mobs of one type only, so a provider could not make a mule from a horse and a donkey ([#2384](https://github.com/orewyn/orewyn/issues/2384)).

## Decision

`MobAction` of `orewyn:mobs/api` carries `baby`, the type of the baby of `mate`. Two mobs of different types have a baby only when `baby` names a mob, so the provider allows each pair by that answer. Without `baby`, mates of one type have a baby of that type, as before. `MobNear` says whether a mob of another type is in love.

The `breeding` rule of the mob that names the mate counts for both parents and the baby. The baby takes the looks of a parent only when that parent has the baby's type.

## Consequences

- The core has no table of pairs. A provider can make any mob from any two that love.
- A mule or other baby of a third type has no breeding rule of its own at birth: its growth is that of the parent that named the mate.
- What a looks value means depends on the type, so a baby of a third type looks like a new mob of its type until a mind changes it.
- The byte forms of `MobBatch` and `MobAnswer` changed, so providers must be built again.
