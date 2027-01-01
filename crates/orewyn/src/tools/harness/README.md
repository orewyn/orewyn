<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::test

Preview: this API can still change.

The test harness for Orewyn plugins. A test starts a real core with real plugins in one process, connects simulated players on the real protocol, and asserts on what they saw. It is not a mock of the host.

```rust,ignore
use orewyn::tools::harness::prelude::*;

#[test]
fn the_motd_counts_pings() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(2)
        .assert(|view| assert_eq!(view.statuses().len(), 1));
}
```

- `plugin_under_test()` loads the package that `cargo orewyn test` built (`OREWYN_PACKAGE`); `plugin(path)` loads another package.
- The vanilla data is read from `OREWYN_DATA_DIR`, else from `data/vanilla` beside these sources ([ADR-0481](../../../../../docs/adr/ADR-0481-the-harness-takes-the-data-folder-from-the-environment.md)).
- A scenario holds inputs only: seed, worlds, players, what they do, other plugins, steps and reloads. A step lasts three server ticks, or one with `every_tick()`, so that a test acts and looks on every tick ([ADR-2944](../../../../../docs/adr/ADR-2944-a-scenario-can-step-one-tick-at-a-time.md)). All players join in one tick, step 1 starts 12 ticks later, and an observation is filed under the step of the tick that sent it ([ADR-0105](../../../../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).
- The loop holds before each step with a console command or an action, and chunks are made inside the tick, so both take effect in the same tick on any machine ([ADR-0723](../../../../../docs/adr/ADR-0723-the-harness-runs-in-lockstep.md)).
- `generator("vendor:id")` gives every world of the run a generator, and `observe_block(step, player, x, y, z)` records the block that a player's client holds (`x,y,z name[properties]`, or `unloaded`), for tests of generators and of plugins that change blocks.
- `observe_block_entity(step, player, x, y, z)` records the block entity that the client was told of (`x,y,z type data`, or `x,y,z none`).
- `dimension(world, "minecraft:the_end")` makes a world of the run a Nether or an End.
- Each run has its own SQLite database in a temporary folder: it starts empty, and no `orewyn.db` stays behind. The next tick waits for each answer, however slow the machine ([ADR-3030](../../../../../docs/adr/ADR-3030-the-harness-waits-for-database-answers.md)).
- `keep_players()` saves the default world in a temporary folder, so the instance keeps its players and a plugin can store values on them; each run starts without them ([ADR-0519](../../../../../docs/adr/ADR-0519-a-scenario-that-keeps-its-players-saves-its-default-world.md)).
- `Action::Sprint(true)` makes a player sprint until `Action::Sprint(false)`, so a test can assert what a sprinting or swimming player gets.
- `Action::Sneak(true)` holds the sneak key until `Action::Sneak(false)`, so a test can assert what a sneaking player gets.
- `Action::ClickButton(button)` presses a button of the open screen, such as an enchanting table's offer, and `Action::SetBeacon(primary, secondary)` chooses the powers of the open beacon.
- `data_pack(path, contents)` puts a file, such as an item tag, into a data pack of the default world, which is then saved in a temporary folder.
- `Action::Leave` and `Action::Join` take a player out and let it in again, and `restart_at(step)` restarts the instance with every world saved, after which its players join again ([ADR-0780](../../../../../docs/adr/ADR-0780-a-scenario-restarts-its-instance-and-its-players-join-again.md)). What a player sees on such a join is recorded.
- `arena()` makes every world a flat stone floor with physics and light, `console(step, line)` builds on it and makes mobs, and `watch_entities(player)` records where they stand, read with `view.reached` and `view.entities` ([ADR-0417](../../../../../docs/adr/ADR-0417-the-arena-is-a-superflat-world.md)).
- The result is an observation log ([ADR-0072](../../../../../docs/adr/ADR-0072-the-observation-log.md)): what players saw, sorted by step.
- `reload_at(step)` reloads the plugin before the first tick of a step and compares with a run without a reload. A rolled back reload fails the test. No reload budget applies ([ADR-0700](../../../../../docs/adr/ADR-0700-a-test-applies-no-reload-budget.md)).
- The harness's own tests run against `test/plugins/harness-faults` (`package_under_test(path)`), one plugin with every fault; build it with `cargo xtask plugins`.
- A failed run saves recordings to `target/replays/`; `cargo xtask replay <file>` plays them again.

Packages of the layer: `orewyn` and `orewyn::tools::testclient`. Plugins never depend on this crate; only a plugin's tests do.

The harness approves every permission that the plugins under test ask for ([ADR-0307](../../../../../docs/adr/ADR-0307-approve-plugin-permissions-one-by-one.md)).
