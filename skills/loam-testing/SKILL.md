---
name: loam-testing
description: Use when writing or debugging tests for a Loam plugin: scenarios, observations, testing at every declared scope, reload tests, replays and cargo loam test.
---
Preview: this API changes before 0.7.3.

# Test a plugin

The command `cargo loam test` builds the package, then runs `tests/` against a real core in the test process.

## Steps

1. Build a `Scenario`: the plugin, players, steps, what to look at.
2. Assert on observations: what a player saw (messages, action bars, titles, boss bars, the sidebar and its lines, teams, particles, respawns, disconnects, teleports, game mode and abilities) or what the server list showed. Internal state is not observable.
3. Add `.at_every_declared_scope()` for a plugin that declares more than instance scope.
4. Add `.reload_at(step)` for a plugin that keeps state.

```rust,ignore
// skills/loam-testing/examples/pinger/tests/scenario.rs
Scenario::new()
    .plugin_under_test()
    .player("alice")
```

`Scenario`, `View`, `ObservationLog`, `Action` and `ScopeKind` are the prelude of `loam_sdk_test`. `.sibling("crate")` loads another crate of the workspace; `.plugin(path)` loads a package; `.worlds([...])` sets the worlds; `.at(step, "alice", Action::MoveTo(x, y, z))` moves a player; `.status_at(step)` looks at the server list; `.generator("vendor:id")` gives every world that generator so players get chunks, and `.observe_block(step, "alice", x, y, z)` records the block that the player's client holds (`view.blocks("alice")`, as `x,y,z name[properties]`, or `unloaded`).

`.client("alice", "fabric", &["mod:channel"])` sets what a player's client says, `.operator("alice", 4)` makes it an operator, `.setting("acme:guard", "max-speed", "8")` sets a plugin setting. Simulated players confirm setbacks, so `MoveTo` works after one. `Action::ClickMenu(slot)` and `Action::CloseMenu` use the open menu; the log shows `menu`, `menu-items` and `menu-closed`.

## Know the limits

- `Action` moves a player and nothing else: a scenario cannot swing, dig, use, change the held slot or send a custom payload yet. An acknowledged dig or use would show as a `block-ack` observation.
- A step is three ticks. What a player sees while joining (step 0) is not recorded, so assert on the server list, or on something after step 0. A kick is recorded in every step: `view.log().of_kind("disconnected")` has the player as `subject` and the reason as `value`, and that player does nothing more.
- Only the plugin under test changes scope; siblings stay at instance scope. The scope applies to every plugin of the package: plugins that declare different scopes go in separate packages.
- At region scope the harness places players with client moves thousands of blocks apart; a plugin that checks distances sees them.
- A step is real time. A heavily loaded machine can shift a message by one step and fail a scope comparison; run again before you change the plugin.
- A plugin cannot call its own contracts: add a caller crate and load it with `.sibling`.

## Replays

A failed scope or reload test writes two recordings to `target/replays/`. Play one with `cargo loam test --replay target/replays/<name>.loamrpl`.

## Failures to read

`the declaration is wrong` means the scope promise is false (see `loam-scopes`). `the reload changed what players see` means state was lost (see `loam-reload`).

## Does not cover

Writing the plugin: `loam-extension`. Docs: [testing guide](../../docs/guides/sdk/testing.md).
