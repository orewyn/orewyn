# Data: components and queries

Preview: this API can still change.

A plugin reads and writes the server's data through **queries**: named lists of rows. A row is an entity (a player, or an [entity of a plugin](#entities-of-a-plugin)) that has all the components the query reads. The host fills the columns before the call and applies your writes after it.

## Declare

```toml
[plugin.components."example:motd/seen"]   # a component this plugin defines
size = 4                                   # bytes in one row

[plugin.queries.players]
read = ["host:player/profile", "example:motd/seen"]
write = ["example:motd/seen"]
```

## Offline mode

`ctx.offline_mode()` (permission `host:instance/read`, a `world-plugin` or `stateful-world-plugin` crate) is true when the instance accepts players without an account: `online-mode = false` and no proxy forwards players. Use it to offer a development tool only there.

The same permission gives `ctx.running_plugin_versions()`, the ID and version of each plugin that runs (a reloaded plugin shows its new version), and `ctx.instance_name()`, the [`cluster.name`](../../reference/config.md) of the instance. Set the name on a standalone instance too when several instances share a database, so a plugin can tell their rows apart; it is empty when unset.

With the same permission a plugin reads more about the instance:

| Call | Gives |
|---|---|
| `ctx.tick_time()` | The average time of the last 100 ticks, zero before the first ends |
| `ctx.tick_rate()` | The ticks a second the instance aims for, 20 unless a plugin set another, or fewer when the average tick takes too long for it |
| `ctx.max_players()` | The player limit |
| `ctx.running_plugins()` | The IDs of the plugins that run, sorted; one that traps disabled is not in it |
| `ctx.orewyn_version()`, `ctx.minecraft_version()` | The versions of Orewyn and of the game |

The values do not change within a tick, and a replay gives the recorded tick time. A plugin can do less work when the tick is late:

```rust
# use orewyn::prelude::*;
# fn f(ctx: &Ctx) {
let late = ctx.tick_time().as_millis() > 40;
# let _ = late;
# }
```

## The ticks of the instance

With `host:instance/manage` a plugin does what `/tick` does:

| Call | Does |
|---|---|
| `ctx.set_tick_rate(rate)` | Aims for 1 to 10000 ticks a second |
| `ctx.set_frozen(true)` | Freezes the game: entities, blocks, time and weather stand still, while players and plugins act |
| `ctx.step_ticks(n)` | Runs `n` ticks of a frozen game; 0 ends the step |
| `ctx.sprint_ticks(n)` | Runs `n` ticks as fast as the machine can; 0 ends the sprint |

Freezing ends a step and a sprint. Unfreezing with `ctx.set_frozen(false)` leaves them running.

`ctx.ticking()` (`host:instance/read`) gives the rate, `frozen`, and the ticks left of a step and a sprint. `ticking.stands()` is true while the game stands still: a plugin that moves things itself waits then, because its systems and timers still run.

```rust
# use orewyn::prelude::*;
# fn f(ctx: &mut Ctx) -> Result<(), Error> {
ctx.set_frozen(true)?;
ctx.step_ticks(5)?;
# Ok(())
# }
```

Each change applies during the tick and shows in `ctx.ticking()` from the next one. None is saved: a restarted instance ticks 20 times a second ([ADR-0646](../../adr/ADR-0646-plugins-control-the-ticks.md)).

## Stop, save and the idle timeout

With `host:instance/operate` a plugin does what `/stop`, `/save-all`, `/save-off`, `/save-on` and `/setidletimeout` do:

| Call | Does |
|---|---|
| `ctx.stop_instance()` | Stops the instance, which saves first |
| `ctx.save_instance()` | Saves everything, also while the saving between ticks is off |
| `ctx.set_autosave(false)` | Turns the saving between ticks off |
| `ctx.set_idle_timeout(n)` | Kicks a player who is idle for `n` minutes; 0 kicks none. A game instance of a cluster refuses it |

`ctx.autosave()` (`host:instance/read`) says whether the saving between ticks is on. `save_instance` gives a ticket. The answer arrives in a later tick at `#[orewyn::saved]`, at the plugin that asked, and is an error when not everything was written. Turn the saving off, save and wait for the answer: the world files are then [at rest for a copy](../worlds.md).

```rust
# use orewyn::prelude::*;
# fn f(ctx: &mut Ctx) -> Result<(), Error> {
ctx.set_autosave(false)?;
ctx.save_instance()?;
# Ok(())
# }
```

Neither setting is saved: a restarted instance saves between ticks and takes the idle timeout of its config ([ADR-3416](../../adr/ADR-3416-plugins-operate-the-instance.md)).

## Backups, pre-generation and the profiler

A plugin does what `/backup`, `/pregenerate` and `/profiler` do. Each needs its own permission.

| Call | Does |
|---|---|
| `ctx.start_backup()` | Starts a backup (`host:instance/backups`) |
| `ctx.backups()` | Gives `available`, `running`, `ended`, `last` and the `names` of the backups |
| `ctx.start_pregeneration_around_spawn(world, radius)` | Generates the square around the spawn (`host:instance/pregeneration`) |
| `ctx.start_pregeneration_around(world, x, z, radius)` | Generates the square around a column |
| `ctx.start_pregeneration_border(world)` | Generates what the world border holds |
| `ctx.pause_pregeneration(world)` and `resume_`, `cancel_` | Steers the run of a world |
| `ctx.pregeneration_runs()` | Gives `world`, `done`, `total`, `missing` and `paused` of each run |
| `ctx.start_profiler()`, `ctx.stop_profiler()` | Times the plugins in between (`host:instance/profiler`) |
| `ctx.profiler_report()` | Gives the ticks and one row for each plugin |

What you read is as it stood when the tick began, so a change shows from the next tick. To learn how a backup ended, note `ended` before you start it, poll with a timer until it grows, then read `last`: the name of the new backup, or why it failed. A run goes on after a restart, and leaves the list once its chunks are saved.

## Who is online

`ctx.players()` lists every player who is online, in any world, ordered by name. Each entry has the `handle`, `name`, `uuid`, `world`, `position`, `yaw` and `pitch`, as the last tick left them. It needs `host:players/read` and a `world-plugin` or `stateful-world-plugin` crate. No query in the manifest is needed.

```rust
# use orewyn::prelude::*;
# fn f(ctx: &mut Ctx, arena: WorldHandle) -> Result<(), Error> {
if let Some(player) = ctx.player_named("Alex")? {
    ctx.send_nearby_message(player.world, player.position, 30.0, "Alex is here")?;
}
ctx.send_world_message(arena, "The match starts")?;
ctx.send_message_for_all("A new match is open")?;
# Ok(())
# }
```

| Call | What it does |
|---|---|
| `ctx.player_named(name)` | The player with this name, whatever its capitals |
| `ctx.player_by_uuid(uuid)` | The player with this UUID |
| `ctx.players_near(world, point, radius)` | The players of a world at most `radius` blocks from a point |
| `ctx.send_message_for_all(text)` | A system message to everyone |
| `ctx.send_world_message(world, text)` | A system message to the players of a world |
| `ctx.send_nearby_message(world, point, radius, text)` | A system message to the players near a point |

The three `send` calls also need `host:display/write`. The list holds the players of this instance only ([ADR-2898](../../adr/ADR-2898-plugins-list-the-players-who-are-online.md)).

## Turn a player

`ctx.turn(player, yaw, pitch)` turns a player where it is. It needs `host:clients/manage`. The player keeps walking, falling or gliding, stays on its vehicle, and no [`orewyn:player/teleport`](events.md) is raised. Use it instead of `ctx.teleport`, which also sets the position and stops a moving player for a moment.

Each angle is a number of degrees that replaces the angle, or `Angle::By` that adds to it. The pitch stays within -90 and 90.

```rust
use orewyn::Uuid;
use orewyn::clients::{Anchor, Angle};
use orewyn::prelude::*;

fn show(ctx: &mut Ctx, player: PlayerHandle, guide: Uuid) -> Result<(), Error> {
    // A quarter turn to the right, and level.
    ctx.turn(player, Angle::By(90.0), 0.0)?;
    // At a point, as `/rotate … facing`.
    ctx.look_at(player, Anchor::Eyes, [0.5, 70.0, 0.5])?;
    // At the eyes of a player or an entity of the same world.
    ctx.look_at_entity(player, Anchor::Eyes, guide, Anchor::Eyes)
}
```

For a point or an entity, the client works out the angles from where it is, so the look is right while the player moves. `ctx.turn_any` turns any other entity ([any entity](#any-entity)).

## View distance

`ctx.set_view_distance(player, chunks)` gives one player a view distance of its own, 2 to 32 chunks, and `ctx.clear_view_distance(player)` takes it back (permission `host:clients/manage`). The client gets the new distance at once: chunks beyond it are unloaded for that player, and new ones are sent.

```rust
# use orewyn::prelude::*;
fn enter_arena(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.set_view_distance(player, 4)
}
# let _ = enter_arena;
```

- The operator's `plugin-limits.view-distance` (16 by default) cuts a longer ask.
- The client's own setting limits it too.
- `ctx.view_distance(player)` reads the one in force (permission `host:clients/read`), as of the end of the last tick.
- It ends when your plugin takes it back or stops, and when the player leaves. Of several plugins, the last one to set it holds.
- On a game instance of a cluster it works as on a standalone instance ([ADR-3738](../../adr/ADR-3738-a-plugin-sets-one-player-s-view-distance.md)).

## Nicknames

`ctx.set_nickname(player, Some("Robert"))` has others see `Robert` in place of the account name: above the head, in the tab list, in death messages and advancement announcements, in the server list and to Query. `None` takes it away, and so do a quit and a stop of the plugin, so keep a nickname that should last in a [database](../database.md) and set it again at the join. It needs `host:players/nickname`.

The player keeps their skin, UUID, team, scores and outlines, and sees their own account name. `ctx.nickname(player)` reads the nickname and `ctx.player_name(player)` the account name. Commands, access lists and logs take the account name. Write the nickname into chat with `format` of `orewyn:player/chat`.

A nickname is 1 to 16 visible ASCII characters and not the name of another player who is online. The call fails otherwise. A nickname that a player types is command text, which [moderation plugins](../events.md) check. [`test/plugins/nick`](../../../test/plugins/nick/src/lib.rs) is a plugin with `/nick`.

## Skins

`ctx.set_skin(player, Some(&skin))` has others see the player with another skin, on the body and in the tab list. `None` gives the player's own skin back, and so do a quit and a stop of the plugin. Set a skin that should last again at the join. It needs `host:players/skin`.

A `Skin` is the signed `textures` property of a Mojang profile. Get it from a [profile lookup](#look-up-profiles), or put its value and signature in the plugin or its settings. The call fails for a value or a signature that is not base64 or is too long. A client shows a default skin when the signature is wrong.

The player keeps their UUID, names, teams and outlines. Their own client still shows their own skin, so tell them that the change worked. `ctx.skin(player)` reads the skin that a plugin gave, and `ctx.client_info(player)?.skin` the one that they joined with.

## Words in chat suggestions

With `host:display/write`, a plugin gives a player words that Tab suggests in the chat, such as emotes, channel names or mentions. Command suggestions do not change.

| Call | Does |
|---|---|
| `ctx.add_chat_words(player, &words)` | Adds the words |
| `ctx.remove_chat_words(player, &words)` | Takes the words away |
| `ctx.set_chat_words(player, &words)` | Replaces all words of this plugin. No words takes them away |

```rust
# use orewyn::prelude::*;
# fn f(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
ctx.add_chat_words(player, &[":wave:", "#trade"])?;
# Ok(())
# }
```

A word is 1 to 64 characters without spaces. A plugin has at most 1024 words at a player. A call over a limit fails with the reason and changes nothing. Each plugin has its own words: removing a word does not remove it for another plugin that added it. The words go when the plugin stops or the player leaves, so add them again when the player joins ([ADR-3734](../../adr/ADR-3734-plugins-add-chat-suggestion-words.md)).

## Hurt tilt and totem animation

Two calls show a player the picture of a hit or of a totem, without either. They need `host:display/write`, and only the named player sees or hears them.

| Call | What the player gets |
|---|---|
| `ctx.show_hurt_tilt(player, direction)` | The screen tilts as for a hit from `direction`: degrees clockwise from where the player looks, so 0 is ahead and 90 the right |
| `ctx.show_totem(player, item)` | The totem animation and its sound with `item`, such as `minecraft:nether_star` |

Health does not change, no [damage event](../events.md) is raised and the inventory stays as it was. The totem call fails for an item that the instance does not know. To keep a player alive with a totem, use [`orewyn:player/death`](../events.md).

## Blocks, items and biomes

With the permission `host:registry/read` (a `world-plugin` or `stateful-world-plugin` crate), a plugin asks what the running version knows, instead of copying lists ([ADR-0371](../../adr/ADR-0371-plugins-read-block-and-item-facts.md)):

| Call | Answer |
|---|---|
| `ctx.block_properties(state)` | `solid`, `full_cube`, `replaceable`, `air`, `liquid`, `requires_tool`, `hardness` (-1 is unbreakable), `light_emission`, `light_opacity`, `map_color` (the base colour on a map, 0 for none), `fluid_map_color` (the base colour where it tops water or lava) |
| `ctx.item_properties(name)` | `max_stack`, `max_damage` (durability, 0 for none), `food` (`nutrition`, `saturation`, `always_eat`), `fuel` (ticks in a furnace, 0 for none), `brewing_fuel` (brews, 0 for none), `brewing_bottle` and `brewing_ingredient` (whether those slots of a brewing stand take it), `jukebox` |
| `ctx.block_tag(tag)`, `ctx.item_tag(tag)` | the members of a tag such as `logs` or `beds`, in vanilla's order: that of the tag files, pack after pack, a nested tag in its place, each once |
| `ctx.block_tagged(block, tag)`, `ctx.item_tagged(item, tag)` | whether one is in it |
| `ctx.registry_tag(registry, tag)`, `ctx.registry_tagged(registry, member, tag)` | the same for a `TagRegistry`: `Block`, `Item`, `Fluid`, `Biome`, `Enchantment` or `EntityType`, such as the biome tag `is_forest` or the enchantment tag `exclusive_set/damage`. Tags hold what the world's data packs add, in the same order |
| `ctx.correct_tool(item, state)` | whether mining with it drops the block (`""` is an empty hand) |
| `ctx.with_property(state, "facing", "north")` | the changed state, or an error when the block has no such property or value |
| `ctx.biome_id(name)`, `ctx.biome_name(biome)` | the biome of a name such as `plains`, and the name of a biome that `ctx.biomes` answered ([ADR-0591](../../adr/ADR-0591-plugins-read-biomes-by-name.md)) |
| `ctx.biome_climate(biome)` | `temperature` (before the height cools it), `frozen`, `precipitation`, `increased_fire_burnout` |

All may be called in decide. No answer changes while the instance runs, so a plugin may keep one.

## Vanilla data

With the permission `host:vanilla-data/read` (a `world-plugin` or `stateful-world-plugin` crate), a plugin reads the files that `cargo xtask extract-data` wrote for the instance: tags, noise settings, structure templates, loot tables and reports ([ADR-0557](../../adr/ADR-0557-plugins-read-the-vanilla-data.md)). A path is relative to `data/vanilla/<version>`, with `/` between names.

| Call | Answer |
|---|---|
| `vanilla_data::list(folder)` | the names in a folder, sorted; a folder ends with `/`; `""` is the top |
| `vanilla_data::size(path)` | the bytes in a file |
| `vanilla_data::read(path)` | the whole file, read in parts |
| `vanilla_data::read_at(path, offset)` | at most 1 MiB from an offset |

The functions need no `ctx`, so a world generator and a job call them too, and decide may. A path that would leave the folder is an error, as is data of another extraction. Each copy of a generator has its own memory, so keep what you need of a file rather than the whole of it.

## Data packs

With the permission `host:data-packs/read` (a `world-plugin` or `stateful-world-plugin` crate), a plugin reads the files of the data packs of the default world, of every kind: functions, predicates, item modifiers, dialogs and what the instance does not read itself ([ADR-0737](../../adr/ADR-0737-plugins-read-pack-files-and-get-function-values.md)). A path starts with `data/`. Only the packs that the instance reads count ([worlds](../worlds.md)), and a `filter` of a pack hides the files of those below it.

| Call | Answer |
|---|---|
| `data_packs::list(folder)` | the names in a folder, sorted; a folder ends with `/`; `""` is the top |
| `data_packs::read(path)` | the file of the pack that wins, or `None` |
| `data_packs::count(path)` | how many packs give the file |
| `data_packs::read_copy(path, copy)` | the file of one pack; `copy` 0 is the lowest. Read every copy of a tag, which adds up |

The functions need no `ctx`, so a world generator and a job call them too, and decide may. A file is at most 16 MiB. A link that leaves its pack is an error.

A plugin also uses what some of these files say ([ADR-0749](../../adr/ADR-0749-plugins-use-predicates-item-modifiers-and-dialogs.md)). Each takes an ID, such as `acme:is_wet`, of a data pack or of vanilla. A predicate, an item modifier and a dialog may also be [written out](#written-out-values):

| Call | Does | Permission |
|---|---|---|
| `ctx.test_predicate(world, id, &context)` | whether the predicate holds | `host:loot/write` |
| `ctx.modify_item(world, id, &item, &context)` | what the item modifier makes of the item, or `None` | `host:loot/write` |
| `ctx.compute_int(world, provider, &context, holder)`, `compute_float` | the value of a [number provider](#number-providers) | `host:loot/write` |
| `ctx.show_named_dialog(player, id)` | shows the dialog | `host:dialogs/write` |

The context is that of `ctx.roll_loot_with`. A condition on a block reads it around `context.at`, if its chunk is loaded. None of these calls changes the world.

#### Written out values

As vanilla's arguments, these take the value itself as SNBT or JSON in place of an ID ([ADR-2859](../../adr/ADR-2859-plugins-write-out-loot-data-and-dialogs.md), [ADR-3167](../../adr/ADR-3167-plugins-write-out-predicates.md)). A text that starts with `{` or `[` is a value, of at most 64 KiB.

| Call | Value |
|---|---|
| `ctx.roll_loot_with`, `roll_loot`, `roll_fishing` | a loot table, such as `{pools:[{rolls:1,entries:[{type:item,name:apple}]}]}` |
| `ctx.test_predicate` | a predicate, such as `{type:location_check,offsetY:-1,predicate:{block:{blocks:stone}}}` |
| `ctx.modify_item` | an item modifier, such as `[{type:set_count,count:3}]` |
| `ctx.show_named_dialog` | a dialog, such as `{type:notice,title:"Hi"}`, which may lead to the dialogs of packs |

A wrong value is an error that names the fault, such as `the dialog: notice: `title` is missing`. A dialog is checked in full before it is sent, so a client never gets one that it cannot read. The `score`, `selector`, `nbt` and `object` text contents are refused.

#### Number providers

A number provider is the number that `/compute` gives. `provider` is the ID of one of vanilla or a data pack, such as `minecraft:cooking/time_coal`, or one that is written out as JSON or SNBT, such as `{type:'minecraft:add',inputs:[1,2]}`. The call fails where vanilla's command fails, such as for a division by 0.

| For | Set in the context |
|---|---|
| the default context | nothing, or `at` |
| a block | `block`, and `at` for conditions on the blocks around it |
| an entity | `mob` with what you know of it, and `holder` with its score holder |

A `score` provider reads the scoreboard.

A `storage` provider reads one number from command storage, such as `{type:'minecraft:storage',storage:'acme:arena',path:'round'}`. It gives its `fallback`, else 0, if the path does not select one number. A change that the plugin asked for is there from the next call of the plugins.

An `environment_attribute` provider gives the value of an [environment attribute](https://minecraft.wiki/w/Environment_attribute) in the world, as a float. No attribute is a whole number, so `compute_int` refuses the provider, as vanilla does.

- Set `at` in the context. Without it, a positional attribute gives its default. `gameplay/sky_light_level` is not positional.
- The biome at `at` counts only if its chunk is loaded.
- A biome that a pack or a plugin adds changes the attribute as its file says.

Dialogs of packs may lead back to each other, such as a menu and a submenu with a "Back" button. The entries of a `dialog_list` are sent with the list, and it may name a tag, also one that a pack adds. A `show_dialog` of a button or a text asks the instance for the next dialog ([ADR-0819](../../adr/ADR-0819-dialogs-of-packs-lead-back-by-a-click.md)). A list that holds itself is refused. One call reads at most 32 dialogs and 1 MiB of files; a file is at most 256 KiB and lists nest 4 deep. The server checks only that a file has a `type` and a `title`: a file that the client cannot read disconnects the player. No button answers the plugin.

To run a function or a function tag, run the command with a tag, such as `ctx.run_command(&source, "function acme:start {n: 1}", tag)`. `#[orewyn::command_ran]` gets what it returns ([running a command](events.md#commands)).

## Add registry entries

A plugin adds enchantments, biomes and the like as JSON files, in the form and at the paths of a data pack. No code adds an entry: the instance reads the files before any plugin runs, and each client gets the entries when it joins ([ADR-2615](../../adr/ADR-2615-plugins-add-registry-entries-as-data.md)). The registries are `banner_pattern`, `damage_type`, `enchantment`, `instrument`, `jukebox_song`, `painting_variant`, `trim_material`, `trim_pattern` and `worldgen/biome`.

This gives the plugin `acme:arena` the enchantment `acme:zap`.

1. Ask for the permission in `orewyn.toml`:

   ```toml
   [plugin.permissions]
   request = ["host:registry/write"]
   ```

2. Write the entry to `data/acme/enchantment/zap.json`, beside `Cargo.toml`. An entry is in the namespace of the plugin's ID, here `acme`.

   ```json
   {
     "description": {"text": "Zap"},
     "supported_items": "#minecraft:swords",
     "weight": 1,
     "max_level": 3,
     "min_cost": {"base": 1, "per_level_above_first": 8},
     "max_cost": {"base": 20, "per_level_above_first": 8},
     "anvil_cost": 2,
     "slots": ["mainhand"],
     "effects": {
       "minecraft:damage": [{"effect": {"type": "minecraft:add", "value": 2.0}}]
     }
   }
   ```

3. To offer it at the enchanting table, add it to vanilla's tag in `data/minecraft/tags/enchantment/in_enchanting_table.json`. A tag file adds to a tag and cannot replace one.

   ```json
   {"values": ["acme:zap"]}
   ```

4. Build with `cargo orewyn build`. It puts the `data` folder into the package and refuses a file that an instance would refuse. It checks against the vanilla data of the Orewyn checkout, or of `OREWYN_DATA_DIR`.
5. Restart the instance with the package and approve the permission. This command gives a sword with the enchantment, from the console or from the plugin with `ctx.run_command`:

   ```text
   give Ann minecraft:diamond_sword[enchantments={"acme:zap":1}]
   ```

A plugin with a wrong file does not load, and the log names the file and the reason. Two plugins that add the same entry stop the start. A data pack with an entry of the same ID wins over the plugin's.

An added enchantment or damage type [counts in a fight](../worlds.md#added-entries-in-a-fight) as one of vanilla's with the same data does.

The entries hold until the instance stops, also when you turn the plugin off. A reload of new code with the same files works; a reload that changes an entry or a tag is refused, and needs a restart. The section of the files is at most 1 MiB and 1024 files.

A native plugin returns the same files from `NativePlugin::data`.

### Switch and reload packs

With the permission `host:data-packs/manage` (a `world-plugin` or `stateful-world-plugin` crate), a plugin does what vanilla's `/datapack` and `/reload` do ([ADR-2267](../../adr/ADR-2267-plugins-reload-the-data-packs.md)):

| Call | Does |
|---|---|
| `data_packs::packs()` | every pack of the folder with its ID, such as `file/acme`, and whether it is on; those that are on come first, the lowest first |
| `ctx.reload_data_packs(None)` | reads the packs again |
| `ctx.reload_data_packs(Some(&ids))` | switches on exactly these packs, the lowest first, and reads again; `level.dat` keeps the choice |

A reload reads beside the ticks, and the new content holds from the end of one tick, for players who are online too. It reads tags, recipes, loot tables, predicates, item modifiers, advancements and functions, and runs `minecraft:load` again. The edits that plugins made to recipes, loot tables and advancements stay on top. A recipe or an advancement of a plugin that names a tag that is gone is left out until the tag is back.

The answer arrives in a later tick at `#[orewyn::data_packs_reloaded]`, at the plugin that asked. An error says why, and the old content stays. One reload runs at a time.

```rust
# use orewyn::prelude::*;
use orewyn::data_packs;

fn switch_off(ctx: &mut Ctx, id: &str) -> Result<(), Error> {
    let all = data_packs::packs()?;
    let kept = all.iter().filter(|p| p.enabled && p.id != id);
    let ids: Vec<&str> = kept.map(|p| p.id.as_str()).collect();
    ctx.reload_data_packs(Some(&ids))?;
    Ok(())
}
# let _ = switch_off;
```

The built-in block behaviour, physics and mob spawning read the new tags too, ([ADR-2766](../../adr/ADR-2766-a-reload-replaces-the-providers-that-read-tags.md)). A replay does not read the packs again.

## Saved structures

With the permission `host:structures/read` (a `world-plugin` or `stateful-world-plugin` crate), a plugin reads the structures that structure blocks saved ([ADR-0766](../adr/ADR-0766-plugins-read-the-saved-structures.md)). `structures::saved("acme:house")` is the bytes of the structure file, or `None` if no block saved that ID. A save by redstone counts too, though it writes no file. Read the bytes with `structure_file::Structure::read` and [place them](#large-builds-and-structure-files) with `ctx.place`.

The function needs no `ctx`, so a world generator and a job call it too, and decide may. It does not read the structures of data packs or of vanilla: those are files of [data packs](#data-packs) and of [the vanilla data](#vanilla-data).

## Settings

With `host:settings/read`, `ctx.setting("max-speed")` is a value of the plugin's `config.toml`, `config.json`, `config.yml` or `config.yaml` as text ([plugin folders](../plugins.md#plugin-folders)). `ctx.config_tree("config.toml")` gives the whole file with its tables and lists, and `ctx.config_tree("kits/pvp.json")` does the same for a JSON file, or a `.yml` or `.yaml` one; `node.get("kits.pvp.items.0")` picks a value and `node.line` is its line. Ship the defaults, comments included, in `[plugin.files]`: the instance writes a file that is not there and never one that is.

With `host:settings/write`, `ctx.add_setting(file, key, value, comment)` adds a key that the admin's file lacks, to a TOML, JSON or YAML file. The value is TOML text for each format. It returns `false` when the key is set. Name `config.toml`: the key goes to whichever settings file the admin has. The comment goes above the key; JSON has no comments, so it is left out there. The key is there from the next tick, when `settings_changed` runs. The call fails and changes nothing when the key needs a YAML table written as `{...}`, or when the key or a table of it is `null` or has no value, so decide whether such a file should stop your plugin ([ADR-2817](../../adr/ADR-2817-plugins-add-keys-to-json-and-yaml.md)).

A change on disk runs `#[orewyn::settings_changed]`, and every read then gives the new values.

```rust
use orewyn::prelude::*;
use orewyn::settings::SettingsChanged;

fn start(ctx: &mut Ctx) -> Result<(), Error> {
    ctx.add_setting("config.toml", "arena.size", "8", "Players in an arena.")?;
    Ok(())
}

fn changed(ctx: &mut Ctx, changed: &SettingsChanged) {
    if let Ok(tree) = ctx.config_tree("config.toml") {
        let size = tree.get("arena.size").and_then(|n| n.as_integer());
        let _ = (size, &changed.files);
    }
}
# let _ = (start, changed);
```

A package imports what all its plugins use, so each plugin of a package asks for the permissions of the others.

## The default world

With `host:worlds/read` (a `world-plugin` or `stateful-world-plugin` crate), `ctx.default_world()` is the ID of the world that the config sets as [`[worlds] default`](../../reference/config.md). `ctx.world(&id)` gives its handle. A plugin needs no setting of its own that repeats the name.

```rust
# use orewyn::prelude::*;
# fn f(ctx: &Ctx) -> Result<(), Error> {
let lobby = ctx.world(&ctx.default_world()?)?;
# let _ = lobby;
# Ok(())
# }
```

## World time

With `host:worlds/read` (a `world-plugin` or `stateful-world-plugin` crate), `ctx.world_time(world)` is the time of day of a world in ticks, counted over all days: 0 is sunrise and one day is 24000.

The weather, difficulty, game rules and border are read the same way, and `host:worlds/manage` sets them ([settings of a world](../worlds.md#settings-of-a-world)).

## Read a column

`ctx.query("players")` returns the rows of the query for this call. `column::<T>(name)` is a typed slice over one component; `T` is a type that implements `Row` (`u32`, `i64`, `f32`, ... and arrays of them).

```rust
use orewyn::prelude::*;

fn total(ctx: &Ctx) -> u32 {
    ctx.query("players")
        .map_or(0, |q| q.column::<u32>("example:motd/seen").iter().sum())
}
# let _ = total;
```

Rows come in entity-ID order, and the columns of one query line up: row `i` of every column is the same entity. `q.players()` gives the player handle of each row.

## Write a column

`ctx.write("players", "example:motd/seen", &values)` queues one write of the whole column. It must have the query's row count and the component must be in the query's `write` list; a mismatch is an error, not a partial write.

## Cost

Reading a column is a slice over memory the host copied in: no per-row call. The benchmark in the [milestone report](../../milestones/rust-sdk.md) shows the cost at 1, 100 and 10,000 rows. Prefer one query for many rows over many calls.

## Get an answer later

Some calls do not wait. Each of them returns a `Ticket`, and an `Answer<T>` arrives in a later tick at its own handler. The answer holds the `ticket` of the call and a `result: Result<T, Error>`. Keep what each ticket asked. No two calls of a copy give the same ticket, so one map can hold them all. `ctx.resolve` is the same, but `#[orewyn::resolved]` gets a `Resolved`, which holds the `Answer` in `answer`.

## Sense what is near

`ctx.sense(world, &queries)` asks what many mobs see, as vanilla's sensors of living entities and players do (permission `host:sensors/read`). A query is `SenseQuery::new(id, number)` for an entity that the plugin spawned, with `follow_range` and `attack_target` to set. The answers arrive in the next tick at `#[orewyn::sensed]`, one for each query. `senses` is `None` when there is no such mob. Its `players` and `entities` are sorted from the nearest, and `visible` and `attackable` say what the mob sees and may attack; `nearest_attackable_player()` picks the usual target. Vanilla's sensors run every 20 ticks, so spread the mobs over ticks: a plugin asks about at most 4,096 a tick, and a call past that fails with an error that `orewyn::sensors::is_busy` knows ([ADR-0397](../../adr/ADR-0397-sensors-answer-many-mobs-in-one-call.md)).

```rust
use orewyn::prelude::*;
use orewyn::sensors::{SenseAnswer, SenseQuery};

fn look(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.sense(world, &[SenseQuery::new(1, 7)])?;
    Ok(())
}
```

## Hear vibrations

`ctx.set_listeners(world, &listeners)` puts ears in a world, as vanilla's sculk sensor, shrieker, warden and allay have them (permission `host:vibrations/read`, [ADR-0694](../../adr/ADR-0694-a-kernel-service-for-vibrations.md)). `Listener::block(id, position)` hears from a block's centre, 8 blocks far; `Listener::mob(id, number)` hears from the head of an entity that the plugin spawned, 16 blocks far. Set `range` to 1 to 32. A plugin has at most 4,096 listeners; a number in use replaces that listener, and `ctx.remove_listeners(&ids)` takes them away. What they hear arrives at `#[orewyn::heard]`, one tick later for each block of distance, while clients see the particle fly. Each `Heard` has the listener, the `Vibration` with vanilla's `frequency()`, where it was made, how far that is and who caused it.

```rust
use orewyn::prelude::*;
use orewyn::vibrations::{Heard, Listener, Vibration};

fn listen(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.set_listeners(world, &[Listener::block(1, BlockPos::new(0, 64, 0))])
}

fn heard(heard: &[Heard]) -> usize {
    let placed = |h: &&Heard| h.vibration == Vibration::BlockPlace;
    heard.iter().filter(placed).count()
}
```

| Vibration | Frequency | Made by |
|---|---|---|
| `Step` | 1 | A player or a mob that physics moves, walking on the ground |
| `HitGround` | 2 | The same, landing |
| `ProjectileLand` | 2 | A projectile that hits something |
| `ProjectileShoot` | 3 | A projectile that a player throws or shoots |
| `ElytraGlide` | 4 | A player who glides with an elytra, every 10 ticks |
| `ContainerOpen` | 10 | A player who opens a chest, barrel, shulker box or ender chest |
| `BlockDestroy` | 12 | A block that a player breaks |
| `BlockPlace` | 13 | A block that a player places |

Whoever sneaks makes no `Step`, `HitGround` or `ProjectileShoot`, and a spectator makes nothing. A player who sneaks where one of these would have reached a listener earns the advancements of `avoid_vibration`. Vanilla's sculk sensors and warden count for that, and its shrieker and allay do not, so make theirs with `.unavoidable()`. A block of the tag `dampens_vibrations` (wool and carpets) under the walker, placed, broken or hit keeps it quiet, and one of `occludes_vibration_signals` (wool) between stops it. While a vibration travels to a listener, it hears no other. Listeners stay through a trap and a reload that replaces the code, go with their world, and are set again after a restart.

## Find paths

`ctx.find_paths(world, &queries)` asks for the paths of many mobs at once, with vanilla's node costs for walking, swimming, flying and climbing (permission `host:paths/find`). The call returns a ticket; the answers arrive in later ticks at `#[orewyn::pathed]`, one call possibly in several parts, so match them by the number of each query. A path may stop short of its target (`reached`). For a mob that walks on lava, such as a strider, set `can_walk_on_lava` on its query ([striders](mob-providers.md#striders)). A plugin has at most 1,024 queries waiting: a call that would pass it takes none and fails with an error that `orewyn::paths::is_busy` knows, so ask again later. A world visits at most 5,000 nodes a tick for all plugins ([ADR-0272](../../adr/ADR-0272-plugins-ask-for-paths.md)).

```rust
use orewyn::paths::{PathAnswer, PathMode, PathQuery};
use orewyn::prelude::*;

fn chase(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let zombie = PathQuery::new(1, PathMode::Walk, [0.5, 64.0, 0.5], 0.6, 1.95, [8, 64, 0]);
    ctx.find_paths(world, &[zombie])?;
    Ok(())
}

fn found(ctx: &mut Ctx, reply: &Answer<Vec<PathAnswer>>) {
    for answer in reply.result.iter().flatten() {
        if let Some(path) = &answer.path {
            ctx.info(format!("mob {}: {} blocks", answer.id, path.nodes.len()));
        }
    }
}
# let _ = (chase, found);
```

## Run game tests

A plugin runs the game tests of data packs, as `/test` does (permission `host:tests/run`). A test runs at a test instance block, at a position that the plugin chooses. `ctx.run_test(world, at, "acme:doors", tag)` places the block and the structure and runs it. `ctx.rerun_test` runs the block that is there, with its settings. `reset_test` places the structure anew, `clear_test` takes block and structure away, and `stop_tests` stops the tests of every world. One test runs at a time, so a run stops the one before it. The changes are made at the end of the tick, at most 64 for each plugin ([ADR-0822](../../adr/ADR-0822-plugins-run-the-tests-of-data-packs.md)).

With a `tag` other than 0, the result arrives in a later tick at `#[orewyn::test_ended]`: passed, failed with vanilla's words, stopped, or not run with the reason.

A command answers at once, so ask `ctx.check_test(world, at, "acme:doors")` first: its error is why the run would not start. A [test environment](../worlds.md#data-packs) function cannot run, reset, clear or stop tests, and `ctx.in_test_environment()` says whether such a function runs the command ([ADR-3186](../../adr/ADR-3186-calls-for-the-command-ports.md)).

```rust
use orewyn::game_tests::{Ended, Outcome};
use orewyn::prelude::*;

fn start(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.run_test(world, [0, 64, 0], "acme:doors", 1)
}

fn ended(ctx: &mut Ctx, ended: &Ended) {
    match &ended.outcome {
        Outcome::Passed => ctx.info(format!("{} passed", ended.test)),
        Outcome::Failed(why) | Outcome::NotRun(why) => ctx.warn(why.as_str()),
        Outcome::Stopped => ctx.info("stopped"),
    }
}
```

## Find structures

`ctx.locate_structure(world, structure, position, radius)` is what `/locate structure` does (permission `host:structures/read`). The search runs beside the tick, so the call returns a ticket and the answer arrives later at `#[orewyn::located]`. The radius counts placement cells, at most 100; a plugin has at most 4 searches open. It reads no chunk and loads none. The world's generator must have structures, such as `fallow:world-gen` ([ADR-0200](../../adr/ADR-0200-structure-searches-run-beside-the-tick.md)).

```rust
use orewyn::prelude::*;

fn search(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.locate_structure(world, "minecraft:village_plains", [0, 64, 0], 100)?;
    Ok(())
}

fn found(ctx: &mut Ctx, answer: &Answer<Option<BlockPos>>) {
    match &answer.result {
        Ok(Some(BlockPos { x, z, .. })) => ctx.info(format!("nearest at {x} {z}")),
        Ok(None) => ctx.info("none within the radius"),
        Err(why) => ctx.warn(why.message()),
    }
}
```

## Find biomes and points of interest

`ctx.locate_biome(world, biome, position)` is what `/locate biome` does, and `ctx.locate_point(world, kind, position)` is what `/locate poi` does (permission `host:blocks/read`). Each takes an ID or a tag with `#`. Each returns a ticket, and the answer arrives later at `#[orewyn::located_nearest]` with the ID and the position. The two count towards the 4 open searches of a plugin, with `locate_structure` ([ADR-0814](../../adr/ADR-0814-plugins-find-biomes-and-points-of-interest.md)).

- A biome search asks the world's generator. It reads no chunk, so the world needs a generator that can be searched.
- A point search looks at most 256 blocks away, in loaded and stored chunks. The type of a bell is `minecraft:meeting`. `ctx.find_points` gives every point of at most 128 blocks.

```rust
use orewyn::blocks::Nearest;
use orewyn::prelude::*;

fn search(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.locate_biome(world, "#minecraft:is_forest", [0, 64, 0])?;
    ctx.locate_point(world, "minecraft:meeting", [0, 64, 0])?;
    Ok(())
}

fn found(ctx: &mut Ctx, answer: &Answer<Option<Nearest>>) {
    match &answer.result {
        Ok(Some(Nearest { id, at })) => ctx.info(format!("{id} at {} {} {}", at.x, at.y, at.z)),
        Ok(None) => ctx.info("none in reach"),
        Err(why) => ctx.warn(why.message()),
    }
}
```

## Render pictures

`ctx.render_image(world, &view)` draws a PNG of a world (permission `host:images/render`). The picture is drawn beside the tick, so the call returns a ticket and the file arrives later at `#[orewyn::rendered]`. A view is a camera: `View::perspective(position, fov)` or `View::orthographic(position, height_in_blocks)`, then `looking(yaw, pitch)`, `size(width, height)` (at most 1024 a side), `distance(blocks)` (at most 256) and `cut_above(y)`, which draws nothing above `y` and so shows the inside of a building. A plugin has at most 2 renders open. The picture shows the loaded chunks only; the rest is sky. Each block is a cube of one colour: there are no textures, block shapes, light or entities ([ADR-0234](../../adr/ADR-0234-plugins-render-pictures-beside-the-tick.md)).

```rust
use orewyn::images::View;
use orewyn::prelude::*;

fn map(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    // Straight down on 128 by 128 blocks, without what is above y 70.
    let view = View::orthographic([0.0, 200.0, 0.0], 128.0)
        .looking(180.0, 90.0)
        .size(512, 512)
        .cut_above(70);
    ctx.render_image(world, &view)?;
    Ok(())
}

fn drawn(ctx: &mut Ctx, picture: &Answer<Vec<u8>>) {
    match &picture.result {
        Ok(png) => ctx.info(format!("a picture of {} bytes", png.len())),
        Err(why) => ctx.warn(why.message()),
    }
}
```

To show the picture on a web page, keep the bytes and serve them with `host:http/serve`.

## Run long work beside the tick

A call of a plugin holds the tick and traps after some milliseconds. `ctx.start_job(&input)` (permission `host:jobs/run`) hands a long calculation to the job pool instead and returns a ticket. The `#[orewyn::job]` method gets the input and returns the result, and the result arrives in a later tick at `#[orewyn::job_done]`.

The job runs in a fresh copy of the plugin, on a thread of its own: the fields hold their defaults, `#[orewyn::start]` has not run, and every host call except the log and the [telemetry](telemetry.md) traps. The instance log gets the lines that the job writes with `ctx.info`, `ctx.warn` and the other log methods. So the input holds everything that the job needs, such as a list of block positions that the plugin read before it started the job. Input and result are bytes, at most 1 MiB each.

A job may use as much memory as one copy of the plugin, and runs for at most `plugin-limits.job-deadline-ms` (10 seconds). Over either, or when it traps, the result is an error. It also counts as a trap of the plugin: it fails a [test](testing.md#a-trapping-plugin), and three in a minute [pause the plugin](../../adr/ADR-0663-a-plugin-that-keeps-trapping-is-paused.md). A plugin has at most 4 jobs open, and the instance runs 2 at a time. A replay runs no job: the recording holds each result and the tick it arrived in ([ADR-0355](../../adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)).

```rust
use orewyn::prelude::*;

fn plan(ctx: &mut Ctx, size: u32) -> Result<(), Error> {
    ctx.start_job(&size.to_le_bytes())?;
    Ok(())
}

// In `#[orewyn::handlers]`, marked `#[orewyn::job]`: no host calls here.
fn maze(_ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error> {
    Ok(input.to_vec())
}

// Marked `#[orewyn::job_done]`.
fn planned(ctx: &mut Ctx, done: &Answer<Vec<u8>>) {
    match &done.result {
        Ok(maze) => ctx.info(format!("a maze of {} bytes", maze.len())),
        Err(why) => ctx.warn(why.message()),
    }
}
```

## Operators, bans and the whitelist

`ctx.operators`, `banned_players`, `banned_addresses`, `whitelist` and `whitelist_on` read the access lists (permission `host:access/read`). `ctx.add_operator`, `remove_operator`, `add_ban`, `remove_ban`, `add_address_ban`, `remove_address_ban`, `add_to_whitelist`, `remove_from_whitelist`, `set_whitelist` and `reload_whitelist` change them (permission `host:access/write`). Neither permission includes the other, and no other permission includes one of them.

A change does what the built-in command does: it writes the vanilla file, disconnects whom it must, reaches the other instances of a cluster and tells the clients of the management protocol. It applies after the calls of the tick. The log says which plugin changed which list.

A player who is away is found as the commands find them: `ctx.find_listed_player(name)` reads the lists, or in offline mode makes the UUID from the name. When it gives `None`, ask [`ctx.look_up_profile`](#look-up-profiles), which reads the user cache and then the profile service. `ctx.player_address(name)` gives the address that a player who is online connected from.

## Permissions of players

A permission plugin decides which [named permissions](events.md#commands) each player has (permission `host:permissions/write`):

```rust
use orewyn::permissions::Permissions;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Guests;

#[orewyn::handlers]
impl Guests {
    #[orewyn::on_world("orewyn:world/permissions-wanted")]
    fn guest(&mut self, ctx: &mut Ctx, event: &WorldEvent) -> Result<(), Error> {
        let mut permissions = Permissions::new();
        permissions.allow("acme:command.warp").deny("fallow:command.*");
        ctx.set_permissions(event.player, &permissions)
    }
}
```

The manifest needs `[plugin.events."orewyn:world/permissions-wanted"]` with the permission, or it does not load.

- `set_permissions` replaces all that your plugin said about the player. It applies after the calls of the tick, and lasts until the player leaves.
- A player who joins runs no command until your plugin has called it for them, also with nothing to say. Until then `orewyn:world/permissions-wanted` comes again, after 1 second and then twice as long each time. See [permission plugins](../plugins.md#permission-plugins).
- A name that ends in `*` after a `:` or a `.` covers every permission that starts so, and `*` covers all.
- `allow_matching` and `deny_matching` take a [regular expression](#allow-and-deny-by-expression).
- A name decides before an expression, and an expression before a `*`. Of two `*`, the one that holds the most of the name decides. A denial wins between two of a kind. This counts over all plugins, and their order never does.
- A name need not be declared, so the order in which plugins load does not matter.
- `ctx.has_permission` gives every plugin the result. Where no plugin says anything, the operator level decides.
- Do not check `ctx.operator_level` in your own plugin. Declare a named permission with that level, so that a permission plugin can decide.

`ctx.declared_permissions()` lists every permission that there is (permission `host:permissions/read`), so a permission plugin can show and check names. Each has its name, its `level` after `[commands.permissions]` (`None` when no operator level has it), its description and the ID of the plugin that declares it. The list holds the [declared names](events.md#commands), the permissions of commands, and those of Orewyn, which have no plugin. A [family](#many-permissions-from-one-expression) is one entry, with its expression as the name and `pattern` set.

### Allow and deny by expression

```rust
use orewyn::permissions::Permissions;
use orewyn::prelude::*;

/// Five homes, and no command that removes a player.
fn member(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let mut permissions = Permissions::new();
    permissions
        .allow_matching(r"acme:home\.[1-5]")
        .deny_matching(r".*:command\.(ban|kick)");
    ctx.set_permissions(player, &permissions)
}
```

- An expression matches a whole name. `acme:home\.[1-5]` matches `acme:home.3`, not `acme:home.30`.
- It needs no namespace, so it can cover the permissions of every plugin.
- It is at most 256 bytes of visible ASCII and 64 KiB compiled. There is no backtracking, so no look-around and no back-references. `\d` and `.` are ASCII.
- Your plugin has at most 64 for one player, allowed and denied together.
- `set_permissions` returns an error for a wrong expression or one over a limit, with the reason. What you set before stays.
- Players who share an expression share one compiled copy.

### Many permissions from one expression

A manifest registers a family of permissions once, with a regular expression in a table of its own. Each entry takes what a `[plugin.named-permissions]` entry takes: a level, `false`, or a table with `level` and `description`:

```toml
[plugin.named-permission-patterns]
'acme:deathban\.\d+[smhd]' = { description = "How long a ban lasts" }
'acme:home\.(1[dh]|12h)' = 2
```

Each name that an expression matches whole is a registered permission: `acme:deathban.90m` is one and `acme:deathban.90x` is not. A permission plugin allows or denies each by name or with `acme:deathban.*`, and `[commands.permissions]` gives a level to one name or, with the expression as the key, to the family. A command may name one with `permission = "acme:home.1d"`.

- The expression starts with fixed text in your namespace that ends in `:` or `.`, such as `acme:deathban.`.
- It is at most 256 bytes and 64 KiB compiled, and a name at most 256 bytes. There is no backtracking, so no look-around and no back-references. `\d` and `.` are ASCII.
- Two expressions whose fixed texts overlap are refused, and so is an expression that matches a name of another plugin.

`ctx.permission_values(player, expression)` says what a player has of a family (permission `host:permissions/read`), so you never try each value. A value is the name without the fixed text:

```rust
use orewyn::prelude::*;

/// Whether the player is banned for 90 minutes or may be for any time.
fn may_ban_for_90m(ctx: &mut Ctx, player: PlayerHandle) -> Result<bool, Error> {
    let bans = ctx.permission_values(player, r"acme:deathban\.\d+[smhd]")?;
    let named = |list: &[String]| list.iter().any(|value| value == "90m");
    Ok(named(&bans.allowed) || (bans.all && !named(&bans.denied)))
}
```

`all` says that the player has every value that no list and no expression covers, as with `acme:deathban.*`. The lists hold the values that permission plugins and `[commands.permissions]` name. One that ends in `*` covers those that start so.

The values that an expression covers cannot be listed. `allowed_matching` and `denied_matching` hold the expressions of permission plugins that can match a name of the family. For a value that no list names, match its whole name against them yourself: a denial wins, and they go before a value with `*`.

## Look up profiles

`ctx.look_up_profile(name)` and `ctx.look_up_profile_by_id(uuid)` ask for the UUID, name and signed skin of a player, online or not (permission `host:profiles/read`). The call returns a ticket, and the answer arrives later at `#[orewyn::profiled]`: an `Answer<Option<Profile>>`. It holds `None` when no player has the name or the UUID, and an error when the profile service did not answer. The instance keeps a profile for ten minutes, so a repeat asks nobody, and a plugin has at most 8 lookups open. The lookup asks Mojang also in offline mode ([ADR-0375](../../adr/ADR-0375-plugins-look-up-profiles.md)).

```rust
use orewyn::prelude::*;
use orewyn::profiles::Profile;

fn ask(ctx: &mut Ctx) -> Result<(), Error> {
    ctx.look_up_profile("Notch")?;
    Ok(())
}

fn found(ctx: &mut Ctx, world: WorldHandle, reply: &Answer<Option<Profile>>) -> Result<(), Error> {
    let Ok(Some(player)) = &reply.result else {
        return Ok(());
    };
    let mut guide = Npc::new(&player.name, Vec3::new(0.5, 64.0, 0.5));
    guide.skin = player.skin.clone();
    ctx.spawn_npc(world, 1, &guide)
}
```

A player who is online needs no lookup for the skin: `ctx.client_info(player)?.skin` is the one they joined with (permission `host:clients/read`), and `None` in offline mode.

## Show other plugins' values

A placeholder is a named text for a player, such as `acme:economy/balance`. The plugin that owns it sets it when it changes (`host:placeholders/write`), under its own ID:

```rust,ignore
// test/plugins/placeholders-provider/src/lib.rs
ctx.set_placeholder(player, "balance", amount)?;
```

Any plugin with `host:placeholders/read` fills it into a text, with a fallback for a value that nobody set:

```rust,ignore
// test/plugins/placeholders/src/lib.rs
const LINE: &str = "Coins: {test:economy/balance|0} Rank: {test:missing/rank|none}";
let line = ctx.fill_placeholders(player, LINE);
```

`ctx.placeholders(player, &[key, ...])` gives the values themselves, at most 64 in one call. A read never calls the owner, so a slow or trapping plugin does not break your text, and it may run in decide. A change shows from the next tick. A value is one line of at most 256 bytes, and a plugin has at most 64 names for one player. It stays until the player leaves or its plugin is disabled or reloaded, so set it again at join and after a reload. The filled text is plain: a value comes from another plugin, so do not parse it as MiniMessage. To put a value into a markup text, use the `<placeholder:key:fallback>` tag of [Cooper](https://github.com/orewyn/cooper/blob/main/docs/guides/cooper.md#values-of-other-plugins): the value cannot add a tag.

## The scoreboard

The instance has one scoreboard that every player, every selector and every plugin share. Change it with `host:scoreboard/write`, read it with `host:scoreboard/read`:

```rust,ignore
// test/plugins/scoreboard/src/lib.rs
ctx.set_objective("kills", &Objective::new("Kills"))?;
ctx.add_score("Ann", "kills", 2)?;
ctx.set_score_display(&DisplaySlot::Sidebar, "kills")?;
```

A holder is a player's name or the UUID of an entity. `@a[scores={kills=2..}]` finds the players. As in vanilla, the scores and the team membership of an entity that is no player end when it dies or is removed; an unload keeps them. A change applies after this tick's calls, so a read in the same call does not see it. One that cannot apply, such as for an objective that is not there, is logged and dropped.

A trigger (`Objective::new(title).trigger()`) is used once for each time `set_trigger` enables it: `take_trigger_set` and `take_trigger_add` change the score and disable it. To give players vanilla's `/trigger`, write a command that calls them.

An objective has a criterion, and can have a number format and display auto-update. A score can have a display name and a number format of its own, which wins over the objective's:

```rust,ignore
// test/plugins/scoreboard/src/lib.rs
ctx.set_objective_criterion("kills", "playerKillCount")?;
ctx.set_objective_format("kills", Some(&NumberFormat::Blank))?;
ctx.set_objective_auto_update("kills", true)?;
ctx.set_score_name("Ann", "kills", Some(&Text::from("Queen Ann")))?;
let fixed = NumberFormat::Fixed(Text::from("many").color("gold"));
ctx.set_score_format("Ann", "kills", Some(&fixed))?;
```

Players see the formats and names, and the saved scoreboard keeps them. `ctx.objective` and `ctx.score_looks` read them. The instance counts no criterion: a plugin adds to the scores of a `deathCount` objective when a player dies. It also sets no name for display auto-update: the plugin that changes such a score sets its display name. `set_objective` keeps the number format, the auto-update and the criterion, except that `.trigger()` sets the criterion to `trigger`.

`ctx.sidebar`, `ctx.below_name` and `ctx.list_scores` show one player something of their own, which takes the place of the shared objective until you clear it. The scoreboard holds at most 256 objectives and 65536 scores, and it is saved in `data/minecraft/scoreboard.dat` of the default world, as vanilla's is. A restart keeps it, so add a score only when the event happens, not at each start. A read-only default world keeps no change, and one without a folder keeps nothing.

### Teams

The instance has teams that every player and every selector share, in the same contracts:

```rust,ignore
// test/plugins/scoreboard/src/lib.rs
let red = Team::new().prefix("[Red] ").color("red").no_friendly_fire();
ctx.set_instance_team("red", &red)?;
ctx.add_team_member("red", "Ann")?;
ctx.send_team_message("red", "red only")
```

`ctx.instance_teams()` lists the teams with their title, prefix and suffix as `Text`, colours and styles included. `set_instance_team` replaces the whole team, so to change one option, write the team that you read back with `TeamInfo::team`:

```rust,ignore
// test/plugins/scoreboard/src/lib.rs
for info in ctx.instance_teams()? {
    ctx.set_instance_team(&info.name, &info.team().no_friendly_fire())?;
}
```

A member is a player's name or the UUID of an entity, and is in one team. `@a[team=red]` finds the members, `team=!red` the others and `team=` those in no team. Players see the prefix, suffix and colour on names, the name tag and collision rules, and the sidebar of their team's colour. Without friendly fire, members cannot hurt each other: a blow does nothing and arrows fly past. Effects of splash potions still reach them, as in vanilla. `death_messages` sets who reads that a member died, as vanilla's `deathMessageVisibility`: `Who::OwnTeam` tells the other members alone, `Who::OtherTeams` everyone outside the team, and `Who::Nobody` no one. The player that died reads it in the chat with `Who::Everyone` alone, and always on its death screen. The messages for the owner of a tamed mob do not change. `send_team_message` tells the members who are online on this instance, and needs `host:players/state` and `host:display/write` too.

`ctx.team` shows one player a team of its own. For that player, it takes the place of the instance's team for the names that it lists. The instance holds at most 256 teams and 65536 members. It saves them with the scoreboard, in the same file and in vanilla's form, so the teams of a vanilla world are there at the start. Set a team again at each start as you like: that keeps its members.

## Locator waypoints

A plugin lists the waypoints of the locator bar and changes how a player's waypoint is drawn. To read needs `host:players/state`, to change needs `host:players/change`.

```rust
use orewyn::prelude::*;

fn paint(ctx: &mut Ctx) -> Result<(), Error> {
    for (player, waypoint) in ctx.waypoints()? {
        ctx.set_waypoint(player, Some(0xff_5555), &waypoint.style)?;
    }
    Ok(())
}
```

- A player is the only thing with a waypoint. `ctx.waypoints()` gives those on the bar, of every world. `ctx.waypoint(player)` gives one player's, also when `transmits` is false: the player crouches, or wears a head or a carved pumpkin.
- `ctx.set_waypoint(player, color, style)` replaces both. `color` is `0xRRGGBB`, or `None` for the colour that the client picks. `style` is a key in the client's waypoint style assets, such as `minecraft:default` or `bowtie`, of at most 256 bytes.
- The change is shown from the next tick and is kept with the player's data, as `/waypoint modify` keeps it. A read in the same call still gives the old waypoint.

## Post effects

A plugin sets the shaders that change what a player sees, as `/posteffect` does. To read needs `host:players/state`, to change needs `host:players/change`.

- `ctx.add_post_effect` puts an effect after those on the screen. One that is on it stays where it is. `ctx.remove_post_effect` takes one away and `ctx.clear_post_effects` all of them.
- An effect is a `namespace:path` of at most 256 bytes, and a screen holds at most 1024. The client draws the effects that its resource packs have.
- The client gets the list after each change, and after each join, respawn and world change. The effects are kept with the player's data as vanilla's `post_effects`, so they stay over a death and a restart.
- A change applies after the plugin calls of the tick. A read in the same call still gives the old list.

## Item cooldowns

A plugin stops a player from using an item for some ticks. To read needs `host:players/state`, to change needs `host:players/change`.

```rust
use orewyn::prelude::*;

fn dash(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    if ctx.cooldown(player, "minecraft:feather")? == 0 {
        ctx.set_velocity(player, [0.0, 1.0, 0.0])?;
        ctx.set_cooldown(player, "minecraft:feather", 100)?;
    }
    Ok(())
}
```

- `ctx.set_cooldown(player, group, ticks)` sets the cooldown of a group, and 0 ends it. `ctx.cooldown(player, group)` gives the ticks left, or 0. A read in the same call still gives the old value.
- The group of an item is its ID, such as `minecraft:ender_pearl`. An item with a `use_cooldown` component that names a `cooldown_group` is in that group instead, so items of different kinds can share one. A group is a `namespace:path` of at most 256 bytes, and a player holds at most 1024.
- The client draws the cooldown over the items of the group. While it runs, a use in the air or on a block does nothing and a shield does not go up. The clicked block still answers: a chest opens. Attacks and clicks on entities are not held back.
- `orewyn:player/use-item` is still raised for such a use. A plugin that acts on it asks for the cooldown first.
- The core's own cooldowns are in the same groups: ender pearls, wind charges, goat horns and a shield that an axe disabled. A plugin reads and ends them too.
- A cooldown ends when the player respawns or quits.

## Serve HTTP

With the permission `host:http/serve`, a `#[orewyn::http]` method gets each request for `/<namespace>/<name>/...` as `&orewyn::http::Incoming` (`id`, and `request` with `method`, `path`, `query`, `headers`, `body` and `header(name)`). Answer with `ctx.respond(incoming.id, &Response::new(200).body("text/plain", "hello"))`. The admin turns the listener on ([guide](../plugins.md#serve-http)).

You may keep the `id` and answer in a later tick, within 30 seconds. A plugin is called only when something arrives for it, so answer from the handler of what you wait for, such as `#[orewyn::database]`.

## Send HTTP

With the permission `host:http/send`, `ctx.send_http(&Outgoing::post(url, "application/json", body))` sends a request (`Outgoing::get`, `.header(name, value)`) and returns a `Ticket`. The answer arrives in a later tick at `#[orewyn::http_reply]` as `&Answer<http::Response>`: `ticket`, and `result` with the server's `Response` or why there is none, such as a host that the config does not list. The admin lists the hosts ([guide](../plugins.md#send-http)). At most 8 requests are open, and a decide handler cannot send.

## Read blocks

With the permission `host:blocks/read`, `ctx.block(world, [x, y, z])` gives the block state at a position, or `None` if its chunk is not loaded. It may run in decide.

Read one block after another, as path finding, fluids and circuits do. The first read in a section of 16 by 16 by 16 blocks copies the whole section, and the next reads there cost no host call. The SDK keeps the last 8 sections until the call of the plugin ends. A block that the plugin sets in this call is not seen yet, as with every read: it changes at the end of the tick.

`ctx.blocks(world, &positions)` reads a list of positions in one call. Use it when you know all the positions and they lie far apart.

The host call below `ctx.block` is `host:blocks/read.section`. It gives each section a version that goes up when its blocks change, and answers nothing to a caller that holds the current one ([ADR-0575](../../adr/ADR-0575-a-plugin-reads-a-section-in-one-call.md)).

## Set biomes

`ctx.set_biomes(world, &[(BlockPos, biome)])` (permission `host:blocks/write`) sets the biome of single blocks at the end of the tick, so a box is each of its blocks. Clients see it and the chunk is saved. Biomes and blocks share the limit of 32768 a tick, and chunks that are not loaded are treated as for blocks ([ADR-0678](../../adr/ADR-0678-plugins-set-the-biomes-of-blocks.md)).

## Read chunks that are not loaded

`ctx.block`, `blocks`, `biomes`, `height`, `light` and `block_entities` answer for loaded chunks. `ctx.fetch_chunks(world, &[[cx, cz]])` (permission `host:blocks/read`, chunk positions, at most 64 a tick) makes other chunks readable: in the next tick `#[orewyn::fetched]` says which of them are stored, and the reads see them during that tick only, so copy what you need. A fetch reads the template or storage, never generates a chunk and never changes the world ([ADR-0231](../../adr/ADR-0231-plugins-fetch-unloaded-chunks.md)).

`ctx.set_block_entities(world, &entities)` (permission `host:blocks/write`) writes block entities in the form that `block_entities` answers. Set the block first: an entity on air, or in a chunk that is not loaded in a world with storage, is left out ([ADR-0216](../../adr/ADR-0216-large-builds-by-plugins.md)). For builds larger than a tick takes, see [large builds](#large-builds-and-structure-files).

```rust
use orewyn::prelude::*;

fn ask(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.fetch_chunks(world, &[[1000, 1000]])?;
    Ok(())
}

fn answered(ctx: &mut Ctx, world: WorldHandle, reply: &Answer<Vec<bool>>) -> Result<(), Error> {
    if reply.result.as_ref().is_ok_and(|stored| stored.first() == Some(&true)) {
        let block = ctx.block(world, [16_000, 0, 16_000])?;
        ctx.info(format!("{block:?}"));
    }
    Ok(())
}
```

## Large builds and structure files

`ctx.set_blocks` takes at most 32768 blocks in a tick. For more, these calls write over as many ticks as it takes, 16384 blocks in each (permission `host:blocks/write`):

- `ctx.fill(world, &positions, state, updates)` sets one state at a list of `BlockPos`.
- `ctx.place(world, &structure, at)` places a vanilla structure file (`.nbt`, as a structure block saves it), read with `orewyn::structure_file::Structure::read`, its lowest corner at `at`. It places the block entities too, such as a filled chest, and needs `host:blocks/read`. A position that the file leaves out (a `structure_void`) keeps its block. It does not turn or mirror the structure, spawn its entities or upgrade data of an older version.
- `ctx.build(world, blocks, block_entities, updates)` takes any list; `ctx.building()` says how much still waits.

Builds queue behind each other and a reload forgets them.

```rust
use orewyn::prelude::*;

fn floor(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let glass = ctx.block_state("minecraft:glass")?;
    let at: Vec<BlockPos> = (0..40_000)
        .map(|i| BlockPos::new(i % 200, 80, i / 200))
        .collect();
    ctx.fill(world, &at, glass, false)
}
# let _ = floor;
```

A plugin has no files, so a structure comes with the package:

```rust
use orewyn::prelude::*;
use orewyn::structure_file::Structure;

/// `file` is what `include_bytes!` gives for a structure file of the plugin.
fn house(ctx: &mut Ctx, world: WorldHandle, file: &[u8]) -> Result<(), Error> {
    let house = Structure::read(file).map_err(|e| Error::new(e.to_string()))?;
    ctx.place(world, &house, [0, 64, 0])
}
# let _ = house;
```

`orewyn::schematic::Schematic` reads and writes Sponge `.schem` files, with their blocks, block entities and entities; [Cooper](https://github.com/orewyn/cooper) places the blocks. `ctx.restore_entities(world, at, &schematic.entities)` (permission `host:entities/write`) places the entities as new ones, with `at` as the schematic's origin, so build the blocks first. It takes as many ticks as the list needs. They are placed as vanilla would load them: the plugin that spawned one, its components and its stored values are not restored, and they are not numbered entities of your plugin. An entity in a chunk that is not loaded is left out ([ADR-0403](../../adr/ADR-0403-schematics-hold-entities.md)).

Falling blocks, primed TNT, loose items and experience orbs are placed too, each at its exact position with what vanilla saves for it ([ADR-3619](../../adr/ADR-3619-restore-places-what-flies-and-lies-loose.md)). A falling block and primed TNT also need `host:blocks/write`. The call fails with a reason where one of the four has no data to place it by.

| `id` | Data that counts |
|---|---|
| `minecraft:falling_block` | `BlockState`, `TileEntityData`, `Time`, `Motion`, `NoGravity` |
| `minecraft:tnt` | `block_state`, `fuse` (80 without one), `Motion`, `NoGravity` |
| `minecraft:item` | `Item` (needed), `Age`, `PickupDelay`, `Motion`, `Owner` |
| `minecraft:experience_orb` | `Value` (needed), `Age` |

An item with an `Owner`, a player's UUID as four ints, can be picked up by that player alone, also after a restart. Hoppers and mobs take it as they take any other, and it despawns as any other. It merges only with a stack of the same owner. Use it for a prize or a drop that is meant for one player ([ADR-3651](../../adr/ADR-3651-the-owner-of-an-item-limits-who-picks-it-up.md)). Other data is saved with the entity and has no effect in Orewyn.

To take them away again, as an undo does, place them with `ctx.restore_entities_tagged(world, at, &schematic.entities, tag)` and remove them with `ctx.remove_restored_entities(world, tag)`. The tag is a number that you choose, such as one for each paste; another plugin's same number names other entities. It is saved with each entity, so it works after a restart. A removal takes no drops and reaches the chunks that are loaded; call it once `ctx.building()` shows that the paste is done ([ADR-0520](../../adr/ADR-0520-a-plugin-removes-what-it-restored-by-tag.md)).

## Another NBT format

`orewyn::nbt` is what both readers are built on, for a plugin or a library that reads or writes a format of its own: `nbt::gzip::inflate(bytes, limit)` unwraps a gzip file up to `limit` bytes, `nbt::read` gives the root as a `nbt::Compound`, and `nbt::write` with `nbt::gzip::deflate` goes back. `nbt::read_unnamed` and `nbt::write_unnamed` take the network form that block entity data has.

Its `nbt::Tag` is the same type as `orewyn::nbt_data::Tag`. It reads and writes strings as vanilla does, takes 512 nested lists and compounds, and a list may hold values of different types. `Tag::from_unsigned` and `Tag::unsigned` take a byte array as `u8`, as block data is. A compound is sorted by name, so the order of the names in a file is not kept ([ADR-0798](../../adr/ADR-0798-plugins-have-one-nbt-value-type.md)).

```rust
use orewyn::nbt::{self, Tag, gzip};

/// The data version of a gzip NBT file of at most 1 MiB.
fn data_version(file: &[u8]) -> Result<Option<i64>, nbt::Error> {
    let root = nbt::read(&gzip::inflate(file, 1 << 20)?)?;
    Ok(root.get("DataVersion").and_then(Tag::int))
}
# let _ = data_version;
```

## Causing what vanilla causes

With the permission `host:blocks/write` a plugin also causes what the game would, at the end of the tick and after the writes of earlier calls:

| Call | What happens |
|---|---|
| `ctx.explode(world, at, Explosion { power, fire, breaks_blocks })` | An explosion of at most power 16 (TNT has 4). It always hurts and pushes; broken blocks drop their loot |
| `ctx.strike_lightning(world, at, harmless)` | A bolt. A harmless one lights no fire and hurts nothing, but still powers a lightning rod. Plugins hear it as `orewyn:world/lightning-strike` with the cause `command`, and may cancel it or set `harmless` |
| `ctx.break_naturally(world, pos)` | The block breaks into what its loot table gives without a tool, and drops what it holds |
| `ctx.bone_meal(world, pos)` | One dose of bone meal, with its chance to fail. Returns a ticket |
| `ctx.grow_tree(world, pos)` | The plugin that claims `grow-tree` of the sapling, propagule, azalea or mushroom there grows its tree at once, where it has room; Orewyn grows none. Set the sapling with `ctx.set_blocks` first to grow one anywhere. Returns a ticket |
| `ctx.play_level_event(world, pos, event, data)` | Those near see and hear a vanilla level event, such as 2003 for an eye of ender that shatters. It changes nothing and raises no event |
| `ctx.play_level_event_except(world, pos, event, data, player)` | The same, but not for `player`, whose client has shown it, nor for those who do not see them |

Explosions, lightning, bone meal and trees raise the [events](events.md) that vanilla's own causes raise, such as `orewyn:block/explode` and `orewyn:block/grow`, also to the plugin that asked, so a handler that causes the same again must end somewhere. `break_naturally` raises none, as a block that loses its support does. Nothing happens in a chunk that is not loaded. A plugin causes at most 16 explosions and 256 of the other calls in one tick.

`ctx.bone_meal` and `ctx.grow_tree` tell what happened after the end of the tick, at `#[orewyn::grew]` with the `Answer<bool>` of their ticket. `false` means that the block did not take it: no plugin claims bone meal or `grow-tree` on the block, a tree has no room or the chunk is not loaded. A bone meal whose roll fails is still taken. A plugin that claims [`bone-meal` or `grow-tree`](blocks.md#the-other-hooks) of the block answers. Orewyn has no bone meal and no tree growth of its own.

```rust
use orewyn::prelude::*;

// In `#[orewyn::handlers]`, marked `#[orewyn::grew]`.
fn grew(ctx: &mut Ctx, reply: &Answer<bool>) {
    if reply.result == Ok(false) {
        ctx.info("nothing grew");
    }
}
```

## Inventories, containers and items

With `host:inventory/read` and `host:inventory/write`, a plugin reads what players carry and what container blocks hold, and changes both. An `Item` has a count, a damage and components: `name`, `lore`, `model_data`, `model`, `head_of`, `head_skin`, and `component` for any other, as vanilla stores it. Slots are those of the client's window (`slot::HEAD`, `slot::hotbar(0)`). Changes apply after the call.

```rust
use orewyn::chunks::BlockPos;
use orewyn::prelude::*;

fn kit(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.clear_inventory(player)?;
    ctx.set_slot(player, slot::HEAD, Some(&Item::new("iron_helmet")))?;
    let bread = Item::new("bread").count(16).name(text!("Lunch").color("gold"));
    ctx.give_items(player, &[bread])
}

fn stock(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let at = BlockPos { x: 0, y: 64, z: 0 };
    ctx.set_container(world, at, &[(0, Some(Item::new("diamond")))])
}
# let _ = (kit, stock);
```

`set_slot` and `set_container` leave a slot alone that no longer holds what the [view](events.md#views) of the handler shows, such as one that a player changed, so writing back what the same handler just read never duplicates an item. Do not keep contents over ticks and write them back: that overwrites. A move between two places is two writes and is not atomic. `give_items`, `take_items` and the clears always apply.

`give_items` drops at the player's feet what does not fit, and any player can pick it up. With `give_items_owned`, that drop belongs to the player, who can pick it up at once; nobody else can. Use it for a reward or a command that works as vanilla's `/give` ([ADR-3655](../../adr/ADR-3655-give-owned-reserves-the-overflow.md)).

### Every item slot

`ctx.fetch_item_slots(uuid)` and `ctx.set_item_slot(uuid, slot, item)` reach each slot that vanilla's `/item` names, with the same permissions ([ADR-0758](../../adr/ADR-0758-plugins-reach-every-item-slot.md)). A read is answered later, at `#[orewyn::item_slots_read]`, with every slot that the entity has, the empty ones too. A read counts with the 4096 changes of a tick, and decide cannot ask it.

```rust
use orewyn::inventory::ItemSlots;
use orewyn::prelude::*;
use orewyn::{Answer, Uuid};

fn ask(ctx: &mut Ctx, player: Uuid) -> Result<(), Error> {
    ctx.set_item_slot(player, "enderchest.0", Some(&Item::new("ender_pearl")))?;
    ctx.fetch_item_slots(player)?;
    Ok(())
}

fn told(_ctx: &mut Ctx, reply: &Answer<ItemSlots>) {
    if let Ok(slots) = &reply.result {
        // `None`: no such slot. `Some(None)`: empty.
        let _cursor = slots.get("player.cursor");
    }
}
# let _ = (ask, told);
```

| Entity | Slots |
|---|---|
| Online player | `container.0` to `container.35` (`hotbar.0` to `hotbar.8` and `inventory.0` to `inventory.26` are other names), `weapon.mainhand` (or `weapon`), `weapon.offhand`, `armor.head`, `armor.chest`, `armor.legs`, `armor.feet`, `enderchest.0` to `enderchest.26`, `player.cursor`, `player.crafting.0` to `player.crafting.3` |
| Mob | `weapon.*`, `armor.*` with `armor.body`, `saddle` |
| Villager, wandering trader, piglin | also `villager.0` to `villager.7`; a pillager has 5, an allay 1 |
| Donkey, mule, llama | also `horse.chest` when it can carry a chest, and `horse.0` on while it does |
| Item entity | `contents` (or `container.0`) |
| Chest or hopper minecart, chest boat | `container.0` on |
| Armor stand, placed or summoned | `weapon.*` and `armor.head` to `armor.feet` |
| Item frame | `contents` |

- A write applies at the end of the tick and overwrites what is there. It does not compare with what you read, so do not write back contents that you kept.
- A write to a slot that the entity does not have, or to an entity that is gone, is logged and dropped.
- `None` in `horse.chest` takes the chest away with what it holds. `None` in an item entity removes the entity.
- A mob `villager.` slot is saved with the mob. Vanilla packs that inventory from the first slot when it loads it.
- `Item::components()` lists the changed components of an item, such as to write it as NBT.

## Make maps

With `host:maps/write`, `ctx.create_map(world, x, z, scale)` makes a blank map and returns its number. The map covers the cell of its scale, 0 to 4, that holds the block. An item `filled_map` with the component `minecraft:map_id` shows it.

The instance does nothing when a player uses an empty map. A plugin reacts to `orewyn:player/use-item`, makes the map, takes the empty map with `ctx.take_items` or `ctx.set_slot` and gives the filled one. `orewyn::maps` shows the item.

A new map is blank.

## Draw on maps

The same permission draws on a map and puts cursors on it. Holders are sent only the pixels that change.

| Call | What it does |
|---|---|
| `ctx.set_map_pixels_for_all(map, x, y, width, colors)` | Draws rows of `width` pixels into the drawing, which is saved and everyone sees. A locked map refuses it |
| `ctx.set_map_pixels(player, ..)` | Draws over the drawing for one player. Nothing of it is saved, and colour 0 takes the pixel away |
| `ctx.set_map_cursors_for_all(map, cursors)` | Puts your cursors on the map, in place of those you put before |
| `ctx.set_map_cursors(player, ..)` | The same for one player |
| `ctx.set_map_tracking(map, false)` | Stops the map marking players and frames, which a picture wants |
| `ctx.map_info(map)` | The world, middle, scale, lock and tracking of a map |

A plugin changes maps at most 512 times in one tick. A player has drawings of their own on at most 64 maps. Cursors and drawings for one player end when the player leaves or the plugin is removed, so put them again. A plugin keeps cursor lists for at most 1024 pairs of a map and a viewer, and a drawing that a player would get on a 65th map is dropped.

A colour is a vanilla map colour: a base colour times 4 plus a shade, and 0 is clear. `orewyn::maps::MapCanvas` finds it for you. A canvas is a picture of one map or of up to 16 by 16 maps, with rectangles, text and RGBA images. `ctx.set_map_canvas_for_all(&maps, &canvas)` draws it into one map each, row by row from the top left.

```rust
use orewyn::maps::MapCanvas;
use orewyn::prelude::*;

# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
fn sign(ctx: &mut Ctx, world: WorldHandle) -> Result<[i32; 2], Error> {
    let maps = [ctx.create_map(world, 0, 0, 0)?, ctx.create_map(world, 0, 0, 0)?];
    let mut canvas = MapCanvas::new(2, 1)?;
    canvas.fill(0, 0, 256, 128, 34);
    canvas.text(8, 8, "Welcome", 119);
    for map in maps {
        ctx.set_map_tracking(map, false)?;
    }
    ctx.set_map_canvas_for_all(&maps, &canvas)?;
    Ok(maps)
}
```

To show it on a wall, hang item frames in two columns and put a `filled_map` of each number in them, in the same order. `ctx.set_frame` puts an item into a frame.

## Values on items, worlds, chunks, blocks, players and entities

A plugin stores values where they are saved: on an item, a world, a chunk, a block, a player or an entity. A key is `<plugin ID>/<name>`. A `DataValue` is a boolean, a whole or decimal number, a text, bytes, a list or a group, and reading a missing key or another kind gives `None`.

```rust
use orewyn::prelude::*;

# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
fn claim(ctx: &mut Ctx, world: WorldHandle, at: BlockPos) -> Result<(), Error> {
    let owner = ctx.block_data(world, at)?.get("acme:claims/owner");
    if owner.as_ref().and_then(DataValue::as_text).is_none() {
        ctx.set_block_data(world, at, "acme:claims/owner", "Ann")?;
    }
    Ok(())
}

let key = Item::new("tripwire_hook").with_data("acme:kit/door", 7);
assert_eq!(key.data("acme:kit/door").and_then(|v| v.as_int()), Some(7));
```

`world_data`, `chunk_data` and `block_data` need `host:data/read`; the writes need `host:data/write` and apply at the end of the tick, those of a chunk or a block only to a loaded chunk. `set_*_data` keeps a value for your plugin alone to change, `share_*_data` lets others change it, `remove_*_data` removes it. A block loses its values when it becomes another block. Limits: 32 KiB for a world, a chunk, a block, a player or an entity, 1 MiB for a chunk with its blocks, and a value nests at most 64 deep.

`ctx.set_world_data(world, "acme:match/round", 3)` and `ctx.world_data(world)` keep what belongs to a whole world, such as the state of a match or an arena's settings. An Anvil world keeps them after a restart, unless it is `read-only`. Temporary worlds and worlds with another storage keep them until they unload or the instance stops, and a reset removes them ([ADR-0440](../../adr/ADR-0440-data-that-a-world-stores.md)).

`player_data`, `set_player_data`, `share_player_data` and `remove_player_data` do the same for a player, named by UUID and online or not; they need no loaded chunk. The values are saved in the player data. A write is refused for a UUID that was never on the instance.

A UUID is an `orewyn::Uuid` in every call, event and answer of the SDK. `"069a79f4-44e9-4726-a5be-fca90e38aaf5".parse()?` reads one from text, with or without hyphens, and fails when the text is no UUID. `to_string` and serde write it with hyphens ([ADR-0671](../../adr/ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md)).

```rust
use orewyn::Uuid;
use orewyn::prelude::*;

# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
fn visit(ctx: &mut Ctx, uuid: Uuid) -> Result<(), Error> {
    let visits = ctx.player_data(uuid)?.get("acme:greet/visits").and_then(|v| v.as_int());
    ctx.set_player_data(uuid, "acme:greet/visits", visits.unwrap_or(0) + 1)
}
# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
# let _ = visit;
```

`entity_data`, `set_entity_data`, `share_entity_data` and `remove_entity_data` do the same for an [entity of a plugin](#entities-of-a-plugin). A number names one of your own, and `(plugin ID, number)` one of another plugin, as entity events and hits give them. A value may be set in the call that spawns the entity; a read sees it from the next tick. The values are saved with the entity and go when it is removed ([ADR-0447](../../adr/ADR-0447-data-that-plugins-store-on-entities.md)).

```rust
use orewyn::prelude::*;

# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
fn pet(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.spawn_entity(world, 1, "wolf", [0.5, 64.0, 0.5], [0.0, 0.0])?;
    ctx.set_entity_data(world, 1, "acme:pets/owner", "Ann")?;
    // The guard that `acme:guards` spawned as its number 7.
    let post = ctx.entity_data(world, ("acme:guards", 7))?.get("acme:guards/post");
    ctx.info(format!("{post:?}"));
    Ok(())
}
# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
# let _ = pet;
```

Any other entity but a player, such as a zombie of the spawn cycle, a dropped item or a placed armour stand, is named by `EntityName::Uuid`. The UUID is in `entity-spawned`, `entity-removed`, `attack` and `interact-entity`, and in what rays and sensors answer. An entity can be written in the handler of its `entity-spawned`. The values go with the entity: a mob that despawns or dies, an item that is picked up, a stand or frame that is broken. Dropped stacks with different values do not merge. NPCs, minecarts, boats, falling blocks and primed TNT hold none ([ADR-0471](../../adr/ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).

```rust
use orewyn::data::EntityName;
use orewyn::events::{HitTarget, PlayerInteractEntity};
use orewyn::prelude::*;

# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
fn claim(ctx: &mut Ctx, world: WorldHandle, used: &PlayerInteractEntity) -> Result<(), Error> {
    let HitTarget::Entity(entity) = &used.target else {
        return Ok(());
    };
    ctx.set_entity_data(world, EntityName::Uuid(entity.uuid), "acme:claims/owner", "Ann")
}
# #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
# let _ = claim;
```

Item values need no permission and stay in the item's `custom_data`: items with different values do not stack, and any plugin that writes inventories can change them. They have no size limit of their own. A block that a player places from an item takes none of them. An item that a player in creative mode moves or copies keeps them. As in vanilla, such a player decides what their client sends back, so they can also change the values of an item or make an item with any values: do not trust an item value from a player who can use creative mode.

Vanilla opens a world that holds values and keeps its own data. It keeps the values of items, which are its `custom_data`, and of a world. It drops those of a chunk, its blocks, a player and an entity when it saves that owner again, and an entity of a plugin is then an entity of no plugin. See [ADR-0424](../../adr/ADR-0424-data-that-plugins-store.md).

## Entities of a plugin

A `world-plugin` or `stateful-world-plugin` crate spawns entities and names each by a number of its own, one set for each world. `host:entities/write` changes them and `host:entities/read` reads them, one at a time with `ctx.entity` or all of a world with `ctx.entities`. A plugin has at most `plugin-limits.entities` of them, 1,024 unless the admin sets another number. To make such an entity walk and choose what to do, or give it [a body that can be hurt](mobs.md#a-body), see [mobs](mobs.md).

```rust
use orewyn::prelude::*;

fn marker(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.spawn_entity(world, 1, "armor_stand", [0.5, 64.0, 0.5], [0.0, 0.0])?;
    // A component that the manifest defines; queries for it include the entity.
    ctx.attach_component(world, 1, "acme:score", &7u32.to_le_bytes())
}
```

`teleport_entity`, `remove_entity` and `detach_component` change it. All apply at the end of the tick, in the order asked. `ctx.entity(world, 1)` and `ctx.entity_component(world, 1, "acme:score")` read what the last tick left, so an entity is not there in the call that spawns it.

In a query, `q.players()` also gives a handle for each entity row, which no player call accepts. To tell which entity a row is, keep its number in a component.

### Displays and interaction entities

Spawn a `block_display`, `item_display`, `text_display` or `interaction`, then say what it shows with `ctx.describe_entity`. Both apply in the same tick, so clients never see it without. A later call changes only what it sets.

```rust
use orewyn::entities::{Billboard, EntityData};
use orewyn::prelude::*;

fn shop(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.spawn_entity(world, 1, "text_display", [0.5, 66.0, 0.5], [0.0, 0.0])?;
    let sign = EntityData::new()
        .text(&text!("Shop").color("gold"))
        .billboard(Billboard::Center);
    ctx.describe_entity(world, 1, &sign)?;
    ctx.spawn_entity(world, 2, "interaction", [0.5, 64.0, 0.5], [0.0, 0.0])?;
    ctx.describe_entity(world, 2, &EntityData::new().size(1.0, 2.0))
}
# let _ = shop;
```

| Type | Values of its own |
|---|---|
| `block_display` | `block` |
| `item_display` | `item`, `item_context` |
| `text_display` | `text`, `line_width`, `background`, `text_opacity`, `text_shadow`, `see_through`, `default_background`, `align` |
| Every display | `translation`, `scale`, `left_rotation`, `right_rotation`, `billboard`, `brightness`, `view_range`, `shadow`, `size`, `glow_color`, `interpolate`, `teleport_duration` |
| `interaction` | `size` (what a player can click), `response` |
| Every entity | `glowing` |

A value that the type does not have is an error. A text has at most 512 styled runs, and a call at most 16 KiB. A use of an interaction entity raises `orewyn:player/interact-entity` and a hit raises `orewyn:player/attack`, each with your plugin ID and the number of the entity ([fights](events.md#fights)).

An entity goes when you remove it, when its world unloads and when the plugin is disabled. A hot reload keeps it. It is saved with its chunk, with its type, place, what `describe_entity` set and its components, and is there again after the chunk loads or the instance restarts, with the same number. A plugin has at most 1024.

- While its chunk is not loaded, `entity` reads nothing and calls on its number fail. A spawn with that number succeeds and then replaces the stored one, so spawn at the start only what `entity` does not find, and where a player keeps the chunk loaded.
- An entity that is spawned or teleported into a chunk that is not loaded makes that chunk load, or generate, so that the entity is saved with it.
- If the plugin is off when the chunk loads, or has another version of a component, the entity stays in the world files and is not shown.
- `entity-spawned` and `entity-removed` are raised when it loads and unloads.

## Placed entities

A map is built with armour stands, item frames, paintings and cushions that no plugin spawned. `ctx.placed_entities(world, center, radius)` (permission `host:entities/read`) lists those within `radius` blocks of a point, with end crystals, minecarts and boats, nearest first, as the last tick left them. It reaches loaded chunks only. Each has its `uuid`, `kind`, `position`, `rotation`, the `turn` of a frame, the `color` of a cushion, `worn(EquipmentSlot::Head)` of a stand and `framed()` of a frame.

Change them by UUID (permission `host:entities/write`). Each change applies at the end of the tick and does nothing when the entity is gone:

```rust
use orewyn::prelude::*;

fn decorate(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    for found in ctx.placed_entities(world, [0.5, 64.0, 0.5], 16.0)? {
        match found.kind.as_str() {
            "armor_stand" => {
                ctx.turn_stand(world, found.uuid, [45.0, 0.0])?;
                let worn = [(EquipmentSlot::Head, Some(Item::new("golden_helmet")))];
                ctx.dress_stand(world, found.uuid, &worn)?;
            }
            "item_frame" => ctx.set_frame(world, found.uuid, Some(&Item::new("diamond")), 0)?,
            _ => {}
        }
    }
    Ok(())
}
```

`dress_stand` changes only the slots that you name, and `None` empties one. It also fills slots that are shut to players. `set_frame` drops nothing. Paintings, end crystals, cushions, carts and boats can be listed, not changed through these calls. `ctx.remove_placed(world, uuid)` (an `orewyn::Uuid`, such as `Uuid(found.uuid)`) takes away a stand, frame, painting, end crystal or cushion without drops, and its riders get off. A cart or a boat stays.

### Cushions

A cushion is part of the world, as a placed armour stand is: it is saved with its chunk and does not count towards your entity limit. Place one as [a saved entity](#large-builds-and-structure-files), with its colour in its data. Without a colour it is white.

```rust
use orewyn::nbt::{self, Tag};
use orewyn::prelude::*;
use orewyn::schematic::Entity;

fn place(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    // Network NBT: the type of a compound, then what it holds, with no name.
    let color = [("color".into(), Tag::String("red".into()))].into();
    let data = nbt::write_unnamed(&color);
    let cushion = Entity {
        pos: [0.5, 0.0, 0.5].into(),
        id: "minecraft:cushion".into(),
        data,
    };
    ctx.restore_entities(world, [0, 64, 0], &[cushion])
}
```

`orewyn:player/interact-entity` and `orewyn:player/attack` name a hit or used cushion with `kind` `cushion` and its `uuid`. The instance does nothing else with it. Your plugin seats the player with [`ctx.mount_any`](#riders), and removes the cushion and drops the item when it is hit. Nothing checks the block below: a cushion stays in the air until you remove it ([ADR-2616](../../adr/ADR-2616-the-world-keeps-the-cushions-that-plugins-place.md)).

## TNT, items, projectiles, falling blocks and minecarts

A plugin makes the things that the core runs. To give one the data that vanilla saves, such as the block entity of a falling block or the age of an item, [restore it](#schematics). Primed TNT and falling blocks change blocks, so they need `host:blocks/write`. The others need `host:entities/write`. Each moves, explodes, hits and is picked up as vanilla's does. It is vanilla's from then on: it is saved with the world and has no number of your plugin.

```rust
use orewyn::prelude::*;

fn trap(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    // TNT in a block, with vanilla's fuse of 80 ticks.
    ctx.spawn_tnt(world, [0, 64, 0], 80, None)?;
    // A snowball that flies east.
    let snowball = Item::new("snowball");
    ctx.spawn_projectile(world, [0.5, 66.0, 0.5], [1.0, 0.1, 0.0], &snowball, None)?;
    // An emerald that players can pick up after half a second.
    let emerald = Item::new("emerald");
    ctx.spawn_item(world, [0.5, 65.0, 0.5], [0.0, 0.2, 0.0], &emerald, 10)?;
    // 12 points of experience as orbs.
    ctx.spawn_experience(world, [0.5, 65.0, 0.5], 12)
}
```

`spawn_experience(world, position, points)` drops the orbs that vanilla splits the points into, at most 32767 points a call. They scatter and go to the players near them, who raise `orewyn:player/experience` when they take them. `give_experience` gives points to one player without orbs, and `add_experience` adds or takes points or whole levels.

`spawn_falling_block(world, block, state)` lets a block state fall, and `spawn_minecart(world, "hopper_minecart", position)` puts a minecart at rest. Velocities are in blocks per tick, each from -3.9 to 3.9. All apply at the end of the tick, where a chunk is loaded, and with the other things that your plugin causes they are at most 256 a tick.

`spawn_minecart(world, "spawner_minecart", position)` puts a spawner minecart, which no item places. The instance keeps and saves its spawner data and spawns nothing from it. `minecart.id()` of [`minecarts`](#loose-items-and-minecarts) names the cart to `DataTarget::Entity`, so your plugin reads keys such as `SpawnData` and `Delay` with `fetch_data` and writes them with `set_data` (`host:nbt`). To spawn from it, see [spawner minecarts](blocks.md#spawner-minecarts).

`spawn_minecart_from(world, &item, position)` puts down the minecart that the item is, with the item's custom name and `entity_data`, as vanilla places one. As in vanilla, the `entity_data` counts only when its `id` is the type of the cart, and then its `CustomName` wins over the name of the item. Players see the name, and it is saved with the cart. A chest or hopper cart titles its screen with it, and a cart that breaks drops its item with that name.

```rust
use orewyn::nbt_data::Tag;
use orewyn::prelude::*;

fn post(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let name = Tag::String("Post".into());
    let cart = Item::new("chest_minecart").component("minecraft:custom_name", name);
    ctx.spawn_minecart_from(world, &cart, [0.5, 64.0, 0.5])
}
```

`summon(world, "zombie", position, yaw, data)` summons a mob as `/summon` does. `data` is its NBT, an `orewyn::nbt_data::Compound` of at most 64 KiB as network NBT, or `None`. Build it yourself or read it from SNBT with `ctx.parse_snbt`. The mob has what `/summon` gives it: its name, looks, gear, `Age`, and the owner or love of an animal. The rest of the NBT is kept and saved with it. The mob is not your plugin's, so it has no number and does not despawn. `kind` must be a type that lives. The chunk at `position` need not be loaded: as with `/summon`, it loads for the mob. The call counts with the 256 changes above.

```rust
use orewyn::nbt_data::{Compound, Tag};
use orewyn::prelude::*;

fn guard(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let data = Compound::from([("CustomName".into(), Tag::String("Guard".into()))]);
    ctx.summon(world, "zombie", [0.5, 64.0, 0.5], 90.0, Some(&data))
}
```

## Loose items and minecarts

`ctx.loose_items(world, center, radius)` and `ctx.minecarts(world, center, radius)` (permission `host:entities/read`) list those near a point, nearest first, as the last tick left them. The first read after the plugin loads is empty until the next tick.

```rust
use orewyn::prelude::*;

fn collect(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    for loose in ctx.loose_items(world, [0.5, 64.5, 0.5], 1.0)? {
        ctx.move_item_into(world, &loose, [0, 63, 0])?;
    }
    for cart in ctx.minecarts(world, [8.5, 64.0, 0.5], 0.5)? {
        ctx.push_cart(world, &cart, [0.4, 0.0, 0.0])?;
    }
    Ok(())
}
```

`move_item_into` moves what fits into the container and leaves the rest, in one step. `take_item(world, &loose, count)` removes items and does not say how many were still there, so do not give a player something for them. `push_cart` sets the velocity of the cart, which goes on along its rail.

`effect_clouds(world, center, radius)` finds the area effect clouds of lingering potions and dragon fireballs. Each has its `position`, `radius`, `ticks_left` (none for one that never ends) and `dragon_breath`. `set_cloud_radius(world, &cloud, radius)` takes 0 to 32 blocks; a radius below 0.5 takes the cloud away. To shrink a cloud by half a block, as a glass bottle does to dragon breath:

```rust
use orewyn::prelude::*;

fn shrink_breath(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    for cloud in ctx.effect_clouds(world, [0.5, 64.0, 0.5], 8.0)? {
        if cloud.dragon_breath {
            ctx.set_cloud_radius(world, &cloud, (cloud.radius - 0.5).max(0.0))?;
        }
    }
    Ok(())
}
```

## Mobs near a point

`ctx.mobs_near(world, center, radius)` (permission `host:entities/read`) lists the living mobs within `radius` blocks of a point, nearest first, as the last tick left them. It does not matter who spawned them: the instance, `/summon` or any plugin. Players, armour stands and dying mobs are left out, and it reaches loaded chunks only. Each has its `uuid`, `kind` and `position`, and `worn` says what it holds and wears in a slot. The first read after the plugin loads is empty until the next tick.

Which mobs count is your rule. A plugin that runs beds keeps a player awake while a monster is within 8 blocks of the bed across and 5 up or down:

```rust
use orewyn::prelude::*;

fn lie_down(ctx: &mut Ctx, world: WorldHandle, player: PlayerHandle, bed: BlockPos) -> Result<bool, Error> {
    let [x, y, z] = [bed.x, bed.y, bed.z].map(f64::from);
    let monsters = ["creeper", "skeleton", "spider", "zombie"];
    let unsafe_here = ctx
        .mobs_near(world, [x + 0.5, y, z + 0.5], 13.0)?
        .iter()
        .any(|mob| {
            let at = mob.position;
            monsters.contains(&mob.kind.as_str())
                && (at.x - x - 0.5).abs() <= 8.0
                && (at.y - y).abs() <= 5.0
                && (at.z - z - 0.5).abs() <= 8.0
        });
    if !unsafe_here {
        ctx.sleep(player, bed)?;
    }
    Ok(!unsafe_here)
}
```

## Beehives

The instance runs no hives: bees go in and come out only when a plugin says ([ADR-0743](../../adr/ADR-0743-a-plugin-moves-the-bees-of-a-hive.md)). Both calls need `host:entities/write` and apply at the end of the tick, in loaded chunks. They count with the 256 causes of a tick.

```rust
# use orewyn::Uuid;
# use orewyn::prelude::*;
# fn example(ctx: &mut Ctx, world: WorldHandle, bee: Uuid) -> Result<(), Error> {
ctx.take_into_hive(world, [8, 64, 0], bee, 600)?;
ctx.release_from_hive(world, [8, 64, 0], 0, [8.5, 64.0, -0.5], false)?;
# Ok(())
# }
```

`take_into_hive` names the entity by its `Uuid`, which a string parses to, and saves a living entity, not a player and not one with a rider, into the `bees` of the block entity, with all its data. A hive takes 64 at most. `release_from_hive` lets one out by its place in that list, with a new UUID. With `delivered`, it comes out without its nectar, and the `honey_level` of the block is yours to raise.

Read the list with [the block entities](#read-blocks): each entry has `entity_data`, `ticks_in_hive` and `min_ticks_in_hive`. The core does not count `ticks_in_hive` while the switch is off. A broken hive still lets its bees out.

## Shoulders

A plugin puts a parrot on a player's shoulder and takes it off ([ADR-2508](../../adr/ADR-2508-a-plugin-puts-parrots-on-shoulders.md)). The two changes need `host:entities/write`, apply at the end of the tick and count with the 256 causes of a tick. `ctx.shoulder` needs `host:players/state`.

```rust
# use orewyn::Uuid;
# use orewyn::entities::Shoulder;
# use orewyn::prelude::*;
# fn example(ctx: &mut Ctx, world: WorldHandle, player: PlayerHandle, parrot: Uuid) -> Result<(), Error> {
ctx.move_to_shoulder(world, parrot, player, Shoulder::Left)?;
if ctx.shoulder(player, Shoulder::Right)?.is_some() {
    ctx.take_off_shoulder(world, player, Shoulder::Right, [8.5, 64.0, -0.5])?;
}
# Ok(())
# }
```

The parrot leaves the world and is saved with the player, under vanilla's `ShoulderEntityLeft` or `ShoulderEntityRight`. Clients see it on the shoulder. `take_off_shoulder` brings the same entity back, with its UUID, variant, owner and other data. Only a parrot that neither rides nor carries goes on, and only onto an empty shoulder of a living player in its world. A shoulder that vanilla saved is kept and shown. When a parrot gets on or off is yours: a player who is hurt or dies keeps it until your plugin takes it off.

## NBT of entities, players and storage

What vanilla's `/data` does, `host:nbt` does for an entity or online player by UUID, for a command storage by ID, and for the saved data of [a player who is away](#players-who-are-away). An entity is a mob or other entity, a minecart, a boat, a falling block, primed TNT, an armour stand, item frame, painting, end crystal or cushion. Ask for `host:nbt/read` to read and `host:nbt/write` to change. A path is a vanilla NBT path such as `Inventory[0].id`; an empty path is the whole compound.

```rust
use orewyn::Uuid;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;

fn heal(ctx: &mut Ctx, uuid: Uuid) -> Result<(), Error> {
    ctx.merge_data(DataTarget::Entity(uuid), "", "{Health:20f}")?;
    ctx.set_data(DataTarget::Storage("acme:arena"), "round", Tag::Int(1))?;
    ctx.remove_data(DataTarget::Entity(uuid), "Tags")?;
    ctx.fetch_data(DataTarget::Entity(uuid), "Pos")?;
    Ok(())
}
```

| Method | What it does |
|---|---|
| `fetch_data` | Returns a ticket. The answer arrives at `#[orewyn::data_read]` as `Answer<Vec<Tag>>`, every match; empty when nothing matches. |
| `merge_data`, `merge_data_tag` | Deep-merges a compound into every compound at the path. `merge_data` takes SNBT and needs `host:registry/read` too. |
| `set_data` | Puts a value in every place at the path. |
| `remove_data` | Takes away what the path selects. |

- A change applies after this tick's calls, in the order asked, and before a read asked after it. One that cannot apply is logged and dropped.
- An entity's `id`, `UUID` and `Passengers` do not change. A mob that nothing hurt shows a `Health` only in a world with native mobs.
- Players who see an entity see a change of its looks, name and flags at once. A value that you take away shows as the default of the entity's type, for example a slime of the smallest size without `Size`.
- A boat and what is placed move with `Pos`, but only to a loaded chunk. A move to any other position is logged and dropped. A boat's `leash` does not change.
- A falling block and primed TNT move only to a loaded chunk too. Change the block with `BlockState` on a falling block and `block_state` on TNT, and the ticks to the explosion with `fuse`. A falling block cannot be air. An `<who:entities>` argument finds both, such as `@e[type=tnt]`.
- What hangs is where its block, face and variant say (`block_pos`, `Facing` or `facing`, `variant`), as in vanilla, so a change of its `Pos` alone does nothing.
- A player's changes are also written to the player file. Keys that Orewyn does not run are kept and change nothing in the game. A change of `recipeBook`, statistics or the last death is not applied.
- Command storage is saved in `data/<namespace>/command_storage.dat` of the default world.

### Players who are away

`fetch_player_nbt`, `merge_player_nbt`, `set_player_nbt` and `remove_player_nbt` work on the saved data of a player, by UUID, whether or not they are online. Ask for `host:nbt/player-read` to read and `host:nbt/player-write` to change. `host:nbt/read` and `write` do not give these.

```rust
use orewyn::Uuid;
use orewyn::nbt_data::Tag;
use orewyn::prelude::*;

fn empty_ender_chest(ctx: &mut Ctx, player: Uuid) -> Result<(), Error> {
    ctx.set_player_nbt(player, "EnderItems", Tag::List(Vec::new()))?;
    ctx.fetch_player_nbt(player, "EnderItems")?;
    Ok(())
}
```

- The answer of a read comes in a later tick, after the changes that were asked before it. A change has no answer: read the path again to see it.
- A read of one who never was here answers why, and a change is logged and dropped. No file is made.
- A player who joins during a change joins with the old data or the new data, never a mix.
- On a cluster with a service instance, a call is refused while another instance holds the player, or while the player is joining.
- A read-only world keeps no change to a player who is away.
- A plugin has at most 64 of these calls open.

### Answer a command after a read

A command that reads data keeps its sender with `cmd.later(ctx)` and answers at `#[orewyn::data_read]` ([an answer in a later tick](events.md#commands)). Without it, standard input and RCON have their answer before the data is read.

```rust
use orewyn::cmd::Later;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket};

/// The body of the command method.
fn ask(ctx: &mut Ctx, cmd: &Command, asked: &mut Vec<(Ticket, Later)>) -> Result<(), Error> {
    let ticket = ctx.fetch_data(DataTarget::Storage("acme:arena"), "round")?;
    asked.push((ticket, cmd.later(ctx)));
    Ok(())
}

/// The body of the `#[orewyn::data_read]` method.
fn answer(ctx: &mut Ctx, asked: &mut Vec<(Ticket, Later)>, reply: &Answer<Vec<Tag>>) {
    let Some(at) = asked.iter().position(|(t, _)| *t == reply.ticket) else {
        return;
    };
    let (_, later) = asked.remove(at);
    later.reply(ctx, format!("{:?}", reply.result));
    later.done(ctx);
}
# let _ = (ask, answer);
```

### Paths on a value that you hold

A value that you hold, such as the NBT of a block entity, takes the same paths at once. These calls touch nothing of the world and need `host:registry/read`.

| Method | What it does |
|---|---|
| `select_tag` | Returns every match of the path; empty when nothing matches. |
| `write_tag` | Merges, sets, removes or inserts at the path, as `TagEdit` says. Returns `Edited`: how many tags changed, or why the path does not fit. |
| `show_tag` | Returns the text that vanilla shows for a value: its SNBT, coloured. |

`TagEdit::Insert(-1, &value)` appends to a list and `TagEdit::Insert(0, &value)` prepends. Unless `write_tag` answers `Edited::Changed` with a number over 0, the value stays as it was.

Read the NBT of a block entity with `orewyn::nbt::read_unnamed`, and write it back with `write_unnamed` and `set_block_entities`.

```rust
use orewyn::nbt_data::{Edited, TagEdit, Tag};
use orewyn::nbt;
use orewyn::prelude::*;

/// Renames every item of the block entity whose NBT is `data`.
fn rename(ctx: &mut Ctx, data: &mut Vec<u8>) -> Result<(), Error> {
    let mut held = nbt::read_unnamed(data).map_err(|_| Error::new("bad NBT"))?;
    let name = Tag::String("Loot".into());
    let path = "Items[].components.\"minecraft:custom_name\"";
    if ctx.write_tag(&mut held, path, TagEdit::Set(&name))? == Edited::Changed(0) {
        return Ok(());
    }
    *data = nbt::write_unnamed(&held);
    Ok(())
}
# let _ = rename;
```

## Any entity

A command that takes `<targets:entities>` can act on every entity that the selector names, also one that your plugin did not spawn. Ask for the permission `host:entities/any` and pass the `uuid` of the entity:

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

fn launch(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    for target in targets {
        ctx.push_any(target.uuid, [0.0, 1.0, 0.0])?;
    }
    Ok(())
}
```

| Method | What it does |
|---|---|
| `teleport_any`, `turn_any` | Moves it to a world, place and rotation, or turns it where it is. |
| `remove_any`, `kill_any` | Takes it away without drops (a player stays), or kills a player or mob by `generic_kill`, which drops its loot. `kill_any` removes anything else. |
| `damage_any`, `push_any` | Hurts a player or mob as any hurt, or gives it a velocity. |
| `damage_any_at` | Hurts it from a point, which the knockback pushes it away from. |
| `damage_any_by` | Hurts it by an entity, from whom it is pushed away, and caused by a second one, such as the shooter of an arrow, whom the death message names. |
| `add_effect_any`, `remove_effect_any`, `clear_effects_any` | Changes the status effects of a player or mob. |
| `set_attribute_any`, `reset_attribute_any` | Sets a base value, which is saved with the mob or player. A mob heeds [some of them](#what-a-mob-heeds). |
| `add_attribute_modifier_any`, `remove_attribute_modifier_any` | Adds or takes off a [modifier](events.md#attribute-modifiers) by ID, saved in the same way. |
| `attribute_value_any`, `attribute_any`, `attribute_modifiers_any` | [Reads](#read-an-attribute) the value, the base value and the modifiers that plugins added. |
| `equip_any` | Sets what a player or mob holds and wears, by `EquipmentSlot`. |
| `play_swing_any` | Swings an arm of a player or a living entity, an armour stand too, with the hand, `SwingAnimation` and duration in ticks that `/swing` takes. A player sees their own ([ADR-2856](../../adr/ADR-2856-plugins-swing-any-living-entity.md)). |
| `add_tag_any`, `remove_tag_any` | Gives or takes a tag, which the `tag=` selector reads. A tag is one word of at most 1024 bytes, and an entity keeps 1024 at most. |
| `tags_any` | Lists the tags, sorted. A new tag is in the list from the next tick. |
| `eye_height_any` | How high its eyes are above its feet. [Eyes](#eyes) has the rules. |
| `mount_any`, `dismount_any` | Puts a player or an entity on another one, or takes it off. [Riders](#riders) has the rules. |
| `set_leash_any`, `remove_leash_any`, `set_leash_lengths_any` | Ties the leash of a mob or boat to a holder, takes it off, or gives it other lengths. [Leashes](#leashes) has the rules. |
| `riding_any` | The world, the vehicle and the riders of a player or an entity, from the last tick. |

Each change applies at the end of the tick and does nothing when no entity has the UUID, and the list of such a UUID is empty. NPCs and falling blocks are not reached this way ([ADR-0642](../../adr/ADR-0642-plugins-act-on-any-entity.md)). Minecarts, boats and [placed entities](#placed-entities) take `teleport_any` inside their world, `turn_any`, `remove_any`, `kill_any` (which removes them without drops), `push_any` (not placed entities), `equip_any` (armour stands), `play_swing_any` (armour stands), `mount_any`, `dismount_any`, `riding_any`, `set_leash_any`, `remove_leash_any` and `set_leash_lengths_any` (boats) and the tag methods ([ADR-2769](../../adr/ADR-2769-acts-and-tags-reach-chunk-entities.md)). Their tags are saved as vanilla's `Tags`.

### Leashes

`set_leash_any` ties the leash of a mob or boat to a player, a mob or a boat within 12 blocks, in place of whoever held it. `remove_leash_any` takes it off. Neither spends or drops a lead: your plugin does that with the items. The instance pulls, breaks, saves and shows the leash as it does one from a player's click ([ADR-3147](../../adr/ADR-3147-mobs-and-boats-hold-leashes.md)).

Give the player in whose name you do it as `by`. The other plugins can then refuse it, as `orewyn:player/leash-entity` or `unleash-entity`. The event names a mob or boat that is to hold the leash, so `holder` cannot be another player then.

```rust
use orewyn::Uuid;
use orewyn::prelude::*;

fn pass_on(ctx: &mut Ctx, led: Uuid, to: Uuid, player: Uuid) -> Result<(), Error> {
    ctx.set_leash_any(led, to, Some(player))
}
```

`leashes_near` lists the leashes whose mob or boat is near a point, whoever tied them, with both ends: UUID, type, feet, velocity, yaw and size. It needs `host:entities/read`.

```rust
use orewyn::Uuid;
use orewyn::prelude::*;

fn led_by(ctx: &Ctx, world: WorldHandle, at: Vec3, player: Uuid) -> Result<usize, Error> {
    let near = ctx.leashes_near(world, at, 16.0)?;
    Ok(near.iter().filter(|l| l.holder.uuid == player).count())
}
```

A leash breaks beyond 12 blocks and pulls beyond 6, less the widths of both ends. `set_leash_lengths_any` gives the leash of a mob or boat other lengths for as long as one holder holds it, at most 64 blocks. Give them before you tie what is further away than 12 blocks. With `None` for the elastic length the instance does not pull, so your plugin can pull as it likes with `push_any`, such as with springs. The lengths are not saved: give them again after a restart ([ADR-4088](../../adr/ADR-4088-plugins-read-leashes-and-set-their-lengths.md)).

A leash that a mob holds is saved with what it holds. A leash that a boat or a player holds is not saved.

### Eyes

`eye_height_any` gives how high the eyes of a player or an entity are above its feet. Add it to the position to aim at the eyes, as vanilla's `eyes` anchor does. You can call it in decide, and it answers what the last tick left ([ADR-0813](../../adr/ADR-0813-plugins-read-eye-heights.md)):

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

fn eyes_of(ctx: &Ctx, target: &Entity) -> Result<Vec3, Error> {
    let up = ctx.eye_height_any(target.uuid)?.unwrap_or(0.0);
    let Vec3 { x, y, z } = target.position;
    Ok(Vec3 { x, y: y + f64::from(up), z })
}
```

| Who | Eye height |
|---|---|
| A standing player | 1.62 |
| A sneaking player who does not fly | 1.27 |
| A swimming, gliding, spinning or crawling player | 0.4 |
| A sleeping player | 0.2 |
| A mob | That of its type and size, such as 1.3 for a cow |

The answer is `None` when nobody has the UUID, for a placed entity that no tick runs, such as an item frame, and for a type whose size the instance does not list, such as a painting. A baby has the size that vanilla gives its type, which is not always half the grown one.

### Riders

`mount_any` seats the first UUID on the second. Each can be a player or an entity ([ADR-0768](../../adr/ADR-0768-plugins-mount-and-dismount-entities.md)), also a minecart, a boat, an armour stand or another placed entity ([ADR-2734](../../adr/ADR-2734-selectors-and-riding-reach-chunk-entities.md)). A selector gives the UUID of each. So does [`placed_entities`](#placed-entities), as a number that you write as 32 hex digits:

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

fn carry(ctx: &mut Ctx, rider: &Entity, vehicle: &Entity) -> Result<(), Error> {
    ctx.mount_any(rider.uuid, vehicle.uuid)
}
```

- A vehicle takes any number of riders. A rider that already rides something gets off it first.
- Nothing happens when the two are in different worlds, when the vehicle is the rider or rides it, or when one of them is dead or a spectator.
- A rider stays until `dismount_any`, until it or its vehicle leaves the world, or until a player sneaks.
- An entity on an entity is saved with it. Other seats are not saved, such as a rider on a player or a cart, or a cart on an entity. A rider that is a cart, a boat or a placed entity stays where it was carried.
- A player on a boat steers it. Nobody steers a minecart, and a rider does not change how it rolls. A cart or a boat that rides something does not move by itself.
- A player raises `orewyn:player/mount` and `orewyn:player/dismount`, and `ctx.riding` names what it sits on. A dismount that a plugin asks for has the reason `Thrown`.

`ctx.riding_any(uuid)` takes a `Uuid` and reads a player or an entity as the last tick left it. It gives a `Seating` with the `world`, the `vehicle` and the `riders` in seat order, or `None` when nobody has the UUID ([ADR-2524](../../adr/ADR-2524-plugins-read-who-rides-what.md)). Use it to answer before you mount, because `mount_any` answers nothing:

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

/// Whether `vehicle` rides `rider`, at any depth.
fn loops(ctx: &mut Ctx, rider: &Entity, vehicle: &Entity) -> Result<bool, Error> {
    let rider = rider.uuid;
    let mut under = Some(vehicle.uuid);
    while let Some(uuid) = under {
        if uuid == rider {
            return Ok(true);
        }
        under = ctx.riding_any(uuid)?.and_then(|seating| seating.vehicle);
    }
    Ok(false)
}
```

`riding_any` also reads a minecart, a boat and a placed entity.

### Read an attribute

`attribute_value_any` gives the value of an attribute with everything on it, `attribute_any` its base value, and `attribute_modifiers_any` the modifiers that plugins added. All answer as the last tick left the player or mob, so a value that you set shows from the next tick, and so does a mob that just appeared.

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

fn healthiest(ctx: &mut Ctx, targets: &[Entity]) -> Result<f64, Error> {
    let mut most: f64 = 0.0;
    for target in targets {
        most = most.max(ctx.attribute_any(target.uuid, "max_health")?);
    }
    Ok(most)
}
```

The base of a mob is what a plugin set, or else what the mob has of its own, such as the `max_health` of its type, or else the default of the attribute. For what else a type has in vanilla, such as the attack damage of a zombie, the provider of its mobs or your plugin sets the base. The instance does not know the `movement_speed` of a mob whose provider gave neither it nor its type one, or the `max_health` of a mob whose type has none, so that call is an error until a plugin sets one. A UUID that no player or mob has is an error too.

### What a mob heeds

The server moves and hurts a mob by these attributes: `max_health`, `movement_speed`, `jump_strength`, `step_height`, `gravity`, `safe_fall_distance` and `fall_damage_multiplier`. A hit reads its `attack_damage`, `armor`, `armor_toughness` and `knockback_resistance` too. It keeps and reads back the others.

- A mob's `movement_speed` changes the pace that its mind chooses by the same part: twice the base is twice as fast.
- `movement_speed` and `jump_strength` count up to 2.
- What you set is saved with the mob's chunk, and is there after it loads again and after a restart ([ADR-2535](../../adr/ADR-2535-changed-attributes-are-saved.md)).


## Player NPCs

`orewyn::npcs::Npc` describes a player entity that no client controls. `ctx.spawn_npc` puts it in a world and needs `host:npcs/write` in `orewyn.toml`. Each plugin numbers its NPCs in each world: spawning a number again moves or changes that NPC, so spawn them whenever the plugin starts.

```rust
use orewyn::prelude::*;

/// A guide who faces west.
fn guide(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let guide = Npc::new("Guide", Vec3::new(2.5, 64.0, 0.5)).facing(90.0, 0.0);
    ctx.spawn_npc(world, 1, &guide)
}
# let _ = guide;
```

- Without a skin the client shows one of its default skins. `Npc::skin(value, signature)` takes the signed `textures` property of a Mojang profile (`https://sessionserver.mojang.com/session/minecraft/profile/<id>?unsigned=false`); a client shows no skin without the signature. Get them from a [profile lookup](#look-up-profiles), or put both strings in the plugin or in its settings.
- A player sees the NPCs of its world within the view distance. They are not in the tab list.
- `ctx.remove_npc(world, number)` takes one away. They also go when the world unloads or the plugin is disabled.
- A hit or a use of an NPC is the event [`orewyn:player/attack` or `interact-entity`](events.md#fights), with an `Entity` target that has your plugin ID and the NPC's number.

The NPC can also be dressed and animated. All of this needs `host:npcs/write`, does nothing for a number with no NPC, and the settings stay when you spawn the number again.

```rust
use orewyn::prelude::*;

/// A guard: armed, with no name tag, in the skin of whoever looks, waving at one player.
fn guard(ctx: &mut Ctx, world: WorldHandle, viewer: PlayerHandle) -> Result<(), Error> {
    let worn = [
        (EquipmentSlot::MainHand, Item::new("iron_sword")),
        (EquipmentSlot::Head, Item::new("iron_helmet")),
    ];
    ctx.equip_npc(world, 1, &worn)?;
    ctx.show_npc_name(world, 1, false)?;
    ctx.npc_viewer_skin(world, 1, true)?;
    ctx.animate_npc(world, 1, NpcAnimation::Swing)?;
    ctx.turn_npc(world, 1, viewer, [90.0, 0.0])
}
# let _ = guard;
```

- `equip_npc` gives all that the NPC holds and wears; an empty list takes everything off.
- `animate_npc` plays `Swing`, `SwingOffHand` or `Hurt` for those who see the NPC.
- `turn_npc` turns it for one viewer only, until the NPC moves or the viewer gets it again. The viewer must already see it.
- `show_npc_name(.., false)` hides the tag. A client hides tags by name, so a player or another NPC with the same name loses its tag too.
- `npc_viewer_skin` shows each viewer the NPC in the viewer's own skin. In offline mode a player has no signed skin and sees the NPC's own.

## NPCs of other kinds

An NPC is a player until `ctx.npc_look` makes it another kind of entity (permission `host:npcs/write`). It still does nothing by itself: it does not walk, age, drop anything or take damage. The look is kept when the number is spawned again, and each call replaces the one before ([ADR-0382](../../adr/ADR-0382-npcs-of-any-entity-kind.md)).

```rust
use orewyn::npcs::{NpcForm, NpcPose};
use orewyn::prelude::*;

/// A farmer at the shop, and a big sleeping cat.
fn village(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ctx.spawn_npc(world, 1, &Npc::new("Shop", Vec3::new(0.5, 64.0, 0.5)))?;
    ctx.npc_look(world, 1, &NpcForm::new("villager").profession("farmer"))?;
    ctx.spawn_npc(world, 2, &Npc::new("Tom", Vec3::new(3.5, 64.0, 0.5)))?;
    let cat = NpcForm::new("cat").variant("siamese").scale(2.0);
    ctx.npc_look(world, 2, &cat.pose(NpcPose::Sleeping))
}
```

| Value | For |
|---|---|
| `scale` (0.0625 to 16) | players and living kinds |
| `pose` | every kind, though not every kind draws every pose |
| `baby` | animals that grow up, villagers, zombies and piglins |
| `variant` | cat, wolf, cow, pig, chicken, frog, zombie nautilus, axolotl, fox, llama, mooshroom, parrot, rabbit, salmon |
| `color`, `sheared` | sheep; `color` also shulker and horse, `sheared` also bogged |
| `markings` | horse |
| `tamed`, `sitting`, `collar_color`, `sleeping` | wolf, cat and parrot (`tamed`, `sitting`), nautilus and zombie nautilus (`tamed`), wolf and cat (`collar_color`), fox (`sitting`, `sleeping`), panda (`sitting`) |
| `crouching`, `interested`, `pouncing`, `faceplanted` | fox |
| `profession`, `villager_type`, `level` | villager and zombie villager |
| `size` | slime, magma cube, sulfur cube, phantom |
| `charged`, `pumpkin` | creeper, snow golem |
| `standing` | polar bear |
| `aggressive`, `charging_crossbow`, `spell`, `celebrating`, `dancing`, `drinking`, `charging` | monsters ([which](mob-providers.md#looks)) |
| `resting` | bat |
| `eating`, `rolling`, `sneezing`, `on_back` | panda |
| `small`, `arms`, `no_base_plate` | armor stand |
| `block`, `display` | falling block; display, interaction and item entities |

A value that the kind does not have is refused with a message that names both. A kind that is no player shows the NPC's name as its custom name and ignores the skin. Hits and uses name the kind.

## Hiding players, NPCs and entities

A plugin decides who sees a player, one of its NPCs or one of its entities. A hidden one leaves the viewer's world as if it went out of range, and comes back when the plugin shows it again.

```rust
use orewyn::prelude::*;

/// An admin vanishes, and one NPC belongs to one player alone.
fn set_up(ctx: &mut Ctx, admin: PlayerHandle, owner: PlayerHandle, world: WorldHandle) -> Result<(), Error> {
    ctx.hide_player_from_all(admin, true)?;
    ctx.hide_npc_from_all(world, 1)?;
    ctx.show_npc(world, 1, owner)
}
```

| What | Calls | Permission |
|---|---|---|
| A player | `hide_player`, `show_player`, `hide_player_from_all`, `show_player_to_all` | `host:display/write` |
| An NPC | `hide_npc`, `show_npc`, `hide_npc_from_all`, `show_npc_to_all` | `host:npcs/write` |
| An entity | `hide_entity`, `show_entity`, `hide_entity_from_all`, `show_entity_to_all` | `host:entities/write` |

The last argument of the player calls that hide, `unlist`, takes the tab entry too. `..._from_all` also covers those who join later, and `show_...` for one viewer makes an exception to it.

A rule lasts, also across reconnects, until the plugin shows the thing again or stops. It is not saved. A viewer does not see what any plugin hides. An unlisted player is also left out of that viewer's `/list`, its count, its command suggestions and its `waypoint list`; the console and RCON still name everyone. A player unlisted with `hide_player_from_all`, whatever single viewers are shown, is also left out of the server list ping, its sample and online count, and of Query, whose full answer is up to 5 seconds old. A plugin hides at most 4096 things. Chat, join and death messages and sounds at a place are not hidden.

## Outlines

A plugin gives a player, one of its NPCs or one of its entities a glowing outline that only the viewers it chooses see, in one of the 16 chat colours.

```rust
use orewyn::prelude::*;

/// One seeker sees the hider in red, and everyone sees the quest NPC in gold.
fn mark(ctx: &mut Ctx, seeker: PlayerHandle, hider: PlayerHandle, world: WorldHandle) -> Result<(), Error> {
    ctx.outline_player(seeker, hider, "red")?;
    ctx.outline_npc_for_all(world, 1, "gold")
}
```

| What | Calls | Permission |
|---|---|---|
| A player | `outline_player`, `clear_player_outline`, `outline_player_for_all`, `clear_player_outline_for_all` | `host:display/write` |
| An NPC | `outline_npc`, `clear_npc_outline`, `outline_npc_for_all`, `clear_npc_outline_for_all` | `host:npcs/write` |
| An entity | `outline_entity`, `clear_entity_outline`, `outline_entity_for_all`, `clear_entity_outline_for_all` | `host:entities/write` |

`..._for_all` also covers those who join later, and a call for one viewer makes an exception to it. A rule lasts until the plugin ends it or stops; among plugins the last call wins.

The glowing effect, the stance and the team of the entity stay. The client takes the colour of an outline from the team, so the colour of the name changes with it; the prefix and suffix that a plugin's team gives stay. A client has one colour for each name, so an NPC with the name of a player shares it. A viewer gets no outline of what is hidden from it, and nobody is outlined for itself.

## Other gear on a player

A plugin shows chosen viewers other items in a player's hands and armour slots than the player has: team armour, a disguise, or no armour at all ([ADR-3727](../../adr/ADR-3727-plugins-show-viewers-other-gear-on-a-player.md)).

```rust
use orewyn::prelude::*;

/// The enemy sees a red block on the player's head and no chestplate.
fn disguise(ctx: &mut Ctx, enemy: PlayerHandle, player: PlayerHandle) -> Result<(), Error> {
    let worn = [
        (EquipmentSlot::Head, Some(Item::new("red_wool"))),
        (EquipmentSlot::Chest, None),
    ];
    ctx.show_player_gear(enemy, player, &worn)
}
```

| What | Calls | Permission |
|---|---|---|
| A player's gear | `show_player_gear`, `clear_player_gear`, `show_player_gear_for_all`, `clear_player_gear_for_all` | `host:display/write` |

The slots are the main hand, off hand, feet, legs, chest and head. A slot with `None` shows as empty, and a slot that a call leaves out keeps what the plugin said of it before. `clear_player_gear` shows one viewer the real items again, in all slots. `..._for_all` also covers those who join later, and a call for one viewer makes an exception to it. A rule lasts, also across reconnects, until the plugin clears it or stops; among plugins the last call for a slot wins.

Only what viewers see changes. The inventory, the armour value and what the player itself sees stay. The viewer's client never gets the real item of a covered slot. A plugin dresses at most 4096 players.

## Disguises

A plugin lets the viewers that it chooses see a player as another entity, for prop hunt and similar games.

```rust
use orewyn::npcs::NpcForm;
use orewyn::prelude::*;

/// Everyone sees the hider as a cow, but the seeker sees a sheep.
fn hide(ctx: &mut Ctx, seeker: PlayerHandle, hider: PlayerHandle) -> Result<(), Error> {
    ctx.disguise_player_for_all(hider, &NpcForm::new("cow"))?;
    ctx.disguise_player(seeker, hider, &NpcForm::new("sheep").color("pink"))
}
```

The calls are `disguise_player`, `clear_player_disguise`, `disguise_player_for_all` and `clear_player_disguise_for_all`, with the permission `host:display/write`. The look is an `NpcForm`, as for [`npc_look`](../../reference/contracts.md). An ender dragon is refused.

The viewer sees the disguise move, turn, sneak and swing with the player, and what it hits or uses is the player. The player's own client, its health, hitbox and reach stay as they are. A disguise lasts until the plugin ends it or stops, or the player leaves. Among plugins the last call wins.

- The client picks with the box of the kind. The instance checks reach against the box of the player.
- A client cannot click some kinds, such as an item, a display or an experience orb, so nobody can hit a player who looks like one.
- A kind that is not alive has no arm, equipment or scale.
- The tab list entry and the locator bar stay. Take them away with the calls for [hiding](#hiding-players-npcs-and-entities) and the tab list.
- The disguise has no name above its head, and plugin teams do not reach it.

## Rays

With the permission `host:rays/read` (a `world-plugin` or `stateful-world-plugin` crate), a plugin asks what a line meets first: for a gun, a wand, a line of sight or "the block I look at". The answer comes in the call, also in a decide handler ([ADR-0370](../../adr/ADR-0370-plugins-trace-rays-in-the-call.md)).

```rust
use orewyn::prelude::*;
use orewyn::rays::{Ray, RayHit};

fn shoot(ctx: &mut Ctx, world: WorldHandle, eye: Vec3, end: Vec3) -> Result<(), Error> {
    let glass = ctx.block_state("minecraft:glass")?;
    let mut shot = Ray::new(eye, end).and_entities();
    if let Some(blocks) = &mut shot.blocks {
        blocks.through.push(glass.0); // the shot passes glass
    }
    match ctx.trace(world, &[shot])?.pop().flatten() {
        Some(RayHit::Entity(hit)) => ctx.info(format!("hit a {}", hit.kind)),
        Some(RayHit::Block(hit)) => ctx.info(format!("{:?} {:?}", hit.pos, hit.face)),
        None => {}
    }
    Ok(())
}
```

`orewyn::rays::player_of(&hit)` gives the `PlayerHandle` of a player who is hit.

- `Ray::blocks` names the shape (`Outline`, the default, is what the crosshair meets; `Collision` is what stops an entity), the fluids (`None`, `Sources`, `Any`) and the block states that the ray passes. `None` passes all blocks.
- `Ray::entities` widens each box by `margin`, and filters by entity type (`kinds`) and UUID (`skip`). Spectators and dead players are never hit, and neither are displays. Dropped items and experience orbs are hit only when `kinds` names them, as vanilla never picks them. Each of `through`, `kinds` and `skip` holds at most 64 entries.
- A ray passes a chunk that is not loaded, and fetched chunks too. Entities and players are where the last tick left them, so one that this call spawns is not there yet.
- A call takes at most 4096 rays, which cross at most 65536 blocks together. Trace all rays of a tick in one call.
- Plants that vanilla draws off centre (flowers, grasses, bamboo) are hit in the middle of their block. A block ray needs `physics` in the world. In a harness test, `Scenario::physics()` gives the worlds `vanilla:physics`.

## Particles

`ctx.particle(player, name, at, spread, count)` shows a particle that takes no options.

`ctx.particle_burst(player, &particle, at, spread, speed, count)` sends what vanilla's `/particle` sends: one packet of a `Particle` with its options. Up to 16384 particles spread around `at` and each flies off with at most `speed`. A `count` of 0 shows one particle that flies the way of `spread`. `Particle::forced` is the `force` mode: the client shows the particle from far away and with low particle settings. The call reaches the player wherever they are, so to copy vanilla's viewer range, send to players within 32 blocks, or 512 when forced ([ADR-0756](../../adr/ADR-0756-plugins-send-a-particle-burst.md)).

```rust
use orewyn::particles::Particle;
use orewyn::prelude::*;
use orewyn::text::Rgb;

fn burst(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let dust = Particle::dust(Rgb(0x33, 0xcc, 0xff), 1.0).forced();
    ctx.particle_burst(player, &dust, [0.5, 65.0, 0.5], [0.3, 0.3, 0.3], 0.1, 50)
}
# let _ = burst;
```

For velocities of their own and many particles in one call, put them in an `orewyn::particles::Frame` and show it with `ctx.show` (permission `host:display/write`, [ADR-0205](../../adr/ADR-0205-particle-batches.md)).

```rust
use orewyn::particles::{Frame, Particle};
use orewyn::prelude::*;
use orewyn::text::Rgb;

fn spark(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let mut frame = Frame::new();
    let dust = Particle::dust(Rgb(0x33, 0xcc, 0xff), 1.0);
    frame.push(&dust, Vec3::new(0.5, 65.0, 0.5), Vec3::default());
    ctx.show(player, &frame)
}
# let _ = spark;
```

A frame holds at most 8192 dots and 64 different particles; `Frame::dropped` counts the rest.

## Formatted text

`orewyn::text` builds the SDK's `Text`. Colours are the sixteen names or hex (`#ff8800`). The status ping's MOTD, `ctx.tell`, `ctx.title`, `ctx.action_bar`, `ctx.boss_bar` and `ctx.sidebar` take a `Text`, and the calls of `Ctx` among them also a plain string. [Cooper](https://github.com/orewyn/cooper) reads it from tags and `&` codes.

## Clicks, hovers, translations and fonts

A `Text` can also act on a click, show something on hover, be translated by the client, name a key binding, and set a font and a shadow colour ([ADR-0356](../../adr/ADR-0356-rich-text-parts.md)). Each call below sets its part on every span that has none yet, as `color` does. The texts of events carry the parts too, such as the MOTD, a chat format and the reason of a refused login, and a reaction reads them ([ADR-0438](../../adr/ADR-0438-parts-in-event-texts.md)).

```rust
use orewyn::text::{Rgb, Text};

let line = Text::plain("[Home]")
    .run_command("/home")
    .hover(Text::plain("Go home"))
    .then(Text::plain(" [Site]").open_url("https://example.org"))
    .then(Text::plain(" [Prize]").hover_item("diamond", 3))
    .then(Text::translate("death.attack.lava", [Text::plain("Ann")]))
    .then(Text::keybind("key.jump"))
    .then(Text::plain("small").font("uniform").shadow(Rgb(0, 0, 0), 128));
assert_eq!(line.0.len(), 6);
```

| Method | What the client does |
|---|---|
| `run_command`, `suggest_command` | A click sends the command, after asking when it needs an operator level, or puts it into the chat field |
| `on_click` | A click tells your plugin, without a command ([events](events.md#clicks-in-messages)) |
| `open_url`, `copy_to_clipboard` | A click asks to open an `http` or `https` address, or copies |
| `hover`, `hover_item` | The mouse shows a text, or an item's tooltip |
| `Text::translate`, `Text::keybind` | The words are a translation key with arguments, or the player's key for a binding |
| `insertion` | A shift-click puts the words into the chat field |
| `font`, `shadow` | The font, and the colour of the shadow |

Messages, the action bar, titles, boss bars, the scoreboard, the tab list, kick reasons of `Ctx::kick`, menu and dialog texts and item names carry these parts. The host refuses a part that the client cannot read, such as another kind of address or an item that does not exist. The texts of `orewyn:status`, which events use for the MOTD, chat formats and kick messages, carry colours and styles only. Item names and lore are not checked by the host, as for other item components.
