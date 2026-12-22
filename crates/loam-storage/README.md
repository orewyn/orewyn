# loam-storage

Purpose: the world formats of milestones 0.8.0 and 0.8.1, and what the formats share ([ADR 0160](../../docs/adr/0160-the-storage-crate-and-the-converter.md)).

Public API: `Polar` (`polar:storage`, [ADR 0161](../../docs/adr/0161-the-polar-storage.md)), `Slime` (`slime:storage`, [ADR 0192](../../docs/adr/0192-the-slime-format.md); one reader module for each version over a shared chunk step), `WholeWorld`, `WorldFile` and `WorldImage` (a `loam:world-storage/api` provider for a format that keeps a world in one file), `write_atomic`, `zstd::{compress, decompress}` and `convert` (any storage provider to any other).

Depends on `loam-world`, `loam-anvil` (the chunk NBT converter), `loam-protocol` (NBT) and `loam-upgrade`. Must not depend on the kernel, the edge or the host.

Tests: unit tests of the Polar and Slime readers and writers, the atomic write, the zstd limit and the converter; `crates/loam-server/tests/convert.rs` converts worlds and checks what a client sees. Fuzz targets `polar_file` and `slime_world`. Slime sizes and times of 1024 chunks: `cargo test --release -p loam-storage measure -- --ignored --nocapture`.
