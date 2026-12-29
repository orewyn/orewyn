# ADR-3101. Number providers read storage and environment attributes beside the tick

## Context

A plugin computes a number while the tick may wait for it, so the call cannot ask the tick. Command storage was in the state of the tick, and nothing computed environment attributes.

## Decision

Command storage is in `Worlds`, behind a lock that the tick and the reads of plugins share. The loot book computes a float attribute for each call from the vanilla dimension types, biomes and timelines, the biomes that packs and plugins add, and the clock, weather and chunks that the kernel publishes.

## Consequences

A read loads a saved namespace from disk on its first use and keeps it in memory. The biome of a chunk that is not loaded changes no attribute, where vanilla asks its generator.
