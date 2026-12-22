# loam-storage

Purpose: the world formats of milestones 0.8.0 and 0.8.1, and what the formats share ([ADR 0160](../../docs/adr/0160-the-storage-crate-and-the-converter.md)).

Public API: `Slime` (`slime:storage`, [ADR 0162](../../docs/adr/0162-the-slime-format.md); one reader module for each version over a shared chunk step), `WholeWorld`, `WorldFile` and `WorldImage` (a `loam:world-storage/api` provider for a format that keeps a world in one file), `write_atomic`, `zstd::{compress, decompress}` and `convert` (any storage provider to any other).

Depends on `loam-world`, `loam-anvil` (the chunk NBT converter), `loam-protocol` (NBT) and `loam-upgrade`. Must not depend on the kernel, the edge or the host.

Tests: unit tests of the Slime format (hand-edited files for both versions, both tick orders and refusals), the atomic write, the zstd limit and the converter; `crates/loam-server/tests/convert.rs` converts worlds and checks what a client sees. `fuzz/fuzz_targets/slime_world.rs` fuzzes the Slime reader. Sizes and times of 1024 chunks: `cargo test --release -p loam-storage measure -- --ignored --nocapture`.
