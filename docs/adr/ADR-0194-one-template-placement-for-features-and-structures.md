# ADR-0194. One template placement for features and structures

## Context

Features, jigsaw pieces and templates must all place saved structures as vanilla does, with every random number drawn in vanilla's order.

## Decision

- `features::template::place` is the only placement. A `Placement` carries what `StructurePlaceSettings` does, and its users differ only in the values they set.
- Processors are one enum, parsed once from the processor list and applied in list order. A new processor is a new variant.
- The block entity data of a template is a typed value, written by `cargo xtask extract-data` with its NBT types, so the saved chunk matches vanilla's byte types.
- The classes that are a `RandomizableContainer` are a list in `template/entity.rs`: placing one draws its loot seed from the decoration random source.
- `Region::load_block_entity` loads template data as vanilla's classes do: in the types of a new block entity, and with what saving leaves out.
