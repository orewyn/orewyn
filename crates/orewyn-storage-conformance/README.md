<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-storage-conformance

Purpose: one suite that shows that a world storage opens, loads, saves, closes, reads only, keeps unknown data and survives a crash during a save ([ADR-2860](../../docs/adr/ADR-2860-a-conformance-suite-for-world-storages.md)).

Public API:

- `Subject`: a provider under test, with what its format cannot hold (`cannot`).
- `check`: runs the suite on a subject and panics at the first fault.
- `Part`: what a format may be unable to hold.

Run it from a test of its own, on the test's thread (the default of `cargo test` and nextest):

```rust,ignore
#[test]
fn my_storage_passes() {
    check(&Subject {
        provider: &|| Box::new(MyStorage::new(registries())),
        path: "world",
        formats: registries().formats(),
        blocks: [1, 2],
        biomes: [0, 1],
        cannot: &[Part::Seed],
    });
}
```

Tests: `tests/it/providers.rs` runs it on `vanilla:anvil`, `linear:storage`, `polar:storage` and `slime:storage`.

Must not depend on: any crate of the workspace but `orewyn-model` and `orewyn-shared`, outside its tests.
