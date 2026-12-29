<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-protocol

Purpose: the Java Edition wire format, apart from the rest of the instance so that an edit does not rebuild it. Identifiers, positions, bit sets, text components and the packet codecs generated from `schema/java/`, on the primitives and NBT of [`orewyn::wire`](../orewyn-model/src/wire/README.md). `orewyn` re-exports it as `orewyn::protocol`, only with its `java` feature.

Public API:

- `Encode`, `Decode`, `DecodeError`, `VarInt` and `Nbt`, re-exported from `orewyn::wire`.
- Shared types such as `Identifier`, `TextComponent`, `LpVec3` and `MoveDelta`.
- Generic list shapes the schema refers to: `PrefixedVec`, `Terminated`, `Chained` and `MaskedVec`.
- `generated`: one module per state, each with packet structs and one enum per direction (`decode(id, bytes)`, `encode`, `id`), plus `PACKETS`, the table of every packet.
- `PROTOCOL_VERSION` and `VERSION_NAME`.

Must not depend on: any I/O, tokio, or any crate of the workspace but `orewyn-model`, of which it uses `wire` and `version`. The build generates `generated` ([ADR-2643](../../docs/adr/ADR-2643-generated-packet-codecs-are-built.md)).
