# 0331. One template placement for features and structures

Status: accepted

## Context

Fossils and the template features placed saved structures with their own short version of vanilla's placement. Jigsaw pieces need the whole of it: mirror, rotation about a pivot, processors, waterlogging, block entities and loot seeds, with every random number drawn in vanilla's order.

## Decision

- `features::template::place` is the only placement. A `Placement` carries what `StructurePlaceSettings` does, and features and structure pieces differ only in the values they set.
- Processors are one enum, parsed once from the processor list and applied in list order. A new processor is a new variant.
- The block entity data of a template is a typed value, written by `cargo xtask extract-data` with its NBT types, so the saved chunk matches vanilla's byte types.
- The classes that are a `RandomizableContainer` are a list in `template/entity.rs`: placing one draws its loot seed from the decoration random source.
- `Region::load_block_entity` loads template data as vanilla's classes do: in the types of a new block entity, and with what saving leaves out.
- A jigsaw piece gets the placement of its element behind `StructurePiece` (`features::jigsaw`). Templates and elements are loaded once per `Library`.

## Consequences

A change to placement changes features and structures together, and the parity recordings of both check it. Templates placed without `knownShape` still need shape updates; only coded template pieces do that.
