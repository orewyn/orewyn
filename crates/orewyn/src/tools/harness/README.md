<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::test

Preview: this API changes before 0.7.3.

The test harness for orewyn plugins. A test starts a real core with real plugins in one process, connects simulated players on the real protocol, and asserts on what they saw. It is not a mock of the host.

```rust,ignore
use orewyn::tools::harness::prelude::*;

#[test]
fn the_motd_counts_pings() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(2)
        .at_every_declared_scope()
        .assert(|view| assert_eq!(view.statuses().len(), 1));
}
```

- `plugin_under_test()` loads the package that `cargo orewyn test` built (`OREWYN_PACKAGE`); `plugin(path)` loads another package.
- The vanilla data is read from `OREWYN_DATA_DIR`, else from `data/vanilla` beside these sources ([ADR i1180](../../../../../docs/adr/i1180-the-harness-takes-the-data-folder-from-the-environment.md)).
- A scenario holds inputs only: seed, worlds, players, what they do, other plugins, steps and reloads. A step lasts three server ticks. All players join in one tick, step 1 starts 12 ticks later, and an observation is filed under the step of the tick that sent it ([ADR 0134](../../../../../docs/adr/0134-the-harness-files-observations-by-tick.md)).
- `generator("vendor:id")` gives every world of the run a generator, and `observe_block(step, player, x, y, z)` records the block that a player's client holds (`x,y,z name[properties]`, or `unloaded`), for tests of generators and of plugins that change blocks.
- `keep_players()` saves the default world in a temporary folder, so the instance keeps its players and a plugin can store values on them; each run starts without them ([ADR i1381](../../../../../docs/adr/i1381-a-scenario-that-keeps-its-players-saves-its-default-world.md)).
- `arena()` makes every world a flat stone floor with physics, `console(step, line)` builds on it and makes mobs, and `watch_entities(player)` records where they stand, read with `view.reached` and `view.entities` ([ADR i0727](../../../../../docs/adr/i0727-the-arena-is-a-superflat-world.md)).
- The result is an observation log ([ADR 0090](../../../../../docs/adr/0090-the-observation-log.md)): what players saw, sorted by step.
- `at_every_declared_scope()` runs the scenario at instance scope and at each scope of `[scaling] safe`, forcing regions to merge and split ([ADR 0091](../../../../../docs/adr/0091-how-the-harness-forces-regions-merges-and-splits.md)). Different logs fail the test with "the declaration is wrong" and two replay files.
- `reload_at(step)` reloads the plugin before the first tick of a step and compares with a run without a reload. A rolled back reload fails the test.
- The harness's own tests run against `test/plugins/harness-faults` (`package_under_test(path)`), one plugin with every fault; build it with `cargo xtask plugins`.
- A failed run saves recordings to `target/replays/`; `cargo xtask replay <file>` plays them again.

Packages of the layer: `orewyn` and `orewyn::tools::testclient`. Plugins never depend on this crate; only a plugin's tests do.
