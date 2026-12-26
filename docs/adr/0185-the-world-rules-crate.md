# 0185. World rules in their own crate, saved by orewyn-anvil

Status: accepted

## Context

The weather and sleep milestone needs game rules, weather, sleeping and a world border. Weather can start after the chat and commands milestone, and the kernel, the edge and later plugins all need the rules. NBT, which the saved files use, is in `orewyn-protocol`, which only a few crates may depend on.

## Decision

- A new crate `orewyn-rules` holds the state and the decisions, with no I/O, threads, packets, host or allocation. Callers pass the facts a decision reads and apply what comes back.
- `orewyn-anvil`, which already reads and writes the world folder and NBT, saves and loads that state, and so depends on `orewyn-rules`.
- `orewyn-rules` depends on `orewyn-vanilla-gen` for the Java random sources and the biome temperature, instead of a second copy of either. So `orewyn-anvil` now builds with the generator crate.

## Consequences

The rules are tested without a server. Nothing runs them until the kernel and the edge are wired to them. A later split of the random sources into their own crate would free storage from the generator.
