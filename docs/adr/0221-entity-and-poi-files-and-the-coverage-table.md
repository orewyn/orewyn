# 0221. Entity and POI files, and the entity coverage table

Status: accepted

## Context

Milestones 0.3.0, 0.3.7 (step 1) and 0.3.3 (step 1) need vanilla's `entities/` and `poi/` region files, an index of points of interest and a table that gives every entity type one milestone. The entity framework does not exist yet, and later milestones add typed fields for many more entity types. Vanilla writes fields that orewyn will not understand for a long time: a mob has dozens. Nothing may be lost when a chunk is saved again.

## Decision

- Both formats live in `orewyn-anvil`, which already owns the region files and depends on no packets and no kernel (`entity`, `poi`).
- The entity codec is lossless and cannot fail. Every known name has one NBT type, the one vanilla writes. A field of that type is typed; anything else, a wrong type, another byte than 0 or 1 for a boolean, an empty list, stays in `Entity::extra` and is written back. A family is one module of optional fields, and one line in `family.rs` maps type IDs to it. Unknown types are `Family::Other`.
- Item stacks, block states, text components and transformations are kept as NBT until their typed forms exist.
- The POI codec is strict: a key vanilla does not write is an error, so a chunk is never rewritten with less than it had. The type is kept as its ID string; tickets and ranges come from a table in code that a test compares with the registry.
- The index keeps whole chunks, so saving is the chunk itself, and lists the chunks that changed. Queries use vanilla's square and straight-line distances. The order within one section is orewyn's own (by position): vanilla's follows Java hash sets.
- Entity and POI chunks with another `DataVersion` are refused, as block chunks are.
- The coverage table is a text file, `crates/orewyn/coverage/storage/entity-types.txt`, checked by `orewyn_anvil::coverage`, which is independent of entities so the block table of 0.2.1 can use it. Assignment: the milestone that names the type or its group; otherwise mobs by vanilla's spawn category (monsters to the hostile milestone of their dimension, the rest to 0.3.3, boats with them), thrown items to 0.3.1, and what no prompt names (`command_block_minecart`, `cushion`, `eye_of_ender`, `mannequin`) to the audit of 0.5.2, with `lightning_bolt`.
- `cargo xtask reference-chunks --entities` records both kinds of file from the vanilla server, rewrites them with these codecs and starts vanilla on the result.

## Consequences

A later family is one small module and cannot break round trips. Code that reads a typed field must treat `None` as "vanilla's default or not understood". A field that vanilla renames stays in `extra` until the module follows; the reference test fails for the families that must leave nothing there. Upgrading older entity data waits for `vanilla:upgrade`.
