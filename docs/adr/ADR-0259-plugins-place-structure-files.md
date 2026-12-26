# ADR-0259. Plugins place vanilla structure files through the SDK

## Context

A structure block saves blocks and block entities to a file, and plugins need to place it.

## Decision

The SDK reads the file (`orewyn_shared::structure_file`), and `Ctx::place` resolves its palette and queues it as a large build. There is no host call for it: the host would parse a plugin's bytes, and the file would have to fit the limits of one tick.

## Consequences

The structure is placed as saved: no rotation, mirroring, entities or upgrade of older data. Jigsaw and structure blocks stay as they are.
