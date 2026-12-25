# i0305. The Slime format, checked against the tool

Status: accepted

## Context

[ADR 0192](0192-the-slime-format.md) wrote the reader and writer from the format description alone: no file of an AdvancedSlimePaper (ASP) tool had been read, and orewyn's files had not been loaded by one. ASP publishes its serializer, readers and Anvil importer as a Java library (`com.infernalsuite.asp:core`, GPL-3.0, Java 25, built for Minecraft 26.3).

## Decision

**The library is the tool.** `cargo xtask slime-tool` fetches its pinned jars into `.cache/slime-tool/`, and `crates/orewyn/java/SlimeTool.java`, which only calls the library's public API, imports an Anvil world or loads and saves a Slime file. Nothing of ASP is committed or ported.

**Both directions are tests** (`tests/it/storage/slime_tool.rs`). A world that the importer wrote loads here; a file that orewyn wrote loads there and, saved again by the tool, is what orewyn saved. Without the fetched tool they pass with a note, and fail in the full `cargo xtask check`, as the reference recordings do.

**What the files settled** of ADR 0192's assumptions: the four hold. The tool writes the parts in the order POI, block ticks, fluid ticks.

## Consequences

- The tool saves POI and scheduled ticks only of a world whose properties `savePOI`, `saveBlockTicks` and `saveFluidTicks` are true; they are false by default, and its importer reads neither. A map from such a server has none, whatever the source world had. orewyn writes them always.
- The tool keeps no order of NBT keys.
- The tool's own maps are of Minecraft 26.3 and go through the upgrade.
- A new release of the tool is a change of the pinned jars.
