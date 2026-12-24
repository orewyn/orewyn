# 0110. The reference chunk recorder

Status: accepted

## Context

Tier 1 world generation must give the vanilla blocks for the same seed ([parity](../design/parity.md)). The tests need chunks that the vanilla server wrote, and the recording must be repeatable on any machine. Vanilla data is not committed ([ADR 0012](0012-vanilla-data-not-committed.md)). Vanilla's output for some chunks depends on the order in which chunks loaded.

## Decision

- `cargo xtask reference-chunks` runs the vanilla server from `.cache/` with a seed and `generate-structures=false`, pre-generates the planned chunks with `forceload add` in batches of up to 16 by 16 chunks, waits until the region files hold every chunk of a batch at status `full`, stops the server and reads the region files with `orewyn-anvil`.
- Two sets: `terrain` (a generated data pack with an empty feature list for every biome, carvers kept) and `features` (the vanilla data). The pack is written from the extracted data at run time.
- The seeds and the chunks are fixed in `crates/orewyn/src/bin/xtask/reference/plan.rs`: three seeds; the 32 by 32 chunks around the world spawn; 64 chunks from a SplitMix64 sequence of the seed, up to 6,250 chunks (100,000 blocks) away. The spawn is read from a first run, because it depends on the seed and on the set.
- Each set and seed is recorded in two fresh worlds, one loading the batches in order and one in reverse. The first run is kept as a world folder. A target chunk whose generated data (`status`, `sections`, `Heightmaps`, `block_entities`, `block_ticks`, `fluid_ticks`) differs between the runs is listed in `manifest.json` as `order_dependent`. The parity check skips those and says how many.
- The recorder also stores how long vanilla took, as the baseline for the generator benchmark.

ponytail: the batches decide the load order, not vanilla's own chunk scheduling, so two orders may miss some dependence. Upgrade path: more orders (a shuffle seeded per run) if the parity check finds chunks that differ from a reference that the recorder did not list.

## Consequences

Recording is slow (minutes for `--quick`, much longer for the full set) and needs Java 25, so it is a manual task, and the parity check fails with the command to record the set when it is missing. The reference is a plain vanilla world folder, so `orewyn-anvil` and the vanilla server can both open it.
