# ADR-0737. A plugin moves the bees of a hive

## Context

Hives are not core ([core](../design/core.md)), and a plugin that runs them must keep a bee in the block entity and bring it back ([#2361](https://github.com/orewyn/orewyn/issues/2361)). A plugin reads and sets block entities, but cannot save a live entity. `host:entities/write.restore` places saved NBT, without what orewyn keeps beside vanilla's data.

## Decision

`host:entities/write` gets `enter-hive` and `leave-hive`. The core saves and revives the entity in the form that it already uses for its own hives, so the plugin does not write entity NBT. A hive takes at most 64 entities from a plugin.

The switch `vanilla:hives` turns off the timed release, the entry of bees and the harvest of honey. A broken hive still lets its bees out, and a drop with Silk Touch still keeps them: the block entity is gone before a plugin could act, and the bees would be lost.

## Consequences

- A plugin reads the `bees` of the block entity to know who is inside, and counts their time itself.
- A vanilla bee mind still flies home and waits at the entrance. The plugin takes it in by its UUID.
- The calls are only for hives. Another block entity that holds entities needs its own.
