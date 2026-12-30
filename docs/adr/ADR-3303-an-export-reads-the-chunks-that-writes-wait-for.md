# ADR-3303. An export reads the chunks that writes wait for

## Context

A write of a plugin to a chunk that is being read waits for it ([ADR-3231](ADR-3231-stored-chunks-load-beside-the-ticks.md)). An export takes the chunks as memory and storage have them, so an export in the same event as `set-stored-blocks` could miss the write.

## Decision

An export is a save that cannot wait: before it takes the chunks of a world, the tick reads the chunks of that world that writes wait for, and applies the writes.

An export that waits for later ticks instead was rejected: it would hold writes that the plugin makes after it asked.

## Consequences

The tick of an export waits for storage, for the chunks that writes wait for and no others. A chunk that the generator has still to finish is not waited for.
