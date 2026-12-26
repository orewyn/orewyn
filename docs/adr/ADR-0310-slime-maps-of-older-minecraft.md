# ADR-0310. Slime maps of older Minecraft versions

## Context

A map of an older Minecraft version, from 1.18 on, must load with its blocks. AdvancedSlimePaper 4.0 writes Slime version 12.

## Decision

- **Version 12.** Each section has, for block light and then for sky light, one byte that says whether an array follows. Version 13 has one byte of section flags and sky light first. Otherwise a version 12 chunk is a version 13 chunk with no world flags, so it holds no POI and no scheduled ticks.
- The data is upgraded as a map is read.
- `cargo xtask slime-tool` also fetches the 4.0 library, and the tests load what it imports from old worlds.

## Consequences

Slime versions 9 to 11 are refused: the format description gives no layout of them, and no published library writes them.
