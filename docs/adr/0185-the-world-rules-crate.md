# 0185. World rules in their own crate, saved by loam-anvil

Status: accepted

## Context

Milestone 0.5.2 needs game rules, weather, sleeping and a world border. Weather can start after 0.2.4, and the kernel, the edge and later plugins all need the rules. NBT, which the saved files use, is in `loam-protocol`, which only a few crates may depend on.

## Decision

- A new crate `loam-rules` holds the state and the decisions, with no I/O, threads, packets, host or allocation. Callers pass the facts a decision reads and apply what comes back.
- `loam-anvil`, which already reads and writes the world folder and NBT, saves and loads that state, and so depends on `loam-rules`.
- `loam-rules` depends on `loam-vanilla-gen` for the Java random sources and the biome temperature, instead of a second copy of either. So `loam-anvil` now builds with the generator crate.

## Consequences

The rules are tested without a server. Nothing runs them until the kernel and the edge are wired to them. A later split of the random sources into their own crate would free storage from the generator.
