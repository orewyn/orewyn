# ADR-0102. A plugin can be a world generator, with the chunk model in the SDK

## Context

A WebAssembly generator must read and write chunk bytes, and the kernel calls the typed `WorldGenerator` trait.

## Decision

- The chunk model is `no_std` with `alloc`. Reading the block report is behind the feature `report`, which the SDK turns off. The SDK re-exports the model as `orewyn::chunks`, so a plugin depends on the SDK only.
- A WebAssembly generator is a bridge from `WorldGenerator` to the [`orewyn:world-gen/api` contract](ADR-0086-the-world-engine-contracts.md), made for each plugin ID that a world names in `generator` and no native provider claims. A start in which that plugin does not provide the contract is refused, with a message that names the plugin and the contract.
- Which copy of the plugin answers `generate` is [ADR-0201](ADR-0201-a-generator-copy-for-each-worker.md)'s rule.

## Consequences

A generator with state hooks keeps one copy, so it makes one chunk at a time.
