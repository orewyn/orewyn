# 0170. The loot crate and its item stack

Status: accepted

## Context

Milestone 0.5.0 asks for a loot crate with no plugin or kernel dependency, which block drops, chests, mobs, fishing and later rewards use. The item stack type of the inventories (0.2.2) is being built at the same time.

## Decision

- A crate `loam-loot` that depends on `loam-vanilla-gen` (for Java's random sources) and no other Loam crate.
- A roll produces its own small `ItemStack`: an item ID as `Arc<str>`, a count, and the changed components as `BTreeMap<ID, JSON value>` in the form of vanilla's codecs. It is the only seam to the future item type, which converts from it.

## Consequences

The engine does not wait for the item type. Components stay data, so a new component needs no code. The conversion costs a little for each drop, and the random sources come from a generator crate; if the item type or a `loam-random` crate lands, the seam moves there.
