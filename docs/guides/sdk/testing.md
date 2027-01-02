# Testing plugins

Preview: this API can still change.

`cargo orewyn test` builds the package, then runs your `tests/` with the harness, `orewyn::test`, which your crate turns on in its dev-dependencies (`orewyn = { .., features = ["test"] }`). The harness starts a real core in the test process, loads your package (`OREWYN_PACKAGE`) and any others, connects simulated players on the real protocol and records what they see. It is not a mock of the host: a passing test means the real host did it ([design](../../design/testing.md)).

```rust,ignore
// test/plugins/motd/tests/scenario.rs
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

## Run one test

`cargo orewyn test <name>` builds the package, then runs only the tests whose names contain `<name>`, as `cargo test <name>` does:

```sh
cargo orewyn test warp_answers
```

In a workspace it applies the name to every plugin crate, and a crate with no match runs none. A name that matches nothing passes, so look for your test in the output.

## Vanilla data

The instance of a test needs the vanilla data of an Orewyn checkout: run `cargo xtask extract-data` in one, with Java 25. `cargo orewyn test` finds the data of the SDK's checkout, or of the checkout that built `cargo-orewyn`, so a plugin that takes the SDK by git needs nothing more. To use another folder, or to run plain `cargo test`, set `OREWYN_DATA_DIR` to a `data/vanilla` folder ([ADR-0481](../../adr/ADR-0481-the-harness-takes-the-data-folder-from-the-environment.md)).

## The scenario

A scenario holds **inputs only**: `seed`, `worlds`, `player`, `client(player, brand, channels)`, `operator(player, level)`, `setting(plugin_id, key, value)` (a value in its `config.toml`), `data_pack(path, contents)` (see [give the world a data pack](#give-the-world-a-data-pack)), `at(step, player, action)`, `status_at(step)`, `plugin(path)`, `package_under_test(path)` (a package that `cargo orewyn test` did not build), `steps`, `reload_at`, `generator(plugin_id)` (a generator for every world, so players get chunks), `view_distance(chunks)` (how far players see, 2 without it), `physics()` (`vanilla:physics` in every world, which `collide` and block rays need), `mobs(plugin_id)` (the plugin that runs the mobs of every world, a [mob provider](mob-providers.md), without which mobs stand still), `generated_world(world, generator, seed)` (a generator and world seed of its own for one world), `keep_players()` (see [keep the players](#keep-the-players)), `arena()`, `without(part)` (turns a [part of vanilla survival](../plugins.md#turn-off-parts-of-vanilla-survival) off, such as `vanilla:hives`, for a plugin that takes its place), `restart_at(step)` (see [leave, join and restart](#leave-join-and-restart)), `console(step, line)` and `watch_entities(player)` (see [arena](#test-a-mob-in-the-arena)) and `observe_block(step, player, x, y, z)` (the block as the player's client holds it: `x,y,z name[properties]`, or `unloaded`; read it back with `view.blocks("alice")`). What happens is a step: three server ticks, or one with [every tick](#act-and-look-on-every-tick). All players join in tick 21 ([ADR-0711](../../adr/ADR-0711-the-harness-runs-the-same-ticks-in-every-run.md)), step 1 starts 12 ticks later, and an observation belongs to the step of the tick that sent it, so a slow machine does not move it to the next step; a block that `observe_block` asks for belongs to the step it names ([ADR-0105](../../adr/ADR-0105-the-harness-files-observations-by-tick.md)). The last step also holds the ticks that the run waits for late effects (two steps). The result is an **observation log**: what each player saw (system messages, action bars, titles, boss bars, the sidebar and its lines, teams, numbers under names and in the tab list (`below-name`, `list-scores`, `score`), particles, sounds, stopped sounds, level events and block events, respawns, disconnects, setback teleports, cookies stored and transfers, pause menu links (`server-links`), the post effects on the screen (`post-effects`, the whole list each time the client is told it, without an empty one where the screen had none), game mode and abilities changes, the `limited_crafting` rule, a spectator's view moving into or out of an entity (`camera`, with no value), pings, the entities that a watching player saw, menus with their items, dialogs, the experience bar, filled maps (`map-data`: the number, then `west,north,width,height` and the colours in hexadecimal; `view.map_colors(player, id)` puts them together), dropped items and pickups) and what the server list looked like, sorted by step ([ADR-0072](../../adr/ADR-0072-the-observation-log.md)). Internal state is not an observation, and the locator bar, which follows every move, is not recorded.

A test waits for every call of a plugin, so plugins run in step with the tick and a busy machine does not change what a test sees. An instance waits for a decision only `plugin-limits.hard-deadline-ms` (20 ms by default). A call that runs for 10 seconds traps, in a test too. The soft deadline is the same as in an instance. The test instance sets `raise-limits` for every plugin, so a plugin gets the `[plugin.limits]` it asks for.

`Action` is what a player does at a step: `MoveTo(x, y, z)`, `Look(yaw, pitch)`, `Sprint(true)` and `Sprint(false)` (starts and stops to sprint; a player who sprints in water swims, and `MoveTo` is what moves it), `Sneak(true)` and `Sneak(false)` (holds and lets go of the sneak key; a sneaking player who uses an item on a block passes the block's own use by, so your plugin hears `orewyn:player/use-item-on-block`), `Swing`, `UseItem(yaw, pitch)` (the item in the main hand, used towards there, such as a cast), `ReleaseItem` (lets go of the item in use: `UseItem` draws a bow and `ReleaseItem` shoots it, at full strength after 20 ticks, which is 7 steps), `StartDig(x, y, z)` and `FinishDig(x, y, z)` (in survival the instance refuses a finish that comes sooner than the block takes to break), `Use(x, y, z, Face::Up)` (a right click on a face), `UseEntity("villager".into())` (a right click with the main hand on the nearest entity of that type that the player sees, named without `minecraft:`; the run fails when it sees none, and the instance ignores a use that is out of reach) and `Leave` and `Join` (see [leave, join and restart](#leave-join-and-restart)) and the menu and dialog actions below. An accepted dig changes the block in creative and survival mode; a `block` observation shows it.

`Action::TypeSign(lines)` types four lines in the [sign editor](events.md#books-and-sign-editors) that was last opened and closes it (`sign-editor` shows that one opened); a book that opens shows as `book`, its pages one a line. `Action::ClickMessage` clicks the [plugin click](events.md#clicks-in-messages) of the last message or book page that had one; the message shows as `<custom orewyn:message>` before the text. A simulated player confirms each setback, as a vanilla client does, and `Action::ClickMenu(slot)`, `Action::TypeInMenu(text)` (in the field of an anvil menu) and `Action::CloseMenu` use its open menu. `ClickMenu` and `CloseMenu` also work on a container or trade screen. `Action::ClickButton(button)` presses a button (0 first) of the open screen, such as an offer of an enchanting table, and `Action::SetBeacon("speed".into(), None)` chooses the powers of the open beacon once a payment lies in it (the log shows what the screen holds in `menu-items` and its numbers in `screen-data`); a menu on another screen than a chest shows as `menu-screen`, with the ID of the screen. `Action::ClickDialog(button, vec![("nick".into(), "Ann".into())])` presses a button (0 first) of the dialog it was shown, with those values typed in the inputs of those keys (`true` or `false` for a checkbox); the log shows `dialog` (title, text, input keys, buttons, and for more than a form whose buttons all answer, the type, the settings that are not the defaults and what each button does) and `dialog-cleared`. A press of a button that shows another dialog opens it, as the client does. A player who is kicked leaves a `disconnected` observation with the reason, also during the warm-up (step 0), and does nothing more until it joins again; the others play on. `Action::Command("warp spawn".into())` runs a command, typed without its `/`; what the plugin answers is in `view.messages(player)`.

`view.calls()` counts the calls of each plugin in the run, by plugin ID, so that a test can show that a plugin was left alone, such as one whose [tick sleeps](events.md#the-tick) while nobody is online.

## Act and look on every tick

`.every_tick()` makes each step one server tick. Use it to hold a plugin to a recording that lists every tick. `.steps(n)` then counts ticks, and `console`, `at`, `observe_block` and the other calls name a tick. A look at step `s` reads what the client holds at the start of that step, so a change that a command of step `s` makes is there at step `s + 1`. In this example the look at step 3 gives `gold_block` and the look at step 4 gives `diamond_block`.

```rust,ignore
// crates/orewyn/src/tools/harness/determinism.rs
Scenario::new()
    .every_tick()
    .arena()
    .package_under_test(&package)
    .player("alice")
    .console(2, "blink")
    .observe_block(3, "alice", 2, 64, 2)
    .observe_block(4, "alice", 2, 64, 2)
```

A player who joins at step `s` acts again from step `s + 2`, because the join takes two ticks. The run fails when the player acts at step `s + 1`.

`observe_block_entity(step, player, x, y, z)` reads the block entity there: `x,y,z type data`, with the type without `minecraft:` and the data as SNBT, or `x,y,z none`. Read it with `view.block_entities("alice")`. It holds only what the client was told: a chunk that was sent, or an update. For a block that a piston moves, the data has the moved block (`blockState`), `facing`, `extending` and `source`. The core tells no client this data while it moves a block, and neither does a plugin's `set_moving`, so the look gives `none` then. The block state (`moving_piston[facing=east,type=normal]`, with `observe_block`) and the `block-event` observation still arrive. A plugin that writes the block entity, with `set_block_entities`, tells the clients.

## The database

Each run of a scenario has its own database, so a plugin that uses `ctx.transaction` starts with empty tables and leaves no `orewyn.db` in its crate folder. The rows stay across `reload_at`. The next tick waits for each answer, so `ctx.transaction` answers in the tick after the call, on any machine ([ADR-3030](../../adr/ADR-3030-the-harness-waits-for-database-answers.md)).

## Keep the players

The worlds of a run are not saved, so the instance keeps no players, and `ctx.player_data`, `ctx.set_player_data` and `ctx.remove_player_data` answer `players are not kept`, as on such an instance. `.keep_players()` saves the default world (the first of `worlds`) with `vanilla:anvil` in a temporary folder, so the instance keeps its players ([ADR-0519](../../adr/ADR-0519-a-scenario-that-keeps-its-players-saves-its-default-world.md)). Values stay across `reload_at`. Each run of the scenario (without the reload and with it) starts with players who were never there.

```rust,ignore
// crates/orewyn/tests/it/harness/players.rs
visits()
    .keep_players()
    // Between `set` and the reads that follow.
    .reload_at(7)
```

## Give the world a data pack

`.data_pack(path, contents)` puts a file into a data pack of the default world (the first of `worlds`), at its path inside the pack. The pack holds for the whole instance, so you can assert that your plugin follows what a pack changes, such as an item tag. Call it once for each file; the harness writes `pack.mcmeta`. In the example below, `ADVANCEMENT` is an advancement for an item of the tag `#test:junk`, and `scene give` is a command of a test plugin of this repository that the console runs. In your scenario, use a command of your own plugin. The default world is then saved in a temporary folder, so the instance also [keeps its players](#keep-the-players).

```rust,ignore
// crates/orewyn/tests/it/harness/data_packs.rs
let tag = r#"{"values":["minecraft:dirt"]}"#;
Scenario::new()
    .data_pack("data/test/tags/item/junk.json", tag)
    .data_pack("data/test/advancement/junk.json", ADVANCEMENT)
    .arena()
    .player("alice")
    .plugin(package("orewyn_test_scene"))
    .console(1, "scene give alice 1 minecraft:dirt")
    .steps(6)
```

## Leave, join and restart

`Action::Leave` closes a player's connection; a player who is gone does nothing. `Action::Join` connects the player again, or lets in one that no `.player` names, so it can also join late. A player who is still there leaves first. `.restart_at(step)` has every player leave, stops the instance, starts a new one with the same saved worlds, players and database, and lets the players who were there join it, before the actions of that step. It saves every world, as `.keep_players()` saves the default one. What a player sees from its join on is recorded under that step, so you assert on what a plugin gives it back. A player joins after the other actions of its step and acts again from the next step ([ADR-0780](../../adr/ADR-0780-a-scenario-restarts-its-instance-and-its-players-join-again.md)).

```rust,ignore
// crates/orewyn/tests/it/harness/rejoin.rs
keeper()
    .arena()
    .plugin(package("orewyn_test_scene"))
    .console(
        2,
        "scene fill orewyn:world 2 64 2 2 64 2 minecraft:gold_block",
    )
    .restart_at(5)
    .observe_block(8, "alice", 2, 64, 2)
```

What the plugin holds only in memory is gone after a restart: keep it in [player data, a world or the database](data.md), or in `#[orewyn::save]` for a [reload](reload.md), which a restart does not call.

## Test a mob in the arena

`.arena()` makes every world (but a `generated_world`) an endless flat floor of stone with `vanilla:physics` and `vanilla:lighting`, on which players and mobs stand at `y = 64`; players join at `0.5, 64, 0.5`. It takes the place of `generator`. `.console(step, line)` runs a command at the console, typed without its `/`: `fill` and `setblock` build walls and pools, `summon` puts a vanilla mob there, and your plugin's own command makes its mob. `.watch_entities("alice")` makes a player note, at the end of every step, where each entity that is no player stands.

```rust,ignore
// test/plugins/worm/tests/scenario.rs
let player = [0.5, 64.0, 0.5];
Scenario::new()
    .arena()
    .plugin_under_test()
    .player("alice")
    .watch_entities("alice")
    // The wall stands between the player and the worm.
    .console(1, "fill 4 64 -3 4 65 3 minecraft:stone")
    .console(2, "worm 8 64 0")
    // The time the worm has.
    .steps(80)
    .assert(|view| {
        let way = view.entities("alice");
        assert!(
            view.reached("alice", "silverfish", player, 3.0).is_some(),
            "{way:?}"
        );
    });
```

`view.reached(player, kind, target, distance)` is the first step at which the player saw an entity of that type (without `minecraft:`) within that many blocks of the target, or `None`: the time limit of the mob is the number of `steps`. `view.entities(player)` is every sighting, with its `step`, `kind` and position `at` (to a tenth of a block), for what a mob must never do, such as stand in a wall. A vanilla mob that goes to what a player holds needs the item first: `console(2, "give alice minecraft:carrot")`.

A mob walks the same way in every run, a vanilla mob too. A `console` command and a player's action take effect in the same tick in every run, and a chunk is ready in the same tick, however busy the machine is ([ADR-0723](../../adr/ADR-0723-the-harness-runs-in-lockstep.md)).

Mobs spawn by themselves only as the plugin of `.mobs("...")` lists them, by vanilla's rules. A room that you hollow out of the stone is dark, so the monsters and bats of its lists appear in it, and its glow squid in dark water at `y = 30` or lower. They appear more than 24 blocks from every player and, on a floor, only on the exact height that the cycle draws, so give a room some space and hundreds of steps. One `fill` changes at most 32768 blocks (the game rule `max_block_modifications`); a larger one changes nothing.

## Reload

`.reload_at(step)` reloads your plugin before the first tick of that step and fails the test if players saw anything different from a run with no reload. It also fails when the reload is rolled back (a `restore` that returns an error or traps), with the reason. A test applies no [reload budget](reload.md): a reload that is slow, for example of a package with many plugins, does not fail it ([ADR-0700](../../adr/ADR-0700-a-test-applies-no-reload-budget.md)). An instance does apply its budget, so a package that passes here can still be rolled back there.

## A trapping plugin

A trap or a timeout fails the scenario, also a single one that the host answers with a new copy, and also one in a [job](data.md#run-long-work-beside-the-tick) whose error the plugin ignores. A job that still runs when the scenario ends is not reported. The failure names the plugin, the host's reason for its first trap (such as `the hang deadline passed`) and the replay. For a plugin that the host paused, after three traps within a minute, it also says so.

## World storage

A plugin cannot provide world storage ([ADR-0476](../../adr/ADR-0476-storage-is-not-a-plugin-contract.md)), so the harness does not test one. A Rust implementation of the trait `WorldStorage` runs the [storage conformance suite](../../../crates/orewyn-storage-conformance/README.md) that the built-in storages pass.

## Faster feedback

Tests start an instance each, about a second apiece. The first `cargo orewyn test` builds the host crates (a few minutes); later runs are incremental.
