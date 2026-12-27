# ADR-0718. A region format is a value that the caller hands over

## Context

Anvil and Linear become crates of their own ([ADR-0693](ADR-0693-a-crate-for-each-concern.md)). Anvil's storage named both formats in the enum `RegionFormat`, so its crate would depend on Linear's.

## Decision

- `RegionFormat` is a struct in `orewyn-storage`: the file extension, whether a write rewrites the whole file, and the function that opens a file.
- Each format states its own as a constant: `RegionFile::FORMAT` and `LinearRegion::FORMAT`.
- The Anvil storage uses `RegionFile::FORMAT` unless its caller hands it another.
- `orewyn-storage` lists the extensions of all region formats. A storage refuses a folder that holds files of another one, also when that format is not linked.

## Consequences

- A full upgrade covers Anvil's files and those of the storage's format. It no longer touches region files of a third format in the folder, which the storage cannot open.
- A new region format adds its extension to the list in `orewyn-storage`.
