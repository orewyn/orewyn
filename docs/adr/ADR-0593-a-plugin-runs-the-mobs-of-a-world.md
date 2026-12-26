# ADR-0593. A plugin runs the mobs of a world through an engine contract

## Context

A world's mobs must be a behaviour that the host can see a world use, as it sees its generator, and that a plugin can provide.

## Decision

- `orewyn:mobs/api` is an engine contract with `types`, asked once at load, and `think`, one call for the mobs of one world. A world names its provider in `mobs`; `vanilla:mobs` is the built-in one. A world with no `mobs` has mobs that stand still.
- The bytes are in `orewyn_shared::world::mobs`: `MobType`, `MobBatch` and `MobAnswer`.
- Bodies belong to the core. Minds are in the plugin's memory; the SDK's `mob_provider::Minds` keeps them by the host's number of each mob and drops one that no call asked about for 1,200 calls.
- A mind asks for blocks and paths while it chooses, through `host:mobs/ground`, which answers at once from the published chunks.
- When `think` traps, the host asks again in halves until one mob is left. That mob is asked alone later, after 1 second and then twice as long each time up to 1 minute, and an alert names it once.
- `NativeMobs` is the core's view of what mobs are. A plugin's provider fills it from `types`, so breeding, leads, taming and damage work the same for both. The vanilla mobs sense the same `MobBatch`, and keep their minds in the kernel so that they choose on the workers.

## Consequences

- A config that wants vanilla's mobs must say `mobs = "vanilla:mobs"`. The world of a config with no world tables has it.
- The tick waits for the call.
- A temporary world takes no mobs from a template that names a plugin.
