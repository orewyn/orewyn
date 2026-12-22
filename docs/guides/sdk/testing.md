# Testing plugins

Preview: this API changes before 0.7.3.

`cargo loam test` builds the package, then runs your `tests/` with the harness (`loam-sdk-test`). The harness starts a real core in the test process, loads your package (`LOAM_PACKAGE`) and any others, connects simulated players on the real protocol and records what they see. It is not a mock of the host: a passing test means the real host did it ([design](../../design/testing.md)).

```rust,ignore
// templates/extension/tests/scenario.rs
Scenario::new()
    .plugin_under_test()
    .player("alice")
    .steps(6)
    .status_at(2)
    .status_at(4)
    .assert(|view| {
        let motds = view.statuses();
        assert!(motds[0].value.contains("Ping 1"), "{:?}", motds[0]);
    });
```

## The scenario

A scenario holds **inputs only**: `seed`, `worlds`, `player`, `client(player, brand, channels)`, `operator(player, level)`, `setting(plugin_id, key, value)`, `at(step, player, action)`, `status_at(step)`, `plugin(path)`, `steps`, `reload_at`, `generator(plugin_id)` (a generator for every world, so players get chunks) and `observe_block(step, player, x, y, z)` (the block as the player's client holds it: `x,y,z name[properties]`, or `unloaded`; read it back with `view.blocks("alice")`). What happens is a step: three server ticks, counted from two ticks past the players' warm-up, so a plugin that acts a fixed number of ticks after the join does not land on a step boundary and flip between two steps. The result is an **observation log**: what each player saw (system messages, action bars, titles, boss bars, the sidebar and its lines, teams, particles, respawns, disconnects, setback teleports, game mode and abilities changes, pings, menus with their items) and what the server list looked like, sorted by step ([ADR 0090](../../adr/0090-the-observation-log.md)). Internal state is not an observation.

A simulated player confirms each setback, as a vanilla client does, and `Action::ClickMenu(slot)` and `Action::CloseMenu` use its open menu. A player who is kicked leaves a `disconnected` observation with the reason, also during the warm-up (step 0), and does nothing more; the others play on.

## Scope comparison

`.at_every_declared_scope()` runs the scenario at instance scope, then at each scope in the manifest's `[scaling] safe`, with regions forced to merge and split ([ADR 0091](../../adr/0091-how-the-harness-forces-regions-merges-and-splits.md)). If the logs differ, the test fails, names both values and writes two replay files to `target/replays/`. Play one again with:

```sh
cargo loam test --replay target/replays/<test>-region.loamrpl
```

The scope applies to every plugin of the package under test: put plugins that declare different scopes in separate packages. At region scope the harness places the players with client moves, thousands of blocks apart, so a plugin that checks how far a player moves sees those moves too.

## Reload

`.reload_at(step)` reloads your plugin at that step and fails the test if players saw anything different from a run with no reload.

## A trapping plugin

A plugin that traps or runs out of time is turned off by the host. The harness reports it with the host's reason and the replay, instead of a silent empty log.

## Faster feedback

Tests start an instance each, about a second apiece. The first `cargo loam test` builds the host crates (a few minutes); later runs are incremental.
