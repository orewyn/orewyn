# 0108. World config keys and the default world

Status: accepted

## Context

A world needs to say which generator, storage and lighting it uses, its seed and its storage path. The overworld milestone plans a vanilla default world (`vanilla:overworld`, `vanilla:anvil`, `vanilla:lighting`). The three providers do not exist yet when the keys land, so a default that names them would stop every start.

## Decision

- New keys in `[worlds."namespace:name"]`: `type` (only `minecraft:overworld`; another type is refused with the milestone that adds it), `seed` (an integer, text that is hashed with Java's `String.hashCode`, or empty for a random seed that storage keeps), `generator`, `storage`, `lighting` (plugin IDs, empty for none), `path` (storage settings; required when `storage` is set) and `spawn` (now optional: with a generator, the generator finds it).
- New keys in `[worlds]`: `view-distance` (default 10, 2 to 32), `save-interval` (6000), `job-share` (50, in percent) and `unload-delay` (600). The last two are for the loading track.
- A world with no `generator` is a void world, a world with no `storage` keeps its chunks in memory, and a world with no `lighting` gets full sky light, as the milestone says. Existing configs parse and behave as before; the new fields have defaults.
- `orewyn-config` checks the shape. Whether a named plugin exists, is on and provides the contract is checked when the instance starts, by the code that knows the plugins.
- The default world stays void until `vanilla:overworld`, `vanilla:anvil` and `vanilla:lighting` are linked into `orewyn`. The milestone changes the default to the vanilla world; that change lands together with the providers, in the commit that links the last one. Tests that need a void world name it in their config from now on, so that commit changes no test. This keeps every commit startable and passing `cargo xtask check`, which a default that names missing providers would break. `ponytail:` the default is void for now. Upgrade path: the switch commit described above.

## Consequences

The keys are in the config reference (`cargo xtask docs`). Track A reads `view-distance`, `job-share` and `unload-delay`; until it lands they have no effect.

Update: [ADR 0125](0125-the-vanilla-overworld-provider.md) switched the default. A config with no world table gets the vanilla world; a table that the config writes keeps the keys it writes, so an empty table is a void world.
