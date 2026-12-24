# orewyn::protocol

Purpose: the Java Edition wire format. Primitive types (VarInt, strings, positions, bit sets), network NBT, text components and the packet codecs generated from `schema/java/`.

Public API:

- `Encode`, `Decode` and `DecodeError`: the codec traits and their error.
- Primitive and shared types such as `VarInt`, `Identifier`, `Nbt`, `TextComponent`, `LpVec3` and `MoveDelta`.
- Generic list shapes the schema refers to: `PrefixedVec`, `Terminated`, `Chained` and `MaskedVec`.
- `generated`: one module per state, each with packet structs and one enum per direction (`decode(id, bytes)`, `encode`, `id`), plus `PACKETS`, the table of every packet.
- `PROTOCOL_VERSION` and `VERSION_NAME`.

Must not depend on: any I/O, tokio, or other orewyn crates. Never edit `src/generated/` by hand: run `cargo xtask codegen`.
