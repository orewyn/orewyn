# 0211. Structure templates are extracted as JSON

Status: accepted

## Context

The `fossil` and `template` features place vanilla structure templates, which the server jar holds as gzipped NBT. `orewyn-vanilla-gen` may not depend on `orewyn-protocol`, where the NBT reader is, and the generator already reads all other vanilla data as JSON.

## Decision

`cargo xtask extract-data` converts every `data/minecraft/structure/**/*.nbt` of the jar to JSON with the same field names, and also copies `worldgen/processor_list`. The generator reads both through `WorldgenData`. The files are Mojang data and are not committed ([ADR 0012](0012-vanilla-data-not-committed.md)).

## Consequences

The generator needs no NBT reader and no new crate, and the structures milestone can read the same files. A data directory extracted before this change must be extracted again. A template that needs block entity data keeps it as JSON, which loses the NBT number types. The data of block entities and of entities is typed JSON since ([ADR i0882](i0882-template-armour-stands.md)).
