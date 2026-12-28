# ADR-0749. Each mob has the attributes that its provider gives it

## Context

The provider of mobs says how a type is ridden ([ADR-0736](ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)). Vanilla gives each horse its own speed, jump strength and health, and tames one by riding it.

## Decision

A mind of `orewyn:mobs/api` sets `MobAttributes` on its mob with `MobAction.attributes`: `movement_speed`, `jump_strength` and `max_health`. The core keeps them, saves them with the mob and uses them in place of those of the type. For a mount, it tells them to the client and checks the moves against them. `MobSense` tells the mind what its mob has, and for a baby what both parents have; the mind chooses the baby's values.

A `Mount` with `breaks_in` is got on without its saddle, is steered only with it and takes it only when it has an owner. `MobAction.tames` gives a mob without an owner to the rider who steers. Who is tamed, and when, is the mind's choice.

The types that vanilla builds as a horse save `Tame` and `Owner` and no `Sitting`, sync only the flag of a tamed horse and are not told to sit. Whether the baby of a tamed parent is born wild is the rule `wild_young` of the provider.

## Consequences

- The byte forms of `MobRules`, `Mount`, `MobBatch` and `MobAnswer` changed, so providers must be built again.
- The values of the parents are not saved. A baby that unloads before its mind saw them gets values as a new mob does.
- The `flying_speed` of a mount stays that of its type.
- The `attributes` list of a mob that vanilla saved is not read, and the values are not written to it.
