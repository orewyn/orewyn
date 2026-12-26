# ADR-0086. World generation is an exclusive engine contract that passes bytes

## Context

A third party must be able to replace world generation, and WIT contracts cannot carry a chunk as records.

## Decision

- `orewyn:world-gen/api` is an [engine contract](ADR-0076-the-engine-mark-in-wit.md), marked exclusive: a world has one generator. Every function takes the world handle first and returns `result<_, string>`.
- `about` holds the world's ID, seed, dimension type, `structures` setting and preset. `statuses` returns the `StatusPlan`, `generate` takes a chunk and its neighbours to one status, `spawn` returns a spawn point or no bytes, and `dimension-types` lists the types that the generator can fill ([ADR-0106](ADR-0106-dimension-types-in-the-world-config.md)).
- Chunks, neighbours, plans and the world travel as `list<u8>` in the formats of `orewyn_shared::world::codec`. Numbers are little-endian, and every reader checks its lengths, so any input gives a value or an error. A format that can change starts with a version byte.
- A generator is pure: its answer depends on its arguments only.
- Native generators implement the typed trait `WorldGenerator` in `orewyn_shared::world::provider` and pass chunks without encoding.

## Consequences

A native and a WebAssembly generator see the same inputs. A change to a byte format is a contract version change.
