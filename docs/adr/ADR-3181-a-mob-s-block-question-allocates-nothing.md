# ADR-3181. A mob's block question allocates nothing

## Context

A mind of `orewyn:mobs/api` asks `host:mobs/ground` what a block is for every mob in every tick. The answer is a number, which the typed calls of [ADR-0313](ADR-0313-calls-have-static-types.md) do not cover, and the host built strings to answer it.

## Decision

`host:mobs/ground.block` is linked with static types beside the other host functions that give numbers. Answering it builds no string and no list. `think` encodes the mobs it asks about from the batch that the tick made, and copies none of them.

## Consequences

A change to that path must keep it free of allocations: the benchmark `mobs` of the crate `orewyn` counts them for each cow and tick, built in and through a plugin.
