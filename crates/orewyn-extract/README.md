<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-extract

Purpose: makes `data/vanilla/<version>/` from the official server jar of Mojang, for `orewyn extract-data` and `cargo xtask extract-data` ([ADR-3470](../../docs/adr/ADR-3470-a-released-program-extracts-its-own-vanilla-data.md), [vanilla data](../../docs/guides/vanilla-data.md)). It carries what it needs to do so: the Java programs of `crates/orewyn/java/` and the list of synchronized registries. It does not ask for the EULA: its caller does.

Public API:

- `extract` with a `Request`: the release, the Java program, the cache folder and the data folder.
- `java_command`, `java_major`, `find_release`, `previous_release`, `download_checked` and `copy_dir`, which other developer tasks use.

Must not depend on any crate of the workspace but `orewyn-anvil` and `orewyn-model`.
