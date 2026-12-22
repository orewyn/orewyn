# loam-progress

Purpose: advancements and statistics. The catalogue of advancements, one player's progress, the triggers that grant criteria, the statistic counters, and vanilla's per-player JSON files. It has no threads and no clock, and it knows no Java packet types.

Public API:

- `Catalogue` (`load` an extraction, or `from_json`), `Advancement`, `AdvIdx`, and `catalogue::{Criterion, CritIdx, Display, Frame, Rewards}`.
- `Progress`: `handle` a `TriggerEvent`, `grant`, `revoke`, `grant_all`, `revoke_all`, `take_update`, `from_json`, `to_json`.
- `Trigger` (one for each vanilla trigger type), `TriggerEvent`, `Fact`.
- `predicate`: the compiled conditions, `Verdict` and the `External` seam for loot conditions.
- `Stats`, `StatType`.
- `Id`, `Tags`, `Timestamp`, `DATA_VERSION`, `Error`.

```rust,ignore
let catalogue = Catalogue::load(Path::new("data/vanilla/26.4.1"))?;
let mut player = Progress::new(&catalogue);
let event = TriggerEvent::new(Trigger::ChangedDimension)
    .with("to", Fact::Id(Id::parse("the_nether")?));
let outcome = player.handle(&catalogue, &event, now, &NoExternal);
for done in outcome.completed {
    // apply catalogue.advancement(done).rewards
}
let changes = player.take_update(&catalogue);
```

A new trigger is a file in `src/trigger/types/` and a line in the table of `src/trigger/mod.rs`.

Tests need the vanilla data (`cargo xtask extract-data`) and skip without it. `cargo bench -p loam-progress` measures trigger dispatch.

Must not depend on: `loam-protocol`, `loam-edge`, `loam-kernel`, `loam-host`, Wasmtime, or any other Loam crate.

Design: [advancements and statistics](../../docs/design/progress.md). Decisions: [ADR 0180](../../docs/adr/0180-the-loam-progress-crate.md) to [0184](../../docs/adr/0184-siblings-are-laid-out-in-identifier-order.md).
