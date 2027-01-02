<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-model

Purpose: the types that every other crate of an instance stands on, so that an edit above them does not rebuild them.

Public API:

- [`model`](src/model/README.md): the neutral types that the edge and the kernel share.
- [`wire`](src/wire/README.md): the binary primitives, and NBT from [`orewyn-nbt`](../orewyn-nbt/README.md).
- `version`: the game and protocol version, written by the build from `schema/java/version.toml`.
- `extraction`: which extraction wrote the vanilla data. It hashes the sources of the extractor in `orewyn`.
- `files`: writes and renames that a crash or a power loss cannot cut short; `files::trace`, with the feature `trace`, is what they did, for tests.
- `secret` and `toml_error`: text that `Debug` never shows, and how a broken TOML file is told.
- `clock`: the `Clock` that gives the time, which a test controls.

`orewyn` re-exports the modules, so `orewyn::model` stays.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-nbt`, `orewyn-shared` and `orewyn-telemetry`.
