# ADR-0476. World storage is not a plugin contract

## Context

A plugin cannot serve as world storage: `load` and `save` answer at once, while a plugin has no files and its database and HTTP calls answer in a later tick. The byte format of a chunk also leaves out falling blocks and what plugins store on a chunk.

## Decision

- World storage is not part of what the stable release of orewyn promises to plugin authors. There is no `orewyn:world-storage/api` in the WIT.
- The typed trait `WorldStorage` is the internal interface between the kernel and the built-in storages (`vanilla:anvil`, `linear:storage`, `slime:storage`, `polar:storage`). The SDK does not offer it, and it may change after the stable release.
- Storage plugins can come in a minor version, as a contract that lets a storage wait for its data, holds all that a chunk holds and says how its worlds are backed up.

## Consequences

A world is stored in one of the four built-in formats. A plugin that wants to keep a world elsewhere exports it ([ADR-0230](ADR-0230-exporting-and-writing-worlds.md)).
