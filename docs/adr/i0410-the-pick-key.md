# i0410. The pick key takes vanilla's item from the server's classes

Status: accepted

## Context

The pick key asks for the item of a block. Vanilla answers with `getCloneItemStack`, which differs from the block's own item for crops, wall forms, potted plants, fluids and more, and keeps some state properties, such as a hive's honey level (only where it differs from a plain item's).

## Decision

- `crates/orewyn/java/BehaviourReport.java` calls `getCloneItemStack` for every block and writes `picks` into `reports/behaviour.json`: the item and the state properties it keeps. No table is copied into the source.
- What vanilla reads from the block entity (banner patterns, pot decorations, and with the data a creative client asks for, the rest) comes from the stored NBT through `ContainerFormat::picked`, so the kernel still reads no NBT.
- The slot is chosen as vanilla's `Inventory` does: a stack that the hotbar has is selected, one elsewhere is swapped in, and creative mode adds one.

## Consequences

`data/vanilla` needs a new `cargo xtask extract-data`; the instance refuses to start without `picks`. A new block of a later release needs no code. A block entity component that the server does not name, beside those above, travels in `block_entity_data`. Placing an item does not yet apply `block_entity_data`.
