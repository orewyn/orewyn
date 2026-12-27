<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-polar

Purpose: the Polar world format of Hollow Cube, one small file for a whole world. It builds on [`orewyn-storage`](../orewyn-storage/README.md) and needs no other format.

Public API:

- `Polar`: a [`WorldFile`](../orewyn-storage/src/whole.rs) that reads format versions up to `VERSION` and writes `VERSION`.
- `VERSION`: the newest Polar format version.

`orewyn::storage` re-exports both, `VERSION` as `POLAR_VERSION`, so its paths stay.

Tests: unit tests of the reader and writer, with a file of each version from the reference implementation in [`src/releases/`](src/releases/README.md). The fuzz target is `polar_file`.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-model`, `orewyn-shared` and `orewyn-storage`.
