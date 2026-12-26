# 0581. Item components are converted on the packet types, checked against vanilla's bytes

Status: accepted

## Context

The instance keeps a stack's components as NBT in the form of vanilla's save codecs ([ADR 0245](0245-the-item-stack.md)). Packets carry registry IDs instead of names and another layout. There are over a hundred components, and only damage, the names, the lore and `unbreakable` reached clients.

## Decision

- `orewyn::edge::ComponentCodec` converts between the stored NBT and the types that codegen makes from the schema, so no packet codec is written by hand. Structs list their fields once, with how vanilla leaves each out (`components/form.rs`, `kinds/`); `components/table.rs` names each component.
- Registry names and IDs come from the data: the built-in registries of `reports/registries.json`, then the synchronized registries in the order the client gets them.
- `cargo xtask components-record` parses each case of `crates/orewyn/tests/edge/components/cases.txt` with vanilla's own codec and records what vanilla saves and sends. The tests hold the codec to both, and fail for a component of the schema without a case.
- A component that cannot be read is not sent; it stays in the save.
- Containers: a broken shulker box becomes one item with `container` and `custom_name`, and a placed container takes them from its item. With no room in the inventory the box is not broken.

## Security

The input from a client is the creative slot packet. Decoding budgets it ([ADR 0203](0203-size-budget-for-client-data.md)), and a stack keeps at most 32 KiB of components. A stored or sent value that does not fit is left out, never a panic. The SNBT reader, for the `nbt` of a block predicate in a save, stops at 64 levels. Nothing is logged but component names, at debug level.

## Consequences

A version update changes the schema, the cases and the recording; a field that changed shows in the compiler or the test. The components that vanilla saves and never sends (`custom_data`, `lock`, `container_loot` and others) stay in the save, but a creative client that copies such a stack sends it back without them, as with vanilla's server the client never had them. A filled box larger than 32 KiB cannot be copied by a creative client. Items on the ground belong to the entities milestone: until then a broken box goes to the inventory.
