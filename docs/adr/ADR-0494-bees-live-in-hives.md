# ADR-0494. Bees live in the block entity of their hive

## Context

A bee in a hive leaves the world and comes out later, also after a restart, and a mind sees only what the kernel hands it ([ADR-0240](ADR-0240-the-vanilla-mobs-are-a-native-module.md)).

## Decision

- The bees inside are only in the block entity, under vanilla's `bees` key, each as its whole entity. `HiveFormat` reads and writes them.
- The kernel (`kernel/hives`) counts their time once a second, lets them out, adds the honey and frees them when the hive breaks without a drop that keeps them.
- A bee gets its nectar, whether it is night or rains and, once a second, the nearest flower and hive in `MobSenses::forage`. The goals that use them are in `vanilla:mobs`.
- The nectar is the flag in the bee's metadata, saved with the entity.

## Consequences

A bee comes out up to a second later than in vanilla, and an occupied hive marks its chunk as changed once a second. Plugins cannot make their own mobs live in hives.
