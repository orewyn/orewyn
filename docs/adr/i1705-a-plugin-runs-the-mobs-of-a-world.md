# i1705. A plugin runs the mobs of a world through an engine contract

Status: accepted

## Context

[Issue 1705](https://github.com/orewyn/orewyn/issues/1705): a world's mobs must be a behaviour that the host can see a world use, as it sees its generator. The core reached its own mobs through a native trait that no plugin could provide, and a plugin could only run entities that it owns ([ADR i1530](i1530-one-plugin-runs-every-mob.md)).

## Decision

- `orewyn:mobs/api` is an engine contract with `types`, asked once at load, and `think`, one call for the mobs of one world. A world names its provider in `mobs`; `vanilla:mobs` is the built-in one. A world with no `mobs` has mobs that stand still.
- The bytes are in `orewyn_shared::world::mobs`: `MobType`, `MobBatch` and `MobAnswer`.
- Bodies belong to the core. Minds are in the plugin's memory; the SDK's `mob_provider::Minds` keeps them by the host's number of each mob and drops one that no call asked about for 1,200 calls.
- A mind asks for blocks and paths while it chooses, through `host:mobs/ground`. It answers at once from the published chunks.
- When `think` traps, the host asks again in halves until one mob is left. That mob is asked alone later, after 1 second and then twice as long each time up to 1 minute, and an alert names it once.
- `NativeMobs` stays as the core's view of what mobs are. A plugin's provider fills it from `types`, so breeding, leads, taming and damage work the same for both. The vanilla mobs sense the same `MobBatch`, and keep their minds in the kernel so that they still choose on the workers.

This replaces what [ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md) says about the trait and adds to i1530.

## Consequences

- A config that wants vanilla's mobs must say `mobs = "vanilla:mobs"`. The world of a config with no world tables has it.
- The tick waits for the call until [issue 1595](https://github.com/orewyn/orewyn/issues/1595).
- The vanilla mobs do not cross the contract as bytes. The byte forms are held by round-trip tests and the test plugin.
- A temporary world takes no mobs from a template that names a plugin: its world is not bound to one. That comes when something needs it.
- Keeping a critical provider on after many traps is [issue 1702](https://github.com/orewyn/orewyn/issues/1702).
