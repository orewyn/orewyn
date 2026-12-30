# ADR-3273. A generator gives biomes through an interface of its own

## Context

[ADR-3208](ADR-3208-a-plugin-draws-the-biome-preview-of-a-loot-map.md) gives plugins the biomes of a world's generator at positions that they name. `orewyn:world-gen/structures` has no call for it. A function that is added to that interface breaks each generator that provides it now.

## Decision

- The call is `at` of a new engine interface, `orewyn:world-gen/biomes`, which a generator may provide beside `api`, as it may provide `tiles`.
- Plugins ask with `host:blocks/read.fetch-biomes`, at most 16,384 positions a call, one for each pixel of a map. It counts as a biome search does and answers as a message from `host:blocks/biomes`.

## Consequences

A generator gives no biomes until it provides the interface, and `fetch-biomes` answers why. Such a map stays blank.
