# ADR-0754. The provider of mobs says what a mount wears

## Context

Players dress a vanilla horse or llama and give a donkey or llama a chest. Which items and mobs that concerns is gameplay, which belongs to the provider of mobs ([ADR-0736](ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

## Decision

A `Mount` says which items it wears in its body slot (`wears`) and how many columns of 3 slots its chest has (`chest`, 0 to 5). `MobAttributes::strength` gives one mob its own number of columns. The core holds no list of mobs or items for these.

The core does the rest, as vanilla does. A player dresses a grown mount by hand or in its screen, and gives it a chest with `minecraft:chest`. A dispenser does the same. A wild mount that is tamed by riding takes nothing. Sneaking and using the mount, or the inventory key of its rider, opens the screen. The mount saves its gear and what its chest holds in vanilla's NBT, and drops them when it dies.

## Consequences

- The byte forms of `Mount` and `MobAttributes` changed, so providers must be built again.
- The vanilla client has a mount screen only for the horse family and the nautiluses, so only they have one. Other mounts are dressed by hand.
- The chest item is fixed. Shears do not yet take gear off a mount.
- A mount whose strength gets smaller keeps what lies past its slots and drops it when it dies.
