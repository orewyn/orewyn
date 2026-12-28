---
name: orewyn-testing
description: Use when writing or debugging tests for an orewyn plugin: scenarios, observations, reload tests, replays and cargo orewyn test.
---
Preview: this API can still change.

# Test a plugin

The command `cargo orewyn test` builds the package, then runs `tests/` against a real core in the test process. The core needs the vanilla data (`cargo xtask extract-data` in an orewyn checkout). The command finds it in the SDK's checkout or in the one that built `cargo-orewyn`; else set `OREWYN_DATA_DIR` to a `data/vanilla` folder. While you work, run only your test with `cargo orewyn test <name>`: it runs the tests whose names contain `<name>` (a name that matches nothing passes, so look for your test in the output). The harness approves every permission in the manifest; a real instance keeps the plugin off until its admin approves them.

## Steps

1. Build a `Scenario`: the plugin, players, steps, what to look at.
2. Assert on observations: what a player saw (messages, action bars, titles and titles taken off (`titles-cleared`, as `reset=true`), boss bars, the sidebar and its lines, teams with their rules, numbers beside names (`below-name`, `list-scores`, `score` as `place name number`), particles, sounds, stopped sounds and block effects, resource packs offered and removed, respawns, disconnects, teleports, cookies and transfers (`cookie`, `transfer`), pause menu links (`server-links`, as `label url, label url`), weather changes (`weather`, as `event level`), game mode and abilities, the `limited_crafting` rule as `limited-crafting`, a change of the view as `camera` with no value, filled maps as `map-data` with the map ID and the pixels sent (read the picture with `view.map_colors(player, id)`; `view_distance(chunks)` loads as much land as a map covers), the experience bar as `experience`: level and total, changes of the advancement screen as `advancements`: the shown advancements that toast and the criteria obtained, and dropped items as `item-entity` and pickups as `collected`) or what the server list showed. Internal state is not observable, and the locator bar is not recorded.
3. Add `.reload_at(step)` for a plugin that keeps state.

```rust,ignore
// skills/orewyn-testing/examples/pinger/tests/scenario.rs
Scenario::new()
    .plugin_under_test()
    .player("alice")
```

`Scenario`, `View`, `ObservationLog`, `Action` and `Face` are the prelude of `orewyn::test`. `.sibling("crate")` loads another crate of the workspace; `.plugin(path)` loads a package; `.package_under_test(path)` tests a package that `cargo orewyn test` did not build; `.worlds([...])` sets the worlds; `.without("vanilla:fishing")` turns a part of vanilla survival off, for a plugin that takes its place; `.at(step, "alice", Action::MoveTo(x, y, z))` moves a player; `.status_at(step)` looks at the server list; `.generator("vendor:id")` gives every world that generator so players get chunks, `.physics()` gives every world `vanilla:physics`, which `collide` and block rays need, `.mobs("vendor:id")` gives every world the mobs of that provider of `orewyn:mobs/api`, `.generated_world("far", "fallow:world-gen", seed)` gives one world of `.worlds` its own generator and world seed (name it after the first world, and no player loads its chunks), `.dimension("far", "minecraft:the_end")` makes a world of the run a Nether or an End (without `.arena()`, whose floor is for an overworld), and `.observe_block(step, "alice", x, y, z)` records the block that the player's client holds (`view.blocks("alice")`, as `x,y,z name[properties]`, or `unloaded`).

To test a mob, `.arena()` makes a flat stone floor with physics and light (stand at `y = 64`; a hollow underground is dark and mobs spawn in it; one `fill` changes at most 32768 blocks), `.console(step, "fill 4 64 -3 4 65 3 minecraft:stone")` builds on it, `.console(step, "summon pig 8 64 0")` or your own command makes the mob, and `.watch_entities("alice")` records where entities stand at the end of each step. Assert with `view.reached("alice", "pig", [0.5, 64.0, 0.5], 3.0)` (the first step it got that near, within `.steps(n)`) and `view.entities("alice")`, a list of `Sighting` (`step`, `kind`, `at`). A mob walks the same way in every run, a vanilla mob too, also one that reacts to a player's action.

To test what a player gets back, `.at(step, "alice", Action::Leave)` and a later `Action::Join` leave and join again (`Join` also lets in a late player that no `.player` names, and makes one who is there leave first), and `.restart_at(step)` restarts the instance with every world saved, the players and the database, after which those who were there join again. What they see on joining is recorded under that step (also after a restart); a player who joins acts again from the next step. A restart does not call `#[orewyn::save]`, so memory is lost: keep state in player data (`.keep_players()` before a plain `Leave`), a world or the database.

Each run starts with an empty database of its own, so assert on the rows that this run writes.

To test values stored on a player (`ctx.set_player_data`), add `.keep_players()`: it saves the default world in a temporary folder. Without it the calls answer `players are not kept`. Each run starts with players who were never there, and values stay across `.reload_at`.

`.client("alice", "fabric", &["mod:channel"])` sets what a player's client says, `.operator("alice", 4)` makes it an operator, `.setting("acme:guard", "max-speed", "8")` sets a value in the plugin's `config.toml`. Simulated players confirm setbacks, so `MoveTo` works after one. `Action::ClickMenu(slot)`, `Action::TypeInMenu(text)` (anvil field) and `Action::CloseMenu` use the open menu (`ClickMenu` and `CloseMenu` also a container or trade screen); the log shows `menu` (`menu-screen` with a screen ID for a menu that is not a chest), `menu-items` and `menu-closed`. `Action::ClickDialog(button, vec![("nick".into(), "Ann".into())])` presses a button of the open dialog (one that shows another dialog opens it); the log shows `dialog`, with the type, settings and button actions of anything but a plain form, and `dialog-cleared`. `Action::ClickMessage` clicks the `Text::on_click` of the last message or book page that had one. A book of `ctx.open_book` shows as `book`; an editor of `ctx.open_sign_editor` shows as `sign-editor`, and `Action::TypeSign([a, b, c, d].map(str::to_owned))` types in it and closes it. `Action::Command("warp spawn".into())` runs a command without its `/`. Items that an operator command gives show as `inventory` and `held-slot` observations; no action clicks the player's own inventory screen yet. A change of the recipe book shows as `recipe-book`.

## Know the limits

- `Action` moves (`MoveTo`), turns (`Look(yaw, pitch)`), swings (`Swing`), digs a block (`StartDig(x, y, z)`, then `FinishDig` after its break time) and uses a face of a block (`Use(x, y, z, Face::Up)`) or the item in the main hand (`UseItem(yaw, pitch)`, such as a cast), and uses the nearest entity of a type that the player sees (`UseEntity("villager".into())`, without `minecraft:`; a plugin hears `orewyn:player/interact-entity`). The run fails when the player sees none, so give the entity steps to appear, and stand within reach. It cannot change the held slot or send a custom payload yet. An acknowledged dig or use shows as a `block-ack` observation.
- A step is three server ticks, and an observation belongs to the step of the tick that sent it. A block that `.observe_block` asks for belongs to the step it names, even if the player gets to it late. What a player sees while joining (step 0) is not recorded, so assert on the server list, or on something after step 0. A kick is recorded in every step: `view.log().of_kind("disconnected")` has the player as `subject` and the reason as `value`, and that player does nothing more until an `Action::Join`.
- A test waits for every call, and a call traps after 10 s. An instance waits 20 ms by default for a decision, an apply hook or a claimed block (more when `[plugin.limits]` asks for more and the config sets `raise-limits`), then takes the timeout results without a trap, so a slow plugin can pass here and be late there: watch for `overran` and keep calls short.
- A plugin that traps during a run, even once, fails the test with the host's reason, also when a job traps and `job_done` ignores the error (a job that still runs at the end is not reported).
- A console command and a player's action take effect in the same tick on any machine. A test that fails only on a busy machine is a bug: report it, do not add steps.
- All players join in one tick; a plugin that acts every N ticks has the same phase in every run only if N divides 20.
- A plugin cannot call its own contracts: add a caller crate and load it with `.sibling`.

## Replays

A failed reload test writes two recordings to `target/replays/`. Play one with `cargo orewyn test --replay target/replays/<name>.orewynrpl`.

## Failures to read

`the reload changed what players see` means state was lost; `the reload at step N was rolled back` means `save` or `restore` failed, and the reason follows (see `orewyn-reload`). A test applies no reload time budget, so a slow reload passes here and can still be rolled back on an instance (`plugin-reload.budget-ms`).

## Find a slow plugin

On a running instance, `profiler start` and later `profiler stop` in the console list each plugin's time, calls, memory and traps, the dearest first: see the [operations guide](../../docs/guides/operations.md#plugin-profiler).

## Does not cover

Writing the plugin: `orewyn-game-logic`. Docs: [testing guide](../../docs/guides/sdk/testing.md).
