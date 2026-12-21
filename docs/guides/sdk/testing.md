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

A scenario holds **inputs only**: `seed`, `worlds`, `player`, `at(step, player, action)`, `status_at(step)`, `plugin(path)`, `steps`, `reload_at`. What happens is a step: three server ticks. The result is an **observation log**: what each player saw (system messages, respawns, disconnects, setback teleports, game mode and abilities changes) and what the server list looked like, sorted by step ([ADR 0090](../../adr/0090-the-observation-log.md)). Internal state is not an observation.

## Scope comparison

`.at_every_declared_scope()` runs the scenario at instance scope, then at each scope in the manifest's `[scaling] safe`, with regions forced to merge and split ([ADR 0091](../../adr/0091-how-the-harness-forces-regions-merges-and-splits.md)). If the logs differ, the test fails, names both values and writes two replay files to `target/replays/`. Play one again with:

```sh
cargo loam test --replay target/replays/<test>-region.loamrpl
```

The scope applies to every plugin of the package under test. Put plugins that declare different scopes in separate packages. At region scope the harness places the players with client moves, thousands of blocks apart, so a plugin that checks how far a player moves sees those moves too. The simulated players do not confirm a setback teleport, so the host drops every later move of that player. Every simulated player sends the brand `vanilla` and no channels. A scenario cannot set plugin settings, so plugins run with their defaults.

## Reload

`.reload_at(step)` reloads your plugin at that step and fails the test if players saw anything different from a run with no reload.

## A trapping plugin

A plugin that traps or runs out of time is turned off by the host. The harness reports it with the host's reason and the replay, instead of a silent empty log.

## Faster feedback

Tests start an instance each, about a second apiece. The first `cargo loam test` builds the host crates (a few minutes); later runs are incremental.
