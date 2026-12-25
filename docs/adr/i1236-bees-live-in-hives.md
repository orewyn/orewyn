# i1236. Bees live in the block entity of their hive

Status: accepted

## Context

A bee that goes into a hive leaves the world and comes out later, also after a restart. A hive
needs its bees saved with the chunk, a mind needs to know where flowers and hives are, and a
mind only sees what the kernel hands it ([ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md)).

## Decision

- The bees inside are only in the block entity, under vanilla's `bees` key, each as its whole
  entity. `HiveFormat` reads and writes them, so worlds of vanilla and generated nests work.
- The kernel (`kernel/hives`) counts their time once a second, lets them out, adds the honey,
  and frees them when the hive breaks without a drop that keeps them.
- What a bee needs to know comes in `MobSenses::forage`: its nectar, whether it is night or
  rains, and, once a second, the nearest flower and hive. The goals that use them are in
  `vanilla:mobs` like every other goal.
- The nectar is the flag in the bee's metadata, which is saved with the entity.

## Consequences

No state about bees lives only in memory but what a mind remembers from its last look. A bee
comes out up to a second later than in vanilla, and an occupied hive marks its chunk as changed
once a second. Plugins cannot make their own mobs live in hives.
