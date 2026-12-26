# ADR-0201. A generator plugin gets spare copies

## Context

A plugin has one copy, so threads that generate chunks with a WebAssembly generator would wait for each other.

## Decision

- A plugin that provides `orewyn:world-gen/api` gets spare copies next to its own. A call to `generate` takes a free spare or the own copy. A spare is made on first need and kept. There are never more spares than calls that ran at once, and the engine reserves room for them.
- A spare answers only pure functions of their arguments, so which copy answers cannot change a chunk. Every event goes to the plugin's own copy.
- A plugin with state hooks (`orewyn:lifecycle/state`) gets no spare, as the spare would not have its state.
- A reload drops the spares of the old code. A trap in a spare drops that spare and counts as a trap of the plugin. A plugin that is off answers with no spare.

## Consequences

A generator must depend on its arguments only: one that changes its memory in an event handler and reads it in `generate` gives different chunks from different copies. Each spare may use `plugin-limits.memory-mib` of memory. A generator with state hooks makes one chunk at a time.
