<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::wire

Purpose: the binary primitives and NBT of Java Edition, which its network protocol and its world files share. Storage uses them, so a build without the `java` feature has them ([ADR-0385](../../../../docs/adr/ADR-0385-game-build.md)).

Public API:

- `Encode`, `Decode` and `DecodeError`: the codec traits and their error.
- `VarInt`, `VarLong`, the length and string helpers.
- `Nbt`, `NbtCompound`, `NbtList` and `snbt`. A string over the 65535 bytes NBT can hold is written cut after its last whole character.

Must not depend on: any I/O, tokio, or other modules.
