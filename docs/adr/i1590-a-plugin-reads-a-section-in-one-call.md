# i1590. A plugin reads a section of blocks in one call

Status: accepted

## Context

[Issue 1590](https://github.com/orewyn/orewyn/issues/1590): a plugin that follows blocks, such as path finding, fluids and circuits, cannot list its positions ahead, so `host:blocks/read.blocks` costs it one host call for each block. 4,096 blocks of one section took about 400 µs that way, and one copy of the section takes about 3 µs.

## Decision

- `host:blocks/read.section` answers the 4,096 block states of a section as `u32`, in the order y, z, x, after a `u64` version. A section that cannot be read is a version of 0 alone.
- The version of a loaded section goes up when its blocks change. One counter serves all sections, so a chunk that is loaded again gets higher versions. The instance compares the sections when it publishes a chunk to the plugins. A caller that gives the current version gets an empty answer.
- A fetched chunk lives for one tick and has version 0.
- The SDK's `Ctx::block` copies the section on its first read there and keeps the last 8 sections until the call of the plugin ends. Writes of the plugin apply at the end of the tick, so the copy is as good as a read. It asks with version 0, as it keeps nothing over calls.
- `Ctx::blocks` stays one call for a list of positions.

[Issue 1533](https://github.com/orewyn/orewyn/issues/1533) gives a plugin that owns block behaviour a copy that lasts over calls; it takes the same format.

## Consequences

- Reading block after block costs one host call for each section.
- A single read, far from the others, copies 16 KiB where it copied 4 bytes. Use `Ctx::blocks` for positions that lie far apart.
- Publishing a changed chunk compares its sections, also without a plugin that reads them.
