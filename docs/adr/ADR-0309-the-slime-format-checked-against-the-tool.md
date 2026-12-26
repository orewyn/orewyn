# ADR-0309. The Slime format is checked against the AdvancedSlimePaper library

## Context

AdvancedSlimePaper publishes its serializer, readers and Anvil importer as a Java library (`com.infernalsuite.asp:core`, GPL-3.0).

## Decision

- **The library is the tool.** `cargo xtask slime-tool` fetches its pinned jars into `.cache/slime-tool/`, and `crates/orewyn/java/SlimeTool.java`, which only calls the library's public API, imports an Anvil world or loads and saves a Slime file. Nothing of ASP is committed or ported.
- **Both directions are tests.** A world that the importer wrote loads in orewyn; a file that orewyn wrote loads in the tool and, saved again by it, is what orewyn saved. Without the fetched tool the tests pass with a note, and fail in the full `cargo xtask check`.
- orewyn writes the parts in the order POI, block ticks, fluid ticks, and always writes them.

## Consequences

- The tool saves POI and scheduled ticks only of a world whose properties `savePOI`, `saveBlockTicks` and `saveFluidTicks` are true; they are false by default, and its importer reads neither.
- The tool keeps no order of NBT keys.
- A new release of the tool is a change of the pinned jars.
