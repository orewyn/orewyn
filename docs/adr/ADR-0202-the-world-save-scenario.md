# ADR-0202. The `world:save` scenario keeps chunks changed with a plugin

## Context

A benchmark of saving needs a known number of changed chunks.

## Decision

- The test plugin `test:saves` writes one block in each of `size` chunks every 20 ticks, and the world saves every 20 ticks. The world has no lighting provider, so that a write does not light the chunk again.
- One player at spawn with view distance 16 loads 1,089 chunks at every size. The sizes are 64 to 1,024 changed chunks, because a larger view would make the gate much slower.
- The runner replaces `{dir}` in a scenario's extra config with the run folder, and `{size}` in a plugin's config with the size.

## Consequences

The cost above 1,024 chunks is not gated.
