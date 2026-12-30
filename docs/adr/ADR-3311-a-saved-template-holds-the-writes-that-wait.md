# ADR-3311. A saved template and an export hold the writes that wait for the generator

## Context

A write of a plugin to a chunk waits for it while the chunk is read, and in a world without storage while the generator finishes it ([ADR-0249](ADR-0249-writes-to-unloaded-chunks-of-temporary-worlds.md)). `save-template` took the chunks without the writes that waited. An export read the chunks that writes wait for ([ADR-3303](ADR-3303-an-export-reads-the-chunks-that-writes-wait-for.md)) and left those that wait for the generator.

## Decision

`save-template` is a save that cannot wait, as an export is. Before either takes the chunks of a world, the tick reads the chunks of that world that writes wait for, has the generator finish those that wait for it, and applies the writes.

This replaces the last consequence of ADR-3303.

A save that runs in a later tick instead was rejected: it would hold writes that the plugin makes after it asked.

## Consequences

The tick of such a save waits for storage and the generator, for the chunks that writes wait for and the neighbours that their generation reads. At most 256 chunks of a world wait with writes, so a plugin that writes far from everything and saves in the same event holds that tick for as long as the generator takes.
