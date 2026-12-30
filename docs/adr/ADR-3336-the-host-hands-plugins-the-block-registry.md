# ADR-3336. The host hands plugins the block registry

## Context

A plugin that needs block states reads `reports/blocks.json` and parses it: 7.5 MB, which takes about 65 ms natively and more in Wasm, in every such plugin at every start. The instance holds that registry already.

## Decision

`host:vanilla-data/files.blocks` answers with the block states of the registry, packed with `postcard` in the form that `prepared.bin` keeps them ([ADR-2971](ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)). The SDK reads it with `vanilla_data::block_registry`, under the feature `report`.

- The instance gives the host its registry before the plugins start. It packs it then, when a plugin may read the vanilla data. A host without one parses the report once for all plugins.
- It comes under the permission `host:vanilla-data/read`, which already gives the report.
- The bytes have no version of their own. A change to the form is a change to the contract: the function gets a new name, so that a plugin with another form does not link.

## Consequences

The registry has no block entities. The bytes are about 200 KiB for each call, and a plugin keeps the registry, not the bytes. The function takes no input of a plugin, reads nothing that `read` cannot, and its answer has a fixed size.
