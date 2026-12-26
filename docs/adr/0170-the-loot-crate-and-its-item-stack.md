# 0170. The loot crate and its item stack

Status: accepted

## Context

The loot and stations milestone asks for a loot crate with no plugin or kernel dependency, which block drops, chests, mobs, fishing and later rewards use. The item stack type of the inventories (inventories milestone) is being built at the same time.

## Decision

- A crate `orewyn-loot` that depends on `orewyn-vanilla-gen` (for Java's random sources) and no other orewyn crate.
- A roll produces its own small `ItemStack`: an item ID as `Arc<str>`, a count, and the changed components as `BTreeMap<ID, JSON value>` in the form of vanilla's codecs. It is the only seam to the future item type, which converts from it.

## Consequences

The engine does not wait for the item type. Components stay data, so a new component needs no code. The conversion costs a little for each drop, and the random sources come from a generator crate; if the item type or an `orewyn-random` crate lands, the seam moves there.
