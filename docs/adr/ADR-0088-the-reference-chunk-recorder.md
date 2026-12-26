# ADR-0088. Reference chunks are recorded from the vanilla server

## Context

Tests need chunks that the vanilla server wrote, repeatable on any machine. Vanilla data is not committed ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)), and some of vanilla's output depends on the order in which chunks loaded.

## Decision

- `cargo xtask reference-chunks` runs the vanilla server from `.cache/` with a fixed seed and structures off, loads the planned chunks with `forceload add` in batches of up to 16 by 16 chunks, waits for status `full`, stops the server and reads the region files.
- There are two sets: `terrain` (a generated data pack with an empty feature list for every biome, carvers kept) and `features` (the vanilla data).
- The seeds and chunks are fixed in `crates/orewyn/src/bin/xtask/reference/plan.rs`.
- Each set and seed is recorded in two fresh worlds, loading the batches in opposite orders. `manifest.json` lists the chunks whose generated data differs.
- The reference is a plain vanilla world folder and is never committed.

## Consequences

Recording is slow and needs Java 25, so it is a manual task. A test that needs a missing recording names the command to record it.
