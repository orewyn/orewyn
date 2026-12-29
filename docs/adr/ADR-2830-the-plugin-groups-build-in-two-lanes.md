# ADR-2830. The plugin groups build in two lanes

## Context

`cargo xtask plugins` builds the plugins with the same dependencies in one `cargo build`, and ran those builds one after another. One build of all plugins would give each the features of all, and cargo locks a target folder, so two builds in one folder do not run at the same time.

## Decision

The largest group builds in `test/plugins/target`, and the others build one after another beside it in `test/plugins/target/rest`. Their `.wasm` files are then copied to the main folder.

## Consequences

The dependencies that both lanes use are compiled twice and take disk space twice. The split is fixed by the size of the groups, not by their build time, so that each build finds what the last one left. Packaging stays sequential: it only appends a section to each file.
