# i1169. World storage is not a plugin contract

Status: accepted

## Context

`orewyn:world-storage/api` is an engine contract ([ADR 0107](0107-the-world-engine-contracts.md)), and the worlds guide and the `orewyn-foundation` skill offered it to plugin authors. No plugin can use it. The instance binds only the storages that are linked into it, and refuses to start when a world names another. The contracts freeze at the stable release in [#298](https://github.com/orewyn/orewyn/issues/298), so [#1169](https://github.com/orewyn/orewyn/issues/1169) asks what happens to this one.

Binding it as generators are bound ([ADR 0131](0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md)) is not enough. `load` and `save` answer at once, but a plugin has no files, and its database and HTTP calls answer in a later tick. The byte format of a chunk also leaves out falling blocks and what plugins store on a chunk.

## Decision

- World storage is not part of what the stable release of orewyn promises to plugin authors. `orewyn:world-storage/api` leaves the WIT before the freeze ([#1174](https://github.com/orewyn/orewyn/issues/1174)).
- The typed trait `WorldStorage` stays as the interface between the kernel and the built-in storages (`vanilla:anvil`, `linear:storage`, `slime:storage`, `polar:storage`). It is internal: the SDK does not offer it, and it may change after the stable release.
- The conformance suite ([#436](https://github.com/orewyn/orewyn/issues/436)) and the check of Polar, Slime and Linear ([#297](https://github.com/orewyn/orewyn/issues/297)) are about that trait. The freeze does not depend on them.
- Storage plugins can come back in a minor version, as a new contract that lets a storage wait for its data, holds all that a chunk holds, and says how its worlds are backed up.

## Alternatives

- **Bind storage plugins now.** This needs a new contract, not only a bridge, and a backup call ([ADR i1165](i1165-backups-hold-only-what-a-restart-keeps.md)). No one has asked for it, and it would hold up the freeze.
- **Freeze the contract as it is.** It would promise a shape that no plugin has used and that is known not to fit.

## Consequences

A world is stored in one of the four built-in formats. A plugin that wants to keep a world elsewhere exports it ([ADR 0631](0631-exporting-and-writing-worlds.md)). No working plugin breaks, because none could be used. The other engine contracts that no plugin can use are asked about in [#1175](https://github.com/orewyn/orewyn/issues/1175).
