# Testing plugins

Preview: this API changes before 0.7.3.

`cargo orewyn test` builds the package, then runs your `tests/` with the harness, `orewyn::test`, which your crate turns on in its dev-dependencies (`orewyn = { .., features = ["test"] }`). The harness starts a real core in the test process, loads your package (`OREWYN_PACKAGE`) and any others, connects simulated players on the real protocol and records what they see. It is not a mock of the host: a passing test means the real host did it ([design](../../design/testing.md)).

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

A scenario holds **inputs only**: `seed`, `worlds`, `player`, `client(player, brand, channels)`, `operator(player, level)`, `setting(plugin_id, key, value)` (a value in its `config.toml`), `at(step, player, action)`, `status_at(step)`, `plugin(path)`, `package_under_test(path)` (a package that `cargo orewyn test` did not build), `steps`, `reload_at`, `generator(plugin_id)` (a generator for every world, so players get chunks), `physics()` (`vanilla:physics` in every world, which `collide` and block rays need), `generated_world(world, generator, seed)` (a generator and world seed of its own for one world) and `observe_block(step, player, x, y, z)` (the block as the player's client holds it: `x,y,z name[properties]`, or `unloaded`; read it back with `view.blocks("alice")`). What happens is a step: three server ticks. All players join in the same tick, step 1 starts 12 ticks later, and an observation belongs to the step of the tick that sent it, so a slow machine does not move it to the next step; a block that `observe_block` asks for belongs to the step it names ([ADR 0134](../../adr/0134-the-harness-files-observations-by-tick.md)). The last step also holds the ticks that the run waits for late effects (two steps). The result is an **observation log**: what each player saw (system messages, action bars, titles, boss bars, the sidebar and its lines, teams, numbers under names and in the tab list (`below-name`, `list-scores`, `score`), particles, sounds, stopped sounds, level events and block events, respawns, disconnects, setback teleports, cookies stored and transfers, pause menu links (`server-links`), game mode and abilities changes, the `limited_crafting` rule, a spectator's view moving into or out of an entity (`camera`, with no value), pings, menus with their items, dialogs, the experience bar, dropped items and pickups) and what the server list looked like, sorted by step ([ADR 0090](../../adr/0090-the-observation-log.md)). Internal state is not an observation, and the locator bar, which follows every move, is not recorded.

A plugin call may take 250 ms in a test, where an instance stops it after `plugin-limits.hard-deadline-ms` (20 ms by default), so that a busy machine does not fail a test. A call that never returns still traps. The soft deadline is the same as in an instance. The test instance sets `raise-limits` for every plugin, so a plugin gets the `[plugin.limits]` it asks for.

`Action` is what a player does at a step: `MoveTo(x, y, z)`, `Look(yaw, pitch)`, `Swing`, `StartDig(x, y, z)` and `FinishDig(x, y, z)` (in survival the instance refuses a finish that comes sooner than the block takes to break), `Use(x, y, z, Face::Up)` (a right click on a face) and the menu and dialog actions below. An accepted dig changes the block in creative and survival mode; a `block` observation shows it.

`Action::ClickMessage` clicks the [plugin click](events.md#clicks-in-messages) of the last message that had one; the message shows as `<custom orewyn:message>` before the text. A simulated player confirms each setback, as a vanilla client does, and `Action::ClickMenu(slot)`, `Action::TypeInMenu(text)` (in the field of an anvil menu) and `Action::CloseMenu` use its open menu; a menu on another screen than a chest shows as `menu-screen`, with the ID of the screen. `Action::ClickDialog(button, vec![("nick".into(), "Ann".into())])` presses a button (0 first) of the dialog it was shown, with those values typed in the inputs of those keys (`true` or `false` for a checkbox); the log shows `dialog` (title, text, input keys, buttons, and for more than a form whose buttons all answer, the type, the settings that are not the defaults and what each button does) and `dialog-cleared`. A press of a button that shows another dialog opens it, as the client does. A player who is kicked leaves a `disconnected` observation with the reason, also during the warm-up (step 0), and does nothing more; the others play on. `Action::Command("warp spawn".into())` runs a command, typed without its `/`; what the plugin answers is in `view.messages(player)`.

## Scope comparison

`.at_every_declared_scope()` runs the scenario at instance scope, then at each scope in the manifest's `[scaling] safe`, with regions forced to merge and split ([ADR 0091](../../adr/0091-how-the-harness-forces-regions-merges-and-splits.md)). If the logs differ, the test fails, names both values and writes two replay files to `target/replays/`. Play one again with:

```sh
cargo orewyn test --replay target/replays/<test>-region.orewynrpl
```

The scope applies to every plugin of the package under test: put plugins that declare different scopes in separate packages. At region scope the harness places the players with client moves, thousands of blocks apart, so a plugin that checks how far a player moves sees those moves too.

## Reload

`.reload_at(step)` reloads your plugin before the first tick of that step and fails the test if players saw anything different from a run with no reload. It also fails when the reload is rolled back (a `restore` that returns an error, traps or takes too long), with the reason.

## A trapping plugin

A plugin that traps or runs out of time is turned off by the host. The harness reports it with the host's reason and the replay, instead of a silent empty log.

## Faster feedback

Tests start an instance each, about a second apiece. The first `cargo orewyn test` builds the host crates (a few minutes); later runs are incremental.
