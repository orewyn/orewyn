---
name: loam-testing
description: Use when writing or debugging tests for a Loam plugin: scenarios, observations, testing at every declared scope, reload tests, replays and cargo loam test.
---
Preview: this API changes before 0.7.3.

# Test a plugin

The command `cargo loam test` builds the package, then runs `tests/` against a real core in the test process.

## Steps

1. Build a `Scenario`: the plugin, players, steps, what to look at.
2. Assert on observations: what a player saw (messages, respawns, disconnects, teleports, game mode and abilities) or what the server list showed. Internal state is not observable.
3. Add `.at_every_declared_scope()` for a plugin that declares more than instance scope.
4. Add `.reload_at(step)` for a plugin that keeps state.

```rust,ignore
// skills/loam-testing/examples/pinger/tests/scenario.rs
Scenario::new()
    .plugin_under_test()
    .player("alice")
```

`Scenario`, `View`, `ObservationLog`, `Action` and `ScopeKind` are the prelude of `loam_sdk_test`. `.sibling("crate")` loads another crate of the workspace; `.plugin(path)` loads a package; `.worlds([...])` sets the worlds; `.at(step, "alice", Action::MoveTo(x, y, z))` moves a player; `.status_at(step)` looks at the server list.

## Know the limits

- A step is three ticks. What a player sees while joining (step 0) is not recorded, so assert on the server list, or on something after step 0.
- Only the plugin under test changes scope; siblings stay at instance scope. The scope applies to every plugin of the package: plugins that declare different scopes go in separate packages.
- At region scope the harness places players with client moves thousands of blocks apart; a plugin that checks distances sees them.
- Simulated players do not confirm a setback (`ctx.teleport`), so the host drops their later moves.
- Every simulated player sends the brand `vanilla` and no channels; test other clients with unit tests.
- A scenario cannot set plugin settings: plugins run with their defaults; test settings with unit tests.
- A step is real time. A heavily loaded machine can shift a message by one step and fail a scope comparison; run again before you change the plugin.
- A plugin cannot call its own contracts: add a caller crate and load it with `.sibling`.

## Replays

A failed scope or reload test writes two recordings to `target/replays/`. Play one with `cargo loam test --replay target/replays/<name>.loamrpl`.

## Failures to read

`the declaration is wrong` means the scope promise is false (see `loam-scopes`). `the reload changed what players see` means state was lost (see `loam-reload`).

## Does not cover

Writing the plugin: `loam-extension`. Docs: [testing guide](../../docs/guides/sdk/testing.md).
