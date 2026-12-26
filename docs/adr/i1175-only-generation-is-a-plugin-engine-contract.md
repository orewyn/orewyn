# i1175. World generation is the only engine contract for plugins

Status: accepted

## Context

[ADR i1169](i1169-storage-is-not-a-plugin-contract.md) takes `orewyn:world-storage/api` out of the WIT, because no plugin can use it. Three more engine contracts have the same gap, and the contracts freeze at the stable release in [#298](https://github.com/orewyn/orewyn/issues/298). [#1175](https://github.com/orewyn/orewyn/issues/1175) asks what happens to them.

- `orewyn:lighting/api`: the instance binds only the lightings that are linked into it, and refuses to start when a world names another. The contract also no longer fits. It has one function, `light`, for a whole chunk. The kernel also calls `update` in the tick after block changes ([ADR 0550](0550-block-changes-update-light-with-queues.md)), and asks which changes matter to light and how much light a block takes. The contract has none of these.
- `orewyn:world-upgrade/api`: the built-in storages call the built-in fixers through a typed trait. Nothing looks for another provider, and no config key names one.
- `orewyn:service-storage/api`: only the native `sqlite:storage` provides it, and nothing binds a plugin to it. [ADR i1075](i1075-cluster-providers-run-on-the-service-instance.md) lets a service instance run plugins, but keeps this storage out of their reach.

## Decision

- All three contracts leave the WIT before the freeze ([#1178](https://github.com/orewyn/orewyn/issues/1178)). `orewyn:world-gen/api` is then the only engine contract that the stable release of orewyn promises to plugin authors.
- The typed traits `Lighting`, `WorldUpgrader` and `ServiceStorage` stay as internal interfaces of the built-in providers. The SDK does not offer them, and they may change after the stable release.
- A contract can come back in a minor version, together with the code that binds a plugin to it and a test plugin that provides it. A new engine contract follows the same rule.

## Alternatives

- **Bind lighting plugins now, as generators are bound** ([ADR 0131](0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md)). The bridge is not enough: the contract needs calls for the light after a block change, which run in the tick and would copy up to nine chunks into the plugin for one block. No one has asked for it, and it would hold up the freeze.
- **Freeze the contracts as they are.** That promises shapes that no plugin has used, and one that is known not to fit.

## Consequences

A world is lit by `vanilla:lighting` or has full sky light, old worlds are upgraded by `vanilla:upgrade`, and a service instance stores its data with `sqlite:storage`. No working plugin breaks, because the instance never called one through these contracts. This supersedes the part of [ADR 0142](0142-the-world-upgrade-contract.md) that lets a third party replace the upgrade, and [ADR i1144](i1144-the-service-storage-contract-carries-records-as-messagepack.md).
