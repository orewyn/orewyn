# ADR-1771. The built-in mobs do not cross the mob contract as bytes

## Context

[ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md) left the cost of `orewyn:mobs/api` unmeasured. `vanilla:mobs` senses the same `MobBatch` as a plugin but keeps its minds in the kernel.

## Decision

`vanilla:mobs` does not encode its mobs as bytes. The mind of a mob leaves the core ([core](../design/core.md)), and a plugin that replaces `vanilla:mobs` crosses the contract by construction, so an adapter for the built-in minds would be work on code that goes away.

The three pen scenarios were run at 800 cows, at commit [`ae82cda`](https://github.com/orewyn/orewyn/tree/ae82cdab6fd28c9d359c7c0eb28dc6e2001c9782), the last with the benchmark tool before gauge. Release build, 4 cores of a 2.3 GHz Xeon, one run for each, one idle player.

| Scenario | Minds | Median tick, no cows | Median tick, 800 cows | 99th percentile, 800 cows | Each cow |
|---|---|---|---|---|---|
| `world:pen` | `vanilla:mobs` | 0.60 ms | 8.56 ms | 11.26 ms | 10 µs |
| `world:pen-herd` | `test:herd`, through `orewyn:mobs/api` | 0.57 ms | 11.47 ms | 17.84 ms | 14 µs |
| `world:pen-plugin` | `test:horde`, which owns its cows | 0.86 ms | 7.54 ms | 10.34 ms | 8 µs |

- The step `native_mobs` takes 6.0 ms through the contract and 2.2 ms built in.
- Through the contract, the run makes about 94 allocations for each cow and tick, against 37.
- The minds differ. The cows of `test:herd` walk and look at one block a tick and find no paths, and those of `test:horde` sense nothing. So the contract costs at least the difference for minds as rich as vanilla's.

## Consequences

- 800 cows through the contract fit in a 50 ms tick with room to spare on this machine.
- The built-in minds and a plugin's minds are two paths until `vanilla:mobs` leaves.
- A temporary world has no mob provider: neither a template nor the options of a new world can name one. The guides say so.
