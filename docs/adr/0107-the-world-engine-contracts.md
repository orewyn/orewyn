# 0107. The three world engine contracts

Status: accepted; `orewyn:world-storage/api` is superseded by [i1169](i1169-storage-is-not-a-plugin-contract.md) and `orewyn:lighting/api` by [i1175](i1175-only-generation-is-a-plugin-engine-contract.md)

## Context

The overworld milestone makes world generation, world storage and lighting foundations behind engine contracts ([ADR 0096](0096-the-engine-mark-in-wit.md)), so a third party can replace each. The contract generator carries `bool`, integers, `string`, `list<u8>` and host handles, and every function returns `result<_, string>` ([ADR 0037](0037-the-routable-mark-in-the-contract-generator.md)). A chunk is a record of lists, which the generator cannot carry.

## Decision

- Three contracts, each `orewyn:contract engine exclusive`, in `wit/deps/`: `orewyn:world-gen/api`, `orewyn:world-storage/api` and `orewyn:lighting/api`, version 0.1.0 (a preview until the structures milestone). Every function takes the world handle first, so a call routes to the provider of that world. A world has one provider of each; two providers in one world stop the start, with a message that names both, the world and the contract.
- Chunks, neighbours, positions, plans, the world meta and light travel as `list<u8>` in the formats of `orewyn_shared::world::codec`. All numbers are little-endian, and every reader checks its lengths, so any input gives a value or an error. The formats start with a version byte where they can change.
- `orewyn:world-gen/api`: `statuses` returns the `StatusPlan`; `generate(world, seed, chunk, status, neighbours)` returns the chunk; `spawn(world, seed)` returns a spawn point or nothing. The seed is a parameter because a WebAssembly generator has no other way to read it; the milestone sketch had none. A generator is pure.
- `orewyn:world-storage/api`: `open(world, settings)` returns the `WorldMeta` (seed and spawn that storage kept), `load(world, positions)` returns one entry for each position (a chunk or none), `save(world, chunks)` returns when the chunks are on disk, `close(world)`.
- `orewyn:lighting/api`: `light(world, chunk, neighbours)` returns the light of the chunk.
- Native providers implement typed traits in `orewyn_shared::world::provider` (`WorldGenerator`, `WorldStorage`, `Lighting`) and pass chunks without encoding. A WebAssembly provider goes through the contract and the codec. The kernel bridges the two forms (track A). `ponytail:` the traits own their chunks. Upgrade path: borrowed sections if the copy shows up in the benchmarks.
- `ENGINE_CONTRACTS` in `orewyn-plugin` lists the three IDs, and the test in `orewyn-host` checks the list against the marks.

## Consequences

A native generator and a WebAssembly generator give the same chunks through the same bytes, which a test can compare. The byte formats are part of the contract: a change to them is a contract version change. A bigger chunk record in WIT would need the generator to carry records, which is a larger change than the overworld milestone needs.
