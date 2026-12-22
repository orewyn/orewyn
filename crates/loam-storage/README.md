# loam-storage

Purpose: the world formats of milestones 0.8.0 and 0.8.1, and what the formats share ([ADR 0160](../../docs/adr/0160-the-storage-crate-and-the-converter.md)).

Public API: `Polar` (the `polar:storage` format, [ADR 0161](../../docs/adr/0161-the-polar-storage.md)), `WholeWorld`, `WorldFile` and `WorldImage` (a `loam:world-storage/api` provider for a format that keeps a world in one file), `write_atomic`, `zstd::{compress, decompress}` and `convert` (any storage provider to any other).

Depends on `loam-world` and, for NBT, `loam-protocol`. Must not depend on the kernel, the edge or the host.

Fuzz: `cargo +nightly fuzz run polar_file` in `fuzz/`.

Tests: unit tests of the Polar reader and writer, the atomic write, the zstd limit and the converter; `crates/loam-server/tests/convert.rs` converts worlds and checks what a client sees.
