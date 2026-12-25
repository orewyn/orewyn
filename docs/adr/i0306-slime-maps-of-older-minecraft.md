# i0306. Slime maps of older Minecraft versions

Status: accepted

## Context

A map of an older Minecraft version, from 1.18 on, must load with its blocks. The data was already upgraded as a map is read ([ADR 0192](0192-the-slime-format.md)), but only maps of the current tool had been read ([ADR i0305](i0305-the-slime-format-checked-against-the-tool.md)). AdvancedSlimePaper 4.0, for Minecraft 1.21, writes Slime version 12. ADR 0192 had taken version 12 to be version 13 without the world flags, and no such map loaded.

## Decision

**Version 12, from its files.** Each section has, for block light and then for sky light, one byte that says whether an array follows. Version 13 has one byte of section flags and sky light first. Otherwise a version 12 chunk is a version 13 chunk with no world flags, so it holds no POI and no scheduled ticks.

**Old data through old worlds.** `cargo xtask slime-tool` also fetches the 4.0 library. The tests import the worlds that `cargo xtask reference-upgrades` recorded (1.18.2 to 1.21.1) with the importers of both libraries, without converting them. The maps load with the blocks of vanilla's upgrade, and with the block entities and entities of the Anvil world. The 4.0 importer cannot read the entity files of the 1.19.4 world; the current one covers it.

## Consequences

- Slime versions 9 to 11, which tools before Paper's 1.21 builds wrote, are still refused. No library that writes them is published beside the current one, and the format description gives no layout of them. They need files from a real server ([issue 1396](https://github.com/orewyn/orewyn/issues/1396)).
