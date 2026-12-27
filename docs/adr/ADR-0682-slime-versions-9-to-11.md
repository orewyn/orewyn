# ADR-0682. Slime versions 9 to 11 are read as their writers lay them out

## Context

Maps of 1.18 to 1.20 are in Slime versions 9 to 11. The format description lists their changes but not their layout.

## Decision

- **The writers give the layout.** It is read from the public history of the tools and checked against files that code of the time wrote. No code of those tools is committed.
- **The files are test data.** `storage/slime/releases/` holds one small file of each version, made from a vanilla world. Version 10 and 11 come from the importer of AdvancedSlimePaper builds for 1.20.2. Version 9 comes from the serialiser of SlimeWorldManager for 1.18.2, run over the chunks of a 1.18.2 world without its server.
- **Version 9 names a release, not a `DataVersion`.** Release 8 is taken as 1.18.2, as the tool upgrades it, and release 9, of 1.19.1, as 1.19.1.
- **Repeated chunks are skipped.** The writers of versions 10 to 12 appended chunks again after the counted ones. Only the counted ones are read, as the tools did.

This replaces the refusal of versions 9 to 11 in [ADR-0310](ADR-0310-slime-maps-of-older-minecraft.md).

## Consequences

- A release 8 map of 1.19 is upgraded from 1.18.2.
- The block entities of a version 9 or 10 map are one compound, and its entities another, each within the memory limit of one compound.
- Maps of items in a version 9 file are not read.
- The test files cannot be written again by a program of orewyn.
