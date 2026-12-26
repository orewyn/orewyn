# i0170. Plugins place vanilla structure files through the SDK

Status: accepted

## Context

The scope of the breaking and placing milestone asks for structure block data with block entities in `host:blocks/write`. Large builds already write blocks and block entities ([ADR 0560](0560-large-builds-by-plugins.md)), but a plugin could not read the file that a structure block saves.

## Decision

- `cooper::structure` reads the file, beside the schematic reader. `Ctx::place` of the SDK resolves its palette and queues it as a large build.
- No new host call: the host already takes blocks and block entities.

Rejected: a host call that takes the file. The instance would parse a plugin's bytes, and the file would have to fit the limits of one tick.

## Consequences

The structure is placed as saved: no rotation, mirroring, entities or upgrade of older data. Jigsaw and structure blocks stay as they are.
