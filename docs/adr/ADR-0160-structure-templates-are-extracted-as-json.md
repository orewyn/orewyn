# ADR-0160. Structure templates are extracted as JSON

## Context

Features and structures place vanilla structure templates, which the server jar holds as gzipped NBT, while all other vanilla data is read as JSON.

## Decision

`cargo xtask extract-data` converts every `data/minecraft/structure/**/*.nbt` of the jar to JSON with the same field names, and copies `worldgen/processor_list`. The files are Mojang data and are not committed ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Consequences

Readers of templates need no NBT reader. Plain JSON loses NBT number types, so block entity and entity data is typed JSON ([ADR-0428](ADR-0428-template-armour-stands.md)).
