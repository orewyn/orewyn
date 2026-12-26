# 0401. The `world:save` scenario keeps chunks changed with a plugin

Status: accepted

## Context

The overworld milestone asks for a `world:save` benchmark over 1,000 to 10,000 changed chunks. Until plugins could write blocks ([0197](0197-plugin-block-writes-are-bounded-batches.md)) nothing could change a chunk on purpose.

## Decision

- The test plugin `test:saves` writes one block in each of `size` chunks every 20 ticks, and the world saves every 20 ticks. The world has no lighting provider, so that a write does not light the chunk again.
- One player at spawn with view distance 16 loads 1,089 chunks. That is the same at every size, so the baseline takes it out. The sizes are therefore 64 to 1,024 changed chunks, not 10,000: a larger view would add more than a minute to the gate for the loading alone.
- The runner replaces `{dir}` in a scenario's extra config with the run folder, and `{size}` in a plugin's config with the size.

## Consequences

The curve covers the save path as the instance runs it, inside the tick. The cost above 1,024 chunks is not gated.
