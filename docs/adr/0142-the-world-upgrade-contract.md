# 0142. The world upgrade contract

Status: accepted; the contract is superseded by [i1175](i1175-only-generation-is-a-plugin-engine-contract.md), the typed trait and `vanilla:upgrade` stay

## Context

The world upgrades milestone upgrades worlds of older Java versions, and world storage stays a reader and writer of the current format only ([worlds](../design/worlds.md)). A third party must be able to replace the upgrade.

## Decision

- `orewyn:world-upgrade/api` is a shared engine contract with one function, `upgrade(kind, data-version, nbt)`. It has no world handle: the same data gives the same answer in every world. `kind` is `chunk`, `level.dat` or `block-entity`, and data travels as network NBT.
- The typed form is `orewyn_shared::world::provider::WorldUpgrader`, in the same bytes, so a native and a WebAssembly provider see the same input.
- `vanilla:upgrade` (`orewyn-upgrade`) is native. It runs one `Fixer` for each DataVersion step, in order. A new vanilla version adds modules and lines in one list, and changes no step. The walk over chunks, block entities and nested item stacks is shared by all steps.
- `vanilla:anvil` calls the provider for data older than the current DataVersion. It keeps what is about files to itself: where they are, the backup, and the split of `level.dat`.

## Consequences

`ponytail:` the server links `vanilla:upgrade` natively and no config key picks another provider. Upgrade path: bind a WebAssembly provider as `orewyn::plugin::host::WasmGenerator` does for generators.
