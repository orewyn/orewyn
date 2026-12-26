# ADR-0318. The pick key takes vanilla's item from the server's classes

## Context

Vanilla's `getCloneItemStack` differs from the block's own item for crops, wall forms, potted plants, fluids and more, and keeps some state properties.

## Decision

- `crates/orewyn/java/BehaviourReport.java` calls `getCloneItemStack` for every block and writes `picks` into `reports/behaviour.json`: the item and the state properties it keeps. No table is copied into the source.
- What vanilla reads from the block entity (banner patterns, pot decorations, and with the data a creative client asks for, the rest) comes from the stored NBT through `ContainerFormat::picked`, so the kernel reads no NBT.
- The slot is chosen as vanilla's `Inventory` does: a stack that the hotbar has is selected, one elsewhere is swapped in, and creative mode adds one.

## Consequences

The instance refuses to start without `picks` in `data/vanilla`. A block entity component that the server does not name travels in `block_entity_data`.
