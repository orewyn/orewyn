# ADR-0220. Item components are converted on the packet types, checked against vanilla's bytes

## Context

The instance keeps a stack's components as NBT in the form of vanilla's save codecs ([ADR-0174](ADR-0174-the-item-stack.md)). Packets carry registry IDs and another layout.

## Decision

- `orewyn::edge::ComponentCodec` converts between the stored NBT and the types that codegen makes from the schema, so no packet codec is written by hand.
- Registry names and IDs come from the data: the built-in registries of `reports/registries.json`, then the synchronized registries in the order the client gets them.
- `cargo xtask components-record` parses each case with vanilla's own codec and records what vanilla saves and sends. The tests hold the codec to both, and fail for a component of the schema without a case.
- A component that cannot be read is not sent; it stays in the save.
- A broken shulker box becomes one item with `container` and `custom_name`, and a placed container takes them from its item.
- Decoding the creative slot packet is budgeted ([ADR-0154](ADR-0154-size-budget-for-client-data.md)), and a stack keeps at most 32 KiB of components. A value that does not fit is left out, never a panic. The SNBT reader stops at 64 levels. Only component names are logged, at debug level.

## Consequences

- The components that vanilla saves and never sends (`custom_data`, `lock`, `container_loot` and others) stay in the save, but a creative client that copies such a stack sends it back without them.
- A creative client cannot copy a filled box larger than 32 KiB.
