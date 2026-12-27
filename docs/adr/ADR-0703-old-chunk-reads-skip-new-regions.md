# ADR-0703. A read of an old chunk skips the regions that cannot hold one

## Context

A save holds the lock of its world while it compresses and writes chunks. A generator plugin asks for old chunks ([ADR-0328](ADR-0328-blending-with-old-chunks.md)) for every chunk that it makes, so during pre-generation the threads that make chunks waited for each save and left cores idle.

## Decision

`vanilla:anvil` keeps, outside the world's lock, the regions that can hold an old chunk: those with a region file when the world was opened, and those that a save has since put a chunk with `blending_data` in. A read of an old chunk elsewhere answers "none" without the lock.

## Consequences

A region file that another program adds to a running world is not blended with until the world is opened again. A read in a region that had a file at the open still waits for a save, so a run over chunks that were stored before gains less.
