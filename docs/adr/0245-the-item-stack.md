# 0245. The item stack keeps its item, count, damage and the rest as NBT

Status: accepted

## Context

Inventories, player files, block entities, packets and later item entities and trades need one stack type ([inventories milestone](../milestones/inventories.md)). Vanilla 26.x stacks carry about a hundred data components, and the kernel reads almost none of them.

## Decision

- `orewyn::model::item::ItemStack`: a shared `ItemKind` (name, registry ID, stack limit, durability, equipment slot, tool rules, fuel time), a count, the `damage` component, and every other changed component as the bytes of a network NBT compound.
- The kernel never reads those bytes. `orewyn-anvil` reads and writes them, and the edge turns the ones it knows into packet components.
- Component data from a client is kept up to 32 KiB a stack; packet decoding already budgets it ([ADR 0203](0203-size-budget-for-client-data.md)).
- The loot engine's stack ([ADR 0170](0170-the-loot-crate-and-its-item-stack.md)) converts to this one when drops arrive.

## Consequences

A vanilla stack keeps its components through orewyn without code for each. Two stacks share a slot only when their component bytes are equal, so the same components written in another order do not stack. Clients are sent every component that vanilla sends ([ADR 0581](0581-component-codec-on-the-packet-types.md)). A component that changes the stack limit is ignored.
