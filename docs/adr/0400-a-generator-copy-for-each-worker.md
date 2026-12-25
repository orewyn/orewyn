# 0400. A generator copy for each worker

Status: accepted. Replaces the one-copy shortcut of [0131](0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md). Since [i1505](i1505-chunks-are-made-beside-the-ticks.md) a spare answers every call to `generate`, not only those that find the own copy busy.

## Context

A plugin has one copy, so pool jobs that generate chunks with a WebAssembly generator waited for each other: the contract answered `Busy` and the bridge tried again. Generation used one core however many the instance had.

## Decision

- A plugin that provides `orewyn:world-gen/api` gets spare copies, next to its copy at instance scope or, at world and region scope, next to the generator's own copy ([0351](0351-a-generator-at-world-scope-has-its-own-copy.md)). A call to `generate` takes the plugin's own copy when it is free and a spare one when it is not. A spare is made on first need and kept for the next call. There are never more spares than calls that ran at once, which the pool bounds by its workers. The engine reserves room for one spare for each worker and generator.
- Only `generate` uses a spare. It is a pure function of its arguments, so which copy answers cannot change a chunk. Every other call of the contract, and every event, goes to the plugin's own copy.
- A plugin with state hooks (`orewyn:lifecycle/state`) gets no spare: the spare would not have its state.
- A reload drops the spares of the old code. A trap in a spare drops that spare and counts as a trap of the plugin. A plugin that is off answers with no spare.

## Consequences

A WebAssembly generator uses every worker. A generator that changes its memory in an event handler and reads it in `generate` would now give different chunks from different copies; the contract already asks for `generate` to depend on its arguments only, and the [generators guide](../guides/sdk/generators.md) says so. Each spare may use `plugin-limits.memory-mib` of memory, like any copy. A generator with state hooks still makes one chunk at a time.
