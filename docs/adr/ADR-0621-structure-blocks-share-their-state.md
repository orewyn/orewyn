# ADR-0621. The blocks of a structure share the state of their palette entry

## Context

A structure file states each block state once in its palette, with up to 32 properties of 256 bytes, and each of up to 48³ blocks names one. Copying the state into each block let a file of tens of KiB take about 2 GiB (CWE-409, CWE-789).

## Decision

`StructureBlock` holds its name and properties as `Arc`, and the reader of structure files gives the blocks of one palette entry the same allocation. We do not set a budget on the expanded size: sharing removes the expansion and refuses no file.

## Consequences

The memory of a structure grows with its file and its count of blocks, not with their product. Code that changes a block's state replaces the value; it cannot change it in place. A crate that builds a `StructureBlock` passes `Arc` values.
