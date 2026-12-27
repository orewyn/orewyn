<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::protocol

Purpose: the Java Edition wire format. Identifiers, positions, bit sets, text components and the packet codecs generated from `schema/java/`, on the primitives and NBT of [`orewyn::wire`](../../../orewyn-model/src/wire/README.md). Only builds with the `java` feature have it.

Public API:

- `Encode`, `Decode`, `DecodeError`, `VarInt` and `Nbt`, re-exported from `orewyn::wire`.
- Shared types such as `Identifier`, `TextComponent`, `LpVec3` and `MoveDelta`.
- Generic list shapes the schema refers to: `PrefixedVec`, `Terminated`, `Chained` and `MaskedVec`.
- `generated`: one module per state, each with packet structs and one enum per direction (`decode(id, bytes)`, `encode`, `id`), plus `PACKETS`, the table of every packet.
- `PROTOCOL_VERSION` and `VERSION_NAME`.

Must not depend on: any I/O, tokio, or modules other than `wire` and `version`. Never edit `src/generated/` by hand: run `cargo xtask codegen`.
