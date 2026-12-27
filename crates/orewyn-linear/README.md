<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-linear

Purpose: [Linear](https://github.com/xymb-endcrystalme/LinearRegionFileFormatTools) region files (`r.<x>.<z>.linear`), which compress the chunks of a region together. It builds on [`orewyn-storage`](../orewyn-storage/README.md) and needs no other format.

Public API:

- `LinearRegion`: a [`RegionContainer`](../orewyn-storage/src/region/container.rs). `LinearRegion::FORMAT` is what a caller hands the Anvil storage to get `linear:storage`.

`orewyn::storage::anvil` re-exports it, so its path stays.

Tests: unit tests of the reader and writer, and `tests/it/` loads files that the tools of the format's author wrote (`tests/fixtures/`, `make.py`). The fuzz target is `linear_region`.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-storage` (`orewyn-model` in tests).
