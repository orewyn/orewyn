<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-nbt

Purpose: NBT, the binary named tags of Java Edition, in one crate that the instance and a plugin both compile. It is `no_std`.

Public API:

- `Nbt`, `NbtCompound` and `NbtList`: the values of the network and the world formats, their readers and writers, `path` and `snbt`. `orewyn_model::wire::nbt` re-exports them and adds `Encode` and `Decode`.
- `file`: the small file form and its gzip wrapper. `orewyn_shared::nbt` re-exports it.
- `write_string` and `decode_string`: Java's modified UTF-8.
- `writer!`: the walk that writes the binary form, for each value type: the two here and `orewyn_shared::world::tag::Tag`.
- `error`, `take`, `take_array`, `reserve_for` and `write_length`: the decode error of the wire and the byte primitives that NBT shares with the other codecs.

Must not depend on: any other Orewyn crate.
