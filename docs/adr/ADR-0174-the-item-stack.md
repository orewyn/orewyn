# ADR-0174. The item stack keeps its item, count, damage and the rest as NBT

## Context

Inventories, player files, block entities, packets, item entities and trades need one stack type. Vanilla stacks carry about a hundred data components, and the kernel reads few of them.

## Decision

- `orewyn::model::item::ItemStack`: a shared `ItemKind` (name, registry ID, stack limit, durability, equipment slot, tool rules, fuel time), a count, the `damage` component, and every other changed component as the bytes of a network NBT compound.
- Storage reads and writes those bytes, and the edge turns the ones it knows into packet components.
- A stack keeps at most 32 KiB of component data; packet decoding already budgets it ([ADR-0154](ADR-0154-size-budget-for-client-data.md)).
- The loot engine's stack ([ADR-0123](ADR-0123-the-loot-crate-and-its-item-stack.md)) converts to this one.

## Consequences

A vanilla stack keeps its components through orewyn without code for each. Two stacks share a slot only when their component bytes are equal, so the same components written in another order do not stack. A component that changes the stack limit is ignored.
