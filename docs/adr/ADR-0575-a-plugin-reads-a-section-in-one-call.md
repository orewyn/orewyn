# ADR-0575. A plugin reads a section of blocks in one call

## Context

A plugin that follows blocks, such as path finding, fluids or circuits, cannot list its positions ahead, and one host call for each block is slow.

## Decision

- `host:blocks/read.section` answers the 4,096 block states of a section as `u32`, in the order y, z, x, after a `u64` version. A section that cannot be read is a version of 0 alone.
- The version of a loaded section goes up when its blocks change. One counter serves all sections, so a chunk that is loaded again gets higher versions. The instance compares the sections when it publishes a chunk to the plugins. A caller that gives the current version gets an empty answer.
- A fetched chunk lives for one tick and has version 0.
- The SDK's `Ctx::block` copies the section on its first read there and keeps the last 8 sections until the call of the plugin ends. It asks with version 0, as it keeps nothing over calls.
- `Ctx::blocks` is one call for a list of positions.

## Consequences

- A single read, far from the others, copies 16 KiB. `Ctx::blocks` is for positions that lie far apart.
- Publishing a changed chunk compares its sections, also without a plugin that reads them.
