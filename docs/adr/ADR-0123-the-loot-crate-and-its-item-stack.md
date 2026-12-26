# ADR-0123. Loot rolls produce their own item stack

## Context

Block drops, chests, mobs, fishing and other rewards share the loot engine, which must not depend on the kernel or the plugin model.

## Decision

- The loot engine is the module `orewyn::vanilla::loot`. It uses the Java random sources of `vanilla::worldgen`.
- A roll produces its own small `ItemStack`: an item ID as `Arc<str>`, a count, and the changed components as `BTreeMap<ID, JSON value>` in the form of vanilla's codecs. It is the only seam to the instance's item type, which converts from it.

## Consequences

Components stay data, so a new component needs no code. The conversion costs a little for each drop.
