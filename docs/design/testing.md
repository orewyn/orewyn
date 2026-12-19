# Testing

Loam uses a testing diamond ([ADR 0011](../adr/0011-testing-diamond.md)).

- **Integration tests** (most): `crates/loam-server/tests/`. Each test starts the server in the same process on a free port and drives it with `loam-testclient`. Tests assert only what a client observes.
- **Property tests**: every generated packet round-trips (`decode(encode(p)) == p`). VarInt, VarLong, NBT and text components round-trip.
- **Capture tests**: traffic recorded from a vanilla server, stored in `data/vanilla/captures/`, decodes and encodes again to the same bytes.
- **Fuzz tests**: `fuzz/` has one target per state and direction. They must not panic or allocate above the limits.
- **Benchmarks**: criterion benchmarks in `crates/loam-protocol/benches/`.

Run everything with `cargo nextest run --workspace`. Coverage: `cargo llvm-cov nextest --workspace`.
