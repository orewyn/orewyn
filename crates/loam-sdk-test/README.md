# loam-sdk-test

Preview: this API changes before 0.7.3.

The test harness for Loam plugins. A test starts a real core with real plugins in one process, connects simulated players on the real protocol, and asserts on what they saw. It is not a mock of the host.

```rust,ignore
use loam_sdk_test::prelude::*;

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

- `plugin_under_test()` loads the package that `cargo loam test` built (`LOAM_PACKAGE`); `plugin(path)` loads another package.
- A scenario holds inputs only: seed, worlds, players, what they do, other plugins, steps and reloads. A step lasts three server ticks. Step 1 starts two ticks after a whole number of steps past the join, so that a plugin that acts a fixed number of ticks after the join does not sit on a step boundary.
- `generator("vendor:id")` gives every world of the run a generator, and `observe_block(step, player, x, y, z)` records the block that a player's client holds (`x,y,z name[properties]`, or `unloaded`), for tests of generators and of plugins that change blocks.
- The result is an observation log ([ADR 0090](../../docs/adr/0090-the-observation-log.md)): what players saw, sorted by step.
- `at_every_declared_scope()` runs the scenario at instance scope and at each scope of `[scaling] safe`, forcing regions to merge and split ([ADR 0091](../../docs/adr/0091-how-the-harness-forces-regions-merges-and-splits.md)). Different logs fail the test with "the declaration is wrong" and two replay files.
- `reload_at(step)` reloads the plugin between two ticks and compares with a run without a reload.
- A failed run saves recordings to `target/replays/`; `cargo xtask replay <file>` plays them again.

Packages of the layer: `loam-server` and `loam-testclient`. Plugins never depend on this crate; only a plugin's tests do.
