# Events

Preview: this API can still change.

An event is something the server raises: a server list request, a login, a join, a player entering or leaving a world, or an event that another plugin defines. A plugin subscribes in two places: the manifest and a handler method.

```toml
# orewyn.toml
[plugin.events."orewyn:status/ping"]
sets = ["motd"]
```

```rust,ignore
// test/plugins/motd/src/lib.rs
#[orewyn::on("orewyn:status/ping")]
fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
```

The macro checks, at compile time, that the event is in the manifest, that the method's event type matches the ID, and that the decisions you make are ones the event allows.

## Decisions

A decision is a change to the event's outcome: set a field (`set_motd`), transform one with steps, cancel the event. Each event has its own builder, `Decisions<E>`, so a ping has no `cancel`. The fields are the ones in the [events reference](../../reference/events.md); the builders are generated from the same table, and a test compares them with the sidecar so they cannot drift.

```rust
use orewyn::prelude::*;

fn motd(pings: u32) -> Decisions<StatusPing> {
    Decisions::new().set_motd(text!("Ping {}", pings).color("gold"))
}
# let _ = motd(1);
```

## Reactions and world events

`#[orewyn::react]` handles an event after the decisions are made, without deciding. `#[orewyn::on_world]` handles `orewyn:world/player-entered`, `player-left`, [`permissions-wanted`](data.md#permissions-of-players), `reset`, `entity-spawned`, `entity-removed` and the [events of worlds and chunks](#worlds-and-chunks). Boats raise the entity events too. The entity events have no player: `event.entity` holds the type, the position, the `uuid` and, for an entity that a plugin spawned, that plugin's ID and number ([entities](data.md#entities-of-a-plugin)). `#[orewyn::tick]` runs a system each tick.

## Worlds and chunks

| Event | Raised when |
|---|---|
| `orewyn:world/loaded` | A world loaded: each configured one at the start, and each temporary one |
| `orewyn:world/unloaded` | A temporary world unloads |
| `orewyn:world/chunk-loaded` | A chunk is ready to play in |
| `orewyn:world/chunk-unloaded` | A ready chunk left memory |
| `orewyn:world/chunk-generated` | The generator finished a new chunk, before its `chunk-loaded` |

None has a player. `event.world` names the world, and a chunk event has the chunk in `event.chunk`, a `ChunkPos`. Keep such a handler cheap: a player who joins loads hundreds of chunks. A `reset` or a world unload raises no `chunk-unloaded`; handle `reset` and `unloaded` for those.

```rust
# use orewyn::prelude::*;
# struct Chunks;
# #[orewyn::handlers]
# impl Chunks {
#[orewyn::on_world("orewyn:world/chunk-generated")]
fn generated(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
    if let Some(ChunkPos { x, z }) = event.chunk {
        ctx.info(format!("new chunk {x} {z} in {}", event.world));
    }
}
# }
```

`ctx.keep_chunk(world, [x, z])` keeps a chunk loaded and ticking with nobody near it, from the end of the tick, and `ctx.release_chunk` lets it go. Both need `host:worlds/manage`. A plugin holds at most 256 chunks over all worlds; they are not saved ([ADR-0368](../../adr/ADR-0368-world-and-chunk-events.md)).

`ctx.add_forced_chunk(world, [x, z])` and `ctx.remove_forced_chunk` force load a chunk as `/forceload` does, and need `host:worlds/manage`. `ctx.forced_chunks(world)` lists them and needs `host:worlds/read`. A forced chunk is saved with the world, has no limit and stays when the plugin is turned off ([ADR-0812](../../adr/ADR-0812-plugins-force-load-chunks.md)).

## The tick

The tick is the event `orewyn:instance/tick`. `#[orewyn::tick]` subscribes to it and runs for it. There is nothing to decide. A plugin without the subscription is not called for the tick, even when its manifest has a query. Its queries are there in each call that it does get.

A tick system that has nothing to do without players can sleep while nobody is online. Say so in the manifest:

```toml
[plugin.events."orewyn:instance/tick"]
when = "players-online"
```

The plugin then hears the tick while a player is online. While nobody is online, it hears it only in a tick in which it is called for something else, such as an event, a message or a timer, so that it can finish the work that the call left. The ticks that it sleeps through are not counted ([ADR-4111](../../adr/ADR-4111-a-subscription-to-the-tick-can-sleep-while-nobody-is-online.md)).

`ctx.tick()` is the number of the tick. `ctx.elapsed_ticks()` is how many ticks the event stands for: 1, or more when the plugin was behind, for example after a [pause](../plugins.md#a-plugin-that-keeps-trapping). Missed ticks do not queue up, so a system that counts time adds `ctx.elapsed_ticks()` and not 1.

```rust
# use orewyn::prelude::*;
# #[orewyn::plugin]
# struct Clock { ticks: u64 }
# #[orewyn::handlers]
# impl Clock {
#[orewyn::tick]
fn count(&mut self, ctx: &mut Ctx) {
    self.ticks += u64::from(ctx.elapsed_ticks());
}
# }
```

The system runs after the other events of the tick, so it sees what your handlers kept in `self`.

## Many players at once

Each host call costs the tick some time. A system that does the same for every player asks and writes for all of them in one call:

| One player | All players at once | Permission |
|---|---|---|
| `ctx.stance(player)` | `ctx.stances(&players)` | `host:clients/read` |
| `ctx.bed(player)` | `ctx.beds(&players)` | `host:players/state` |
| `ctx.add_statistic(..)` | `ctx.add_statistics(&changes)` | `host:progress/write` |

Use these in a `#[orewyn::tick]` system, and for what many events of one tick ask for: a reaction keeps what happened, and the tick handles it all together. In a handler for one player, keep the calls for one player. Each result is the same as from the calls for one player, in the order of the list. `stances` and `beds` fail as a whole on a stale handle, so drop a player at `orewyn:world/player-left`. `add_statistics` applies every change that it can and then reports the first refused one ([ADR-4074](../../adr/ADR-4074-one-host-call-for-many-players.md)).

```rust
# use orewyn::prelude::*;
fn sneak_time(ctx: &mut Ctx) -> Result<(), Error> {
    let players = ctx.online_players()?;
    let stances = ctx.stances(&players)?;
    let changes: Vec<_> = players
        .iter()
        .zip(stances)
        .filter(|(_, stance)| stance.sneaking)
        .map(|(&player, _)| StatisticAdd {
            player,
            kind: StatKind::Custom,
            key: "minecraft:sneak_time",
            amount: 1,
        })
        .collect();
    ctx.add_statistics(&changes)
}
# let _ = sneak_time;
```

## Timers

A `world-plugin` or `stateful-world-plugin` crate with `host:schedule/timers` in `[plugin.permissions] request` runs code later or on a repeat. `ctx.after(name, ticks)` runs the timer handler once, `ticks` ticks from now; `ctx.every(name, ticks)` runs it every `ticks` ticks until it is cancelled; `ctx.cancel(name)` cancels one and returns `false` when nothing was pending. No decide handler may call them. The handler is a method of the `#[orewyn::handlers]` block, `#[orewyn::timer] fn timer(&mut self, ctx: &mut Ctx, name: &str)`, and it gets every timer that is due for the copy.

The name identifies a timer and carries its data, such as `respawn:7`. Scheduling a name again replaces it, so a timer scheduled in `#[orewyn::start]` does not pile up after a reload or a trap: `after` starts its delay again, and `every` at the same period keeps its ticks.

```rust
use orewyn::prelude::*;

fn schedule(ctx: &mut Ctx, team: u32) -> Result<(), Error> {
    ctx.after(&format!("respawn:{team}"), 100)?;
    ctx.every("announce", 1200)
}

fn run(name: &str) {
    if let Some(team) = name.strip_prefix("respawn:") {
        // respawn that team
        let _ = team;
    }
}
# let _ = (schedule, run);
```

`ticks` is at least 1, a name at most 256 bytes, and a plugin has at most 1024 pending timers.

A timer belongs to the plugin, so its name must say which world or player it is about ([worlds](scopes.md#timers)). The host keeps it, so it survives a [reload](reload.md) and a trap with no hooks; new code must understand the old names. A plugin with nothing due is not called, unlike one that hears [the tick](#the-tick), which is called every tick. A timer is dropped when the plugin is disabled or removed. It is not kept across an instance restart.

## Views

All reads of one handler come from one view of the instance: blocks, players, entities, world settings, the settings files of the plugin and the facts about the instance, as the kernel last published them. A write is sent at once and applied at the next point where the tick takes changes in, which is after the call for a call that the tick waits for. It does not show in the handler that made it. To read it, call `ctx.after_applied("name")` (permission `host:schedule/timers`): the timer handler gets `name` once a view shows the change.

With the permission `host:views/read`, `ctx.view_number()` says which view a handler reads, and `ctx.move_to_latest_view()` moves it to the newest. `ctx.keep_view("lost")` keeps the view for the handlers that follow, until `move_to_latest_view`. A kept view that alone holds more than `plugin-limits.view-memory-mib` of chunks, counting only what the newest view does not share, is taken away, and the timer handler gets `lost`. Handles of players who left stop working, also in a kept view. The database of the plugin and the values that it stores on players are not part of a view: they are read as they are now.

## Loot tables

A `world-plugin` or `stateful-world-plugin` crate with `host:loot/write` adds and changes vanilla's loot tables. React to `orewyn:loot/load`, which the server raises in the first tick and after each reload.

```rust
use orewyn::events::{LootLoad, Reaction};
use orewyn::prelude::*;

fn load(ctx: &mut Ctx, _event: &Reaction<'_, LootLoad>) -> Result<(), Error> {
    let pool = r#"{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:emerald"}]}"#;
    ctx.add_loot_pool("minecraft:chests/simple_dungeon", "emeralds", pool)
}
# let _ = load;
```

`ctx.set_loot_table(table, json)` adds or replaces a table, `ctx.vanilla_loot_table(table)` reads the table under your edits (that of the [data packs](../worlds.md#data-packs), else vanilla's), and `ctx.roll_loot(table, seed)` rolls one without a tool, entity or place. The server keeps each plugin's edits apart: two plugins that add pools both keep theirs, and of two that replace one table, the plugin whose ID sorts last wins. A reload drops the edits of the plugin. The game itself rolls the tables of containers when they are first opened, and of broken blocks.

`ctx.roll_loot_with(world, table, &context)` rolls with vanilla's loot context. `LootContext` holds the broken `block`, the `tool`, the dead `mob` (`LootMob`), its `killer`, `direct` and `damage`, the place `at` (for its biome), `by_player`, `luck`, `explosion_radius` and `seed`. A condition that asks for a fact you leave out is false. The seed 0 draws from random sequences of your plugin, apart from those of the game. The answer is the stacks and nothing appears in the world, so drop them with `ctx.spawn_item` or hand them out. The host does not read the block entity or the mob in the world: you give the facts.

```rust
use orewyn::prelude::*;

/// Drops what stone gives to a pickaxe.
fn mine(ctx: &mut Ctx, world: WorldHandle, at: Vec3) -> Result<(), Error> {
    let pickaxe = Item::new("iron_pickaxe");
    let context = LootContext {
        block: Some(ctx.block_state("minecraft:stone")?),
        tool: Some(&pickaxe),
        by_player: true,
        ..LootContext::default()
    };
    for stack in ctx.roll_loot_with(world, "minecraft:blocks/stone", &context)? {
        ctx.spawn_item(world, at, [0.0, 0.2, 0.0], &stack, 10)?;
    }
    Ok(())
}
# let _ = mine;
```

## Recipes

A `world-plugin` or `stateful-world-plugin` crate with `host:recipes/write` adds recipes and removes vanilla ones. React to `orewyn:recipe/load`, raised like `orewyn:loot/load`.

```rust
use orewyn::events::{Reaction, RecipeLoad};
use orewyn::prelude::*;

fn load(ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) -> Result<(), Error> {
    ctx.remove_recipe("minecraft:oak_planks")?;
    let recipe = r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:dirt"],
        "result":{"id":"minecraft:diamond","components":{"minecraft:custom_name":"Prize"}}}"#;
    ctx.add_recipe("my_plugin:prize", recipe)
}
# let _ = load;
```

The instance has only the recipes of data packs and those that plugins add. A plugin with `host:recipes/write` turns on vanilla's recipes by kind: `crafting` (every type of the crafting grid, dyeing and repairing included), `stonecutting`, `smelting`, `blasting`, `smoking` or `campfire_cooking`:

```rust
use orewyn::events::{Reaction, RecipeLoad};
use orewyn::prelude::*;

fn load(ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) -> Result<(), Error> {
    ctx.turn_on_vanilla_recipes("crafting")?;
    ctx.turn_on_vanilla_recipes("stonecutting")
}
# let _ = load;
```

They stay vanilla's recipes: `ctx.remove_recipe` of any plugin hides one, and a recipe added under the same ID replaces it. A kind is on while at least one plugin has it on. Smithing and brewing recipes cannot be turned on; the plugin that claims the station holds them ([stations](blocks.md)).

A plugin that claims a furnace turns on the cooking kinds and answers `#[orewyn::smelt]` with `ctx.cooking_recipe`. A take from the furnace then raises `orewyn:player/used-recipe` with the name of the recipe, and the recipe book holds it. Orewyn knows the recipe by the input, the result and the experience, so the answer must keep the last two. The time can differ.

The JSON is vanilla's data pack form. The types are `crafting_shaped`, `crafting_shapeless`, `smelting`, `blasting`, `smoking`, `campfire_cooking`, `stonecutting` and `smithing_transform` (vanilla's `smithing_trim` recipes can be removed, not added). A crafting, cooking or smithing recipe of a plugin wins over vanilla's for the same items. Adding a vanilla recipe's ID replaces it. The server keeps each plugin's edits apart and drops them when the plugin is reloaded or turned off. An edit applies after the plugin calls of its tick.

### Results that depend on the items

A recipe of `ctx.add_recipe` has a fixed result. Where the result depends on the items, name them in `crafting` and answer with `#[orewyn::craft]`. The crate needs the `block-plugin` feature, and the manifest the permissions `host:recipes/write` and `host:log/write`:

```toml
[[plugin]]
id = "acme:copies"
version = "1.0.0"
crafting = ["minecraft:paper"]

[plugin.permissions]
request = ["host:log/write", "host:recipes/write"]
```

```rust
use orewyn::prelude::*;
use orewyn::recipe::Crafted;

/// Paper and a named item make an emerald of that name. The named item stays.
fn copy(grid: &[Option<Item>]) -> Option<Crafted> {
    let (cell, item, name) = (0..).zip(grid).find_map(|(cell, item)| {
        let item = item.as_ref()?;
        Some((cell, item, item.get("minecraft:custom_name")?))
    })?;
    Some(Crafted {
        becomes: Item::new("minecraft:emerald").component("minecraft:custom_name", name.clone()),
        remainders: [(cell, item.clone())].into(),
    })
}
# let _ = copy;
```

The method that `#[orewyn::craft]` marks returns this. It takes `&mut self`, `&mut Ctx`, `&mut Level<'_>` and the grid, `&[Option<Item>]`.

`grid` has 4 cells or 9, row by row from the top left, with one of each item. The server asks when no recipe takes the items and one of them is named. It does so in the player's own grid, at a crafting table and in a crafter. A take uses up one item of each filled cell. Only what `remainders` names stays, so name the bucket of a milk bucket too. An answer that leaves an item in an empty cell makes nothing. The same items must give the same answer.

A plugin with `host:recipes/read` asks what these recipes make of one item:

```rust
use orewyn::prelude::*;
use orewyn::recipe::Cooker;

fn cooks(ctx: &mut Ctx) -> Result<bool, Error> {
    Ok(ctx.cooking_recipe(Cooker::Campfire, "minecraft:potato")?.is_some())
}
# let _ = cooks;
```

The answer has the recipes of all plugins, and those of data packs, without the ones that a plugin removed. A plugin that claims a station uses it for the recipes that other plugins added ([stations](blocks.md)). Only cooking recipes can be asked for.

## Advancements

A `world-plugin` or `stateful-world-plugin` crate with `host:advancements/write` adds advancements of its own. React to `orewyn:advancement/load`, which the server raises in the first tick and after each reload. The JSON is that of a data pack, and an advancement completes from the same deeds as vanilla's.

```rust
use orewyn::events::{AdvancementLoad, Reaction};
use orewyn::prelude::*;

fn load(ctx: &mut Ctx, _event: &Reaction<'_, AdvancementLoad>) -> Result<(), Error> {
    let stick = r#"{
        "display": {"icon": {"id": "minecraft:stick"}, "title": "A stick", "description": "Hold a stick"},
        "criteria": {"stick": {"trigger": "minecraft:inventory_changed",
                               "conditions": {"items": [{"items": "minecraft:stick"}]}}},
        "rewards": {"experience": 5, "function": "example:cheer"}
    }"#;
    ctx.add_advancement("example:stick", stick)
}
# let _ = load;
```

Orewyn holds none of vanilla's advancements, so a plugin may add under `minecraft:` too, up to 4096, and so bring vanilla's tree. A player's saved progress is kept by name. Outside `minecraft:` a plugin keeps at most 1024 advancements. A title or description is a string, or a component of `text` or `translate` with a colour, styles, `with` and `extra`; hover and click events are refused. A `parent` may be vanilla's or another plugin's; an advancement whose parent nobody adds is left out. Of two plugins that add one name, the one whose ID sorts last wins. Under `minecraft:`, a [data pack](../worlds.md#data-packs) wins over every plugin: if a pack gives a name, or its filter hides vanilla's advancement of that name, `add_advancement` succeeds but the plugin's one does not show. It shows again after a reload that takes the pack away. Players keep their progress when a plugin is reloaded or turned off.

`experience`, `recipes` and `loot` rewards are given by the server, the loot from your own tables too. A `function` reward runs the function of a [data pack](../worlds.md#data-packs) that has the name, and raises `orewyn:advancement/reward`, so that a plugin can give it code of its own. React to the event, and check the name, since each plugin that reacts gets every one:

```rust
use orewyn::events::{AdvancementReward, Reaction};
use orewyn::prelude::*;

fn reward(ctx: &mut Ctx, event: &Reaction<'_, AdvancementReward>) -> Result<(), Error> {
    if event.event.function == "example:cheer" {
        ctx.tell(event.event.player, "Well done")?;
    }
    Ok(())
}
# let _ = reward;
```

### List the advancements

With `host:advancements/read` a plugin lists every advancement that the server awards: vanilla's and those of plugins. `ctx.advancements()` gives them in the order of their IDs, each with `id`, `parent` (`None` for the top of a tree) and the names of its `criteria`. Decide may call it. The list is long, so ask when you need it, not each tick.

For `advancement grant ... from`, take one advancement and everything below it, and grant each:

```rust
# use orewyn::prelude::*;
fn grant_from(ctx: &mut Ctx, player: PlayerHandle, from: &str) -> Result<(), Error> {
    let all = ctx.advancements()?;
    let mut found = vec![from.to_owned()];
    let mut next = 0;
    while let Some(parent) = found.get(next).cloned() {
        let children = all.iter().filter(|a| a.parent.as_deref() == Some(parent.as_str()));
        found.extend(children.map(|a| a.id.clone()));
        next += 1;
    }
    found.iter().try_for_each(|id| ctx.grant_advancement(player, id))
}
# let _ = grant_from;
```

`until` follows `parent` upwards, `through` does both, and `everything` takes the whole list.

## A player's progress and toasts

With `host:progress/read` a plugin reads how far a player is, and with `host:progress/write` it changes that. Both need a `world-plugin` or `stateful-world-plugin` crate. Changes apply after the plugin calls of the tick.

```rust
# use orewyn::prelude::*;
# fn progress(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
if !ctx.advancement(player, "minecraft:story/root")?.done {
    ctx.grant_advancement(player, "minecraft:story/root")?;
}
let jumps = ctx.statistic(player, StatKind::Custom, "minecraft:jump")?;
ctx.set_statistic(player, StatKind::Custom, "minecraft:jump", jumps + 1)?;
ctx.show_toast(player, "minecraft:diamond", "Well done", Frame::Goal)?;
ctx.give_recipe(player, "minecraft:chest")?;
# Ok(())
# }
# let _ = progress;
```

`grant_criterion` and `revoke_criterion` work on one criterion, `revoke_advancement` on all. A statistic is one that vanilla has: a kind and a block, item, entity type or custom statistic.

A plugin that runs a thrown eye of ender tells the advancements of it with `raise_used_ender_eye` and the place that the eye flies towards. A `minecraft:used_ender_eye` criterion then matches as in vanilla: its `distance`, a number or `min` and `max`, is measured on the ground from the player to that place.

```rust
# use orewyn::prelude::*;
# fn thrown(ctx: &mut Ctx, player: PlayerHandle, stronghold: BlockPos) -> Result<(), Error> {
ctx.raise_used_ender_eye(player, stronghold)?;
# Ok(())
# }
# let _ = thrown;
```

A plugin whose mobs take, fetch, bring or are given items tells the advancements of it too (permission `host:progress/write`). Each call takes the player and the stack, and criteria then match as in vanilla, on the `item` and on the mob: its type, `is_baby`, its variant and what it wears.

| Call | Trigger | When your plugin calls it |
|---|---|---|
| `raise_player_interacted_with_entity` | `player_interacted_with_entity` | It answered a player's use of an item on a mob. Give the stack as it was before the use |
| `raise_thrown_item_picked_up_by_entity` | `thrown_item_picked_up_by_entity` | Its mob picked up an item that the player threw |
| `raise_thrown_item_picked_up_by_player` | `thrown_item_picked_up_by_player` | The player picked up an item that its mob threw to them |
| `raise_allay_drop_item_on_block` | `allay_drop_item_on_block` | Its allay dropped an item of the player at a block, such as a note block. The criterion sees the block, and the item as its tool |

```rust
# use orewyn::prelude::*;
# fn fed(ctx: &mut Ctx, player: PlayerHandle, sniffer: orewyn::Uuid) -> Result<(), Error> {
ctx.raise_player_interacted_with_entity(player, sniffer, &Item::new("torchflower_seeds"))?;
# Ok(())
# }
# let _ = fed;
```

A plugin that runs what vanilla would tells the advancements of it in the same way (permission `host:progress/write`):

| Call | Trigger | What you pass |
|---|---|---|
| `raise_hero_of_the_village` | `hero_of_the_village` | Nothing more than the player. Call it for each hero of a won raid |
| `raise_voluntary_exile` | `voluntary_exile` | Nothing more than the player |
| `raise_cured_zombie_villager` | `cured_zombie_villager` | The UUIDs of the zombie and the villager, while both are in the player's world |
| `raise_bee_nest_destroyed` | `bee_nest_destroyed` | The block state, the tool, or `None` for a bare hand, and the number of bees |
| `raise_kill_mob_near_sculk_catalyst` | `kill_mob_near_sculk_catalyst` | The UUID of the dead mob, within a second of its death. Only a mob that a player killed counts |
| `raise_crafter_recipe_crafted` | `crafter_recipe_crafted` | The recipe's ID and the ingredients |

```rust
# use orewyn::prelude::*;
# fn harvested(ctx: &mut Ctx, player: PlayerHandle, tool: &Item) -> Result<(), Error> {
ctx.raise_bee_nest_destroyed(player, "minecraft:bee_nest", Some(tool), 3)?;
# Ok(())
# }
# let _ = harvested;
```

| Event | Raised |
|---|---|
| `orewyn:advancement/done` | For every completion, by play or by a grant, recipe advancements too. A cancel stops the chat message; the rewards are given all the same |
| `orewyn:advancement/revoke` | When a plugin revoked something that the player had |
| `orewyn:statistic/change` | For each change, with the new value and what was added. Distances and counters of time raise nothing |

`ctx.give_recipe` and `ctx.take_recipe` unlock and lock a recipe of the player's recipe book, and `*` means every one, as for vanilla's `recipe` command. The book shows the crafting, smelting, blasting and smoking recipes, those of plugins too; any other name is an error. A plugin's new recipe can be given from the tick after `ctx.add_recipe`. The book is saved with the player, and each new unlock counts for `minecraft:recipe_unlocked` criteria. With `limited_crafting`, a player crafts only what is unlocked.

## Health, food, effects and movement

With `host:players/state` a plugin reads a player, and with `host:players/change` it changes one (a `world-plugin` or `stateful-world-plugin` crate). A change applies after the plugin calls of the tick, so a read in the same tick still sees the old value, and it does nothing to a player who is dead.

| Call | What it does |
|---|---|
| `ctx.vitals(player)` | Reads `health`, `max_health`, `food`, `saturation`, `level`, `progress` and more |
| `ctx.set_health`, `set_food`, `set_saturation` | Heals and feeds |
| `ctx.set_level`, `set_progress`, `give_experience`, `add_experience` | Changes experience |
| `ctx.effects`, `add_effect`, `remove_effect`, `clear_effects` | Status effects; `add_effect(player, "speed", 1, 600, false)` takes the amplifier, the ticks or -1, and whether particles show |
| `ctx.add_effect_from` | `add_effect` from the player or mob with a UUID, such as the axolotl that helped. The `source` condition of the advancement trigger `effects_changed` sees its type |
| `ctx.attribute_value` | The value with what items, enchantments, effects, sprinting, creative mode and plugins add |
| `ctx.attribute`, `set_attribute`, `reset_attribute` | Base values of any attribute of vanilla; `movement_speed` of a player is 0.1 |
| `ctx.attribute_modifiers`, `add_attribute_modifier`, `remove_attribute_modifier` | [Modifiers](#attribute-modifiers) of those values, by ID |
| `ctx.damage_player(player, "starve", 1.0)` | Hurts by a damage type, through armour, effects and `orewyn:player/damage`. The type can be [an added one](data.md#add-registry-entries), such as `acme:zap` |
| `ctx.set_velocity(player, [0.0, 1.5, 0.0])` | Launches, in blocks per tick |

- Health 0 kills. More than the maximum gives the maximum.
- An attribute that you set stays through a death and a change of world, and is saved with the player: it is there at the next join, until you reset it or remove the modifier. A server that keeps no player data forgets it.
- A launch is at most 3.9 blocks per tick on each axis. Movement validation does not set such a player back.

The server acts on the `max_health`, `movement_speed`, `sneaking_speed`, `movement_efficiency`, `water_movement_efficiency`, `jump_strength`, `gravity` and `step_height` that you set, and its combat on `attack_damage`, `armor`, `armor_toughness` and `knockback_resistance`. It keeps and reads back the other attributes, and tells the client of those that vanilla tells.

- A hit does the `attack_damage` base, plus what the held weapon adds, plus your modifiers. Effects and enchantments then apply as they do without a plugin.
- An `armor` base is what a player has without armour: what is worn adds to it.

### Attribute modifiers

A modifier changes an attribute without replacing what another plugin set. Each has an ID, so you take your own off again:

```rust
use orewyn::players::{AttributeModifier, ModifierOperation};
use orewyn::prelude::*;

fn hurry(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let modifier = AttributeModifier {
        id: "acme:hurry".into(),
        amount: 0.2,
        operation: ModifierOperation::AddMultipliedTotal,
    };
    ctx.add_attribute_modifier(player, "movement_speed", &modifier)
}
```

- Every attribute of vanilla takes a modifier. `AddValue` applies first, then `AddMultipliedBase`, then `AddMultipliedTotal`, as vanilla. The result is held within the range of the attribute.
- Adding an ID again replaces the modifier. An attribute keeps 64 modifiers of plugins at most.
- A modifier stays and ends as a base value does.
- `attribute_modifiers` lists those that plugins added, not those of items and effects.
- For a mob or a player that you name by UUID, `add_attribute_modifier_any` and `remove_attribute_modifier_any` change them, and `attribute_value_any`, `attribute_any` and `attribute_modifiers_any` [read them](data.md#read-an-attribute). All need `host:entities/any`.

### Hunger

`PlayerExertion` (`orewyn:player/exertion`) says what a player did that costs food, at most once a tick: the exhaustion that vanilla charges for jumping, sprinting, swimming, mining, attacking, being hurt, lunging and status effects. With it, `set_food`, `set_saturation`, `set_health` and `damage_player` a plugin runs hunger. React to it, with `react = true` under `[plugin.events."orewyn:player/exertion"]`.

```rust
# use orewyn::prelude::*;
# struct Appetite;
# #[orewyn::handlers]
# impl Appetite {
#[orewyn::react("orewyn:player/exertion")]
fn exerted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerExertion>) {
    let spent = r.event.total();
    // Keep the sum for this player, and take a point of saturation or food for each 4.
}
# }
```

## One player's time, weather and border

A plugin with `host:display/write` shows one player a time of day, a weather and a world border of their own, for a hidden area at night, a storm over one arena or a warning at the screen edge:

```rust
use orewyn::prelude::*;

fn warn(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    // Midnight, standing still; `true` goes on with the world's clock.
    ctx.player_time(player, 18_000, false)?;
    ctx.player_weather(player, Weather::Thunder)?;
    // 40 blocks wide around 0, 0; the screen edge turns red within 10 blocks.
    ctx.player_border(player, [0.0, 0.0, 0.0], 40.0, 10)?;
    ctx.reset_player_time(player)?;
    ctx.reset_player_weather(player)?;
    ctx.reset_player_border(player)
}
# let _ = warn;
```

- Only that player's client changes. The world's time, weather and border stay, and the server holds nobody to a player's border; the client itself does not walk through it.
- Each lasts until the plugin resets it or the player leaves the instance, also in another world and after the plugin stops. Among plugins the last call wins.
- The override is what the player sees, not what happens: rain that a player alone sees wets and freezes nothing.

## Fake blocks

A plugin with `host:display/write` shows one player blocks that the world does not have, for a preview of a build, a selection outline or a private door:

```rust
use orewyn::display::{DyeColor, SignSide};
use orewyn::prelude::*;

fn preview(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let glass = ctx.block_state("minecraft:glass")?;
    ctx.fake_blocks(player, &[([0, 70, 0], glass)])?;
    let sign = ctx.block_state("minecraft:oak_sign")?;
    let lines = [text!("Your plot"), text!(""), text!(""), text!("")];
    let front = SignSide::new(lines).color(DyeColor::Red);
    ctx.fake_sign(player, [0, 71, 0], sign, &front, &SignSide::default())?;
    ctx.block_crack(player, [0, 70, 0], Some(5))?;
    ctx.clear_fake_blocks(player, &[[0, 70, 0], [0, 71, 0]])
}
# let _ = preview;
```

The fakes stay when the chunk is sent again and when the real block changes. They end with `clear_fake_blocks` or `clear_all_fake_blocks`, when the plugin stops, when the player leaves, and when the player enters another world. A player is shown a fake at 32768 positions at most. A crack goes after 20 seconds unless you send it again.

Nothing of the world changes, and movement is checked against the real blocks. The player's own client stops at a fake wall, but a player who stands on a fake floor or walks into a fake hole disagrees with the instance, which may set it back. Do not fake a block that a player has to stand on or walk through.

## Client events

What a client does in play raises an event. `PlayerMove` for each movement packet and `PlayerPong` for the answer to `ctx.ping(player, number)`. Both carry `seq`, which orders a client's events across the two types, because each type arrives in its own batch. Cancel a move to set the client back to its last accepted position:

```rust
use orewyn::prelude::*;

fn check(ev: &PlayerMove) -> Decisions<PlayerMove> {
    match ev.position {
        Some(Vec3 { y, .. }) if y > 320.0 => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = check;
```

`ctx.tick()` tells events of different ticks apart. Inside a tick, `ctx.arrival()` tells when the client's message reached the instance, counted from when the instance stopped taking messages for the tick before, so two clicks of one tick are as far apart as their two values. Client events, those with a `seq`, have it; other events, such as `break-block`, `drop-item` or a sneak, give `None`. A replay gives the recorded value ([ADR-0486](../../adr/ADR-0486-client-events-carry-their-arrival.md)). Values of 50 ms or more mean that the tick ran long.

The manifest asks for it with `sets = ["cancel"]` under `[plugin.events."orewyn:player/move"]`. A plugin that subscribes to no client event costs nothing for them.

### Camera

`ctx.spectate(player, uuid)` gives a spectator the view through a player, an entity or an NPC, as `/spectate` does, and `ctx.stop_spectating(player)` gives its own view back. Both need `host:clients/manage`.

```rust
use orewyn::cmd::Entity;
use orewyn::prelude::*;

fn watch(ctx: &mut Ctx, player: PlayerHandle, what: &Entity) -> Result<(), Error> {
    ctx.set_game_mode(player, GameMode::Spectator)?;
    ctx.spectate(player, what.uuid)
}
# let _ = watch;
```

- Only a spectator views through something. Set the mode first: both changes apply after the call, in the order asked. While a plugin watches `orewyn:player/game-mode`, the mode changes only after that event, so call `spectate` when you hear it.
- The player goes to the target, also in another world, and follows it.
- The view ends when the player sneaks, is teleported or leaves spectator mode, or the target leaves the world ([spectating](../run.md#spectating)).
- Nothing happens when nobody has the UUID, or what has it is hidden from the player. The player's own UUID gives its own view back.

`orewyn:player/spectate-start` (`PlayerSpectateStart`) tells that a view began, by a click, `/spectate` or `ctx.spectate`. `orewyn:player/spectate-end` (`PlayerSpectateEnd`) tells that it ended, with a `SpectateEndReason`:

| Reason | The view ended because |
|---|---|
| `Sneak` | The spectator sneaked |
| `Teleport` | The spectator was teleported, or moved to another world |
| `GameMode` | The spectator left spectator mode |
| `TargetLeft` | The target left the world of the spectator, or is hidden from it now |
| `Stopped` | `/spectate` or a plugin gave the spectator its own view back |
| `Switched` | The spectator views through another target now. A `spectate-start` follows |

Both take only `#[orewyn::react]`, with `react = true` in the manifest. A player that leaves the instance raises only `orewyn:player/leave`. `ctx.spectating(player)` gives the UUID that a player views through, or `None`; it needs `host:clients/read` ([ADR-3736](../../adr/ADR-3736-plugins-hear-spectator-views.md)).

```rust
# use orewyn::prelude::*;
# struct KillCam;
# #[orewyn::handlers]
# impl KillCam {
#[orewyn::react("orewyn:player/spectate-end")]
fn keep_watching(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSpectateEnd>) {
    if r.event.reason == SpectateEndReason::Sneak {
        let _ = ctx.spectate(r.event.player, r.event.target);
    }
}
# }
```

### Vehicles

`ctx.riding(player)` gives the `Ride` a player sits on, or `None` on foot; it needs `host:clients/read`. `orewyn:player/mount` (`PlayerMount`) and `orewyn:player/dismount` (`PlayerDismount`, with a `DismountReason`) tell of getting on and off. `orewyn:player/vehicle-move` (`PlayerVehicleMove`) is each move of a steered vehicle: `vehicle.position` is where the instance has it, `to` where the client says it is. `Decisions::new().cancel()` refuses it and puts the client's vehicle back; the manifest asks for that with `sets = ["cancel"]`. `mount` and `dismount` take only `#[orewyn::react]`, with `react = true` in the manifest.

### Connection health

`PlayerConnection` (`orewyn:player/connection`) says what a player's connection did, at most once a tick. There is nothing to decide: react to it, with `react = true` under `[plugin.events."orewyn:player/connection"]`.

```rust
# use orewyn::prelude::*;
# struct Figures;
# #[orewyn::handlers]
# impl Figures {
#[orewyn::react("orewyn:player/connection")]
fn figures(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerConnection>) {
    let c = &r.event;
    if c.stale_moves + c.unasked_replies + c.invalid > 0 || c.budget_used > 50 {
        // Look closer at c.player.
    }
}
# }
```

| Figure | Meaning |
|---|---|
| `moves`, `actions`, `screens`, `chat`, `replies`, `other` | Packets by kind: position and look; swing, attack, use, dig and input; inventory, containers, menus and dialogs; chat and commands; answers to the instance; the rest |
| `bytes` | Their size after decompression |
| `burst` | The most that arrived together |
| `stale_moves`, `unasked_replies`, `invalid` | Packets that were dropped: a move from before the client took its new position, a keep-alive answer that nothing asked for, a value that is not finite or a position outside the range of the world |
| `budget_used` | The used share of the packet budget, 0 to 100; over the budget the client is disconnected |
| `round_trip_ms`, `waiting_ms` | The last answered keep-alive, and how long the open one has waited |

The counts are of the ticks since the last event of that player. A tick in which the client sent nothing raises none.

### What a player did

These events tell what has happened. Orewyn counts no statistics, so a plugin can do the counting. React to them, with `react = true` under the event in the manifest; nothing waits for an answer, so they hold nothing back ([ADR-1619](../../adr/ADR-1619-plugins-hear-what-a-player-did.md)). Each has `player`.

| Event | SDK type | Fields | Raised when |
|---|---|---|---|
| `orewyn:player/used` | `PlayerUsed` | `item` | an item was used and did something |
| `orewyn:player/crafted` | `PlayerCrafted` | `item`, `count` | a crafting slot, a station or a furnace gave something out, by a shift click too |
| `orewyn:player/used-recipe` | `PlayerUsedRecipe` | `recipe` | a crafting grid or a furnace gave out what a recipe of the recipe book made; once for each recipe that a furnace counted |
| `orewyn:player/dropped` | `PlayerDropped` | `item`, `count` | a stack left as a drop: thrown, lost at death, or thrown out of a screen or a full inventory |
| `orewyn:player/picked-up` | `PlayerPickedUp` | `item`, `count` | a stack went into the inventory; `count` is the whole stack, also when only a part fit |
| `orewyn:player/mined` | `PlayerMined` | `block` | a block broken in survival dropped |
| `orewyn:player/broke` | `PlayerBroke` | `item` | a tool or armour broke |
| `orewyn:player/interacted` | `PlayerInteracted` | `act` | an interaction that vanilla counts, named as its statistic without `minecraft:`, such as `open_chest`, `pot_flower`, `enchant_item`, `animals_bred` or `sleep_in_bed` |
| `orewyn:player/fell` | `PlayerFell` | `blocks` | a player landed after a fall, of any length |
| `orewyn:player/hurt` | `PlayerHurt` | `blocked`, `resisted`, `absorbed`, `taken` | a blow cost health or was held back, in health points |
| `orewyn:player/hit` | `PlayerHit` | `health`, `swing` | a player's blow cost another health; vanilla counts `damage_dealt` when `swing` |
| `orewyn:player/died` | `PlayerDied` | `killer`: `Killer::None`, `Mob(id)` or `Player(handle)` | a player died |
| `orewyn:player/quit` | `PlayerQuit` | | a player leaves, or the instance stops while they are online; the handle still works, and a write in the handler is saved |

```rust
# use orewyn::prelude::*;
# struct Counter;
# #[orewyn::handlers]
# impl Counter {
#[orewyn::react("orewyn:player/used")]
fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUsed>) {
    let _ = ctx.add_statistic(r.event.player, StatKind::Used, &r.event.item, 1);
}
# }
```

Getting off a vehicle is `orewyn:player/dismount` ([vehicles](#vehicles)), and a jump is `orewyn:player/jump`.

### What blocks do by themselves

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:block/flow` | `BlockFlow` | `from`, `to`, `state` | yes |
| `orewyn:block/spread` | `BlockSpread` | `from`, `to`, `state` | yes |
| `orewyn:block/grow` | `BlockGrow` | `from`, `to`, `state` | yes |
| `orewyn:block/explode` | `BlockExplode` | `from` (the explosion's center), `to`, `state` (air) | yes |
| `orewyn:block/burn` | `BlockBurn` | `from` (the fire), `to`, `state` (fire or air) | yes |
| `orewyn:block/ignite` | `BlockIgnite` | `from` (the fire, lava or explosion), `to`, `state` | yes |
| `orewyn:block/fade` | `BlockFade` | `from`, `to` (the same block), `state` | yes |
| `orewyn:block/form` | `BlockForm` | `from`, `to` (the same block), `state` | yes |
| `orewyn:block/decay` | `BlockDecay` | `from`, `to` (the leaves), `state` (air) | yes |
| `orewyn:block/piston` | `BlockPiston` | `from` (the piston), `to`, `state` (the piston's) | yes |

`from` is the block that causes the change, `to` the first block that changes and `state` what it becomes. A cancel stops that change, which may be many blocks, such as a tree or all that a piston moves.

Fire raises `burn` and `ignite`, not `spread`. `fade` is ice and snow that melt, coral that dies, farmland, paths, grass and nylium that turn back to their ground. `form` is lava that sets into obsidian, cobblestone or basalt, concrete powder that touches water (also one that falls or is pushed by a piston into it), and the ice and snow that the weather leaves. For `piston`, `to` is the farthest block along its facing that the move fills or takes a block from: cancel when either `from` or `to` is in what you protect. A [claimed piston](blocks.md#protection-from-a-claimed-piston) raises it when its plugin asks to move. While a plugin watches one of these events, that kind of change happens one tick later than in vanilla.

### Lightning

| Event | Type | Fields | Cancel |
|---|---|---|---|
| `orewyn:world/lightning-strike` | `LightningStrike` | `position` (the block), `cause` (`LightningCause`: `Weather`, `Channeling`, `Command`) | yes; sets `harmless` |

It is raised before a bolt comes down. A cancel leaves no bolt and no trident thunder of the same strike. The manifest asks with `[plugin.events."orewyn:world/lightning-strike"]` and `sets = ["cancel"]`. While a plugin watches the event, a strike comes one tick later than in vanilla.

`set_harmless(true)`, or `override_harmless`, keeps the bolt and takes its harm: it lights no fire and hurts nothing, and still powers a lightning rod that it strikes. The place and the cause stay, and so does the thunder of a trident. `set_harmless(false)` makes a harmless bolt a full one. The manifest asks with `sets = ["harmless"]` ([ADR-3708](../../adr/ADR-3708-plugins-make-lightning-harmless.md)).

### End gateways

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:world/gateway` | `GatewayEntry` | `gateway` (the block), `traveller` (`GatewayTraveller`: `Player`, `Entity`, `EnderPearl`) | no |

It is raised when a player, an entity or an ender pearl is in an end gateway with no exit. React to it with `react = true` under `[plugin.events."orewyn:world/gateway"]`. Give the gateway its exit with `ctx.set_gateway_exit(world, gateway, exit, exact)`, in the same tick or a later one. It needs `host:blocks/read` and `host:blocks/write`:

```rust
use orewyn::events::Reaction;
use orewyn::prelude::*;

fn entered(ctx: &mut Ctx, r: &Reaction<GatewayEntry>) -> Result<(), Error> {
    let world = ctx.world(r.world)?;
    ctx.set_gateway_exit(world, r.event.gateway, [100, 70, 100], false)
}
# let _ = entered;
```

What entered waits for 60 seconds and then goes through; an ender pearl is held in the gateway. The event comes once for each wait, and not again after the gateway has its exit, which is saved with it. With `exact`, a traveller comes out at `exit`; without it, on the highest block near `exit`. Set the blocks of an island that you build before the exit.

### Portal travel

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/portal` | `PlayerPortal` | `player`, `portal` (`PortalKind`), `block`, `to` | yes |

It is raised when a player is about to travel through a Nether or end portal. `to` is the ID of the linked world, and empty when no world is linked. Orewyn moves no player: a plugin runs the travel. Cancel to stop it, or name another world:

```rust
use orewyn::prelude::*;

fn check(ev: &PlayerPortal) -> Decisions<PlayerPortal> {
    match ev.portal {
        PortalKind::Nether => Decisions::new().set_target("acme:underworld"),
        PortalKind::End => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = check;
```

The manifest asks for the kinds it uses, under `[plugin.events."orewyn:player/portal"]`: `decide = { cancel = ["cancel"], to = ["set"] }`. A target that does not exist, or a Nether that the game rules bar, refuses the travel, and then there is no reaction. When `to` stays empty, the portal leads nowhere. A cancelled player is asked again after it steps out of the portal and back in. The event belongs to the world that the player leaves. The event comes one tick after the player is ready to travel.

To run the travel, watch this event, find the partner portal and move the player. Use `react` to learn where an uncancelled travel settled: `r.values("to")` holds the world that another plugin set, and is empty when none did, so `r.event.to` counts.

- `ctx.find_points(world, center, radius, "minecraft:nether_portal")` finds portal blocks in a world, loaded or not. The answer arrives in the next tick at `#[orewyn::points_found]` with the same ticket. It needs `host:blocks/read`. A radius is at most 128, and a plugin searches at most 4 times in one tick. Nothing is generated.
- `ctx.locate_point` gives only the nearest one, at most 256 blocks away ([nearest point](data.md#find-biomes-and-points-of-interest)).
- `ctx.dimension(world)` says which kind of world a world is (`host:worlds/read`).
- `ctx.move_player_to(player, world, position)` moves the player (`host:worlds/manage`). A player that a plugin moves into a portal does not travel again until it leaves the portal.
- How long a player stands in a portal is set per world by the game rules `playersNetherPortalDefaultDelay` and `playersNetherPortalCreativeDelay`.

To build a portal, keep the chunks loaded and set its blocks (`host:blocks/write`).

### Items

| Event | SDK type | Fields | A cancel keeps |
|---|---|---|---|
| `orewyn:player/drop-item` | `PlayerDropItem` | `player`, `item`, `count` | the item where it was |
| `orewyn:player/pickup-item` | `PlayerPickupItem` | `player`, `item`, `count` | the item on the ground, or the arrow or trident where it is |
| `orewyn:player/consume-item` | `PlayerConsumeItem` | `player`, `item`, `count` (1), `stack` | the item, the food bar and the effects |
| `orewyn:player/damage-item` | `PlayerDamageItem` | `player`, `item`, `damage`, `breaks` | the item unharmed, and so unbroken |

`item` is the item's ID, such as `minecraft:bread`. A drop is the drop key, a click outside the screen or over a slot with the drop key, and a throw out of a creative inventory; dying and closing a screen raise none. A meal is a food, a drink or a [claimed item](#eating-and-drinking) that was used to its end. A pickup that is refused is asked again half a second later. An item with an `Owner` raises `pickup-item` for that player alone. `damage-item` is raised for the durability that Orewyn takes today: mining, flint and steel, bows, crossbows, spears, riptide, thrown tridents, blocking with a shield, hits with a weapon or tool, hits on armour and thorns. Picking up an arrow or a trident raises `pickup-item` too. A thrown trident flies unworn until `damage-item` allows its wear. Durability that Unbreaking spares raises nothing.

```rust
use orewyn::prelude::*;

fn keep_the_compass(ev: &PlayerDropItem) -> Decisions<PlayerDropItem> {
    match ev.item.as_str() {
        "minecraft:compass" => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = keep_the_compass;
```

The manifest asks with `sets = ["cancel"]` under `[plugin.events."orewyn:player/drop-item"]`. While a plugin watches `pickup-item`, `consume-item` or `damage-item`, the act happens one tick later than in vanilla.

### Eating and drinking

A plugin makes any item edible or drinkable, and decides what finishing it does, with a claim in its manifest. It needs the permission `host:items/behaviour`:

```toml
[plugin.items]
"minecraft:golden_apple" = {}
"minecraft:stick" = { ticks = 20, needs-hunger = true, use-up = false }
```

| Key | Default | Meaning |
|---|---|---|
| `ticks` | 32 | how long the use takes, 1 to 72000 |
| `needs-hunger` | `false` | only a player with room in the food bar starts it (creative players always do) |
| `use-up` | `true` | the item is used up and leaves its bowl or bottle |

Hear the end of a use as `orewyn:player/consume-item`. `stack` has the components, such as `suspicious_stew_effects` or `ominous_bottle_amplifier`. Orewyn gives no food an effect; a potion that no plugin claims gives its effects. A claimed item that is vanilla food still feeds, and Orewyn drinks no potion for it: the player gets only what the plugin gives. When two plugins claim an item, the last one wins.

The client animates its own player only for an item that has a `consumable` component. Foods and potions have it. For another item, set the component on the stacks that you give. The instance times the use by `ticks`, so set `consume_seconds` to the same time.

### Where items come from and go

`orewyn:world/item-flow` (`ItemFlow`) tells of items that were made, destroyed or moved between owners, one tick after it happened. It has no decision; a plugin reacts to it. The manifest names it under `[plugin.events."orewyn:world/item-flow"]`, and it needs no permission.

| Field | Meaning |
|---|---|
| `item`, `count` | The item's ID and how many |
| `components` | A hash of the changed components, such as a name or enchantments; 0 for none. Damage does not count |
| `from`, `to` | `ItemOwner::Player`, `Entity` (a dropped item, a projectile, a minecart, a stand or a frame) or `Block`; `None` for what is new or gone |
| `cause` | `ItemCause`: `Moved`, `PickedUp`, `Dropped`, `Death`, `Loaded`, `Unloaded`, `Mined`, `Loot`, `Crafted`, `Smelted`, `Used`, `Command`, `Plugin`, `Creative`, `Despawned`, `Destroyed` or `Other` |

```rust
# use orewyn::events::{ItemFlow, Reaction};
# use orewyn::prelude::*;
# use std::collections::BTreeMap;
fn add_up(totals: &mut BTreeMap<String, i64>, event: &Reaction<'_, ItemFlow>) {
    let flow = event.event;
    let total = totals.entry(flow.item.clone()).or_default();
    if flow.from.is_none() {
        *total += i64::from(flow.count);
    }
    if flow.to.is_none() {
        *total -= i64::from(flow.count);
    }
}
# let _ = add_up;
```

Summed like this, the events give what is loaded: the first events after a plugin starts to listen are `Loaded` ones for all that is already there. Items inside other items (a shulker box, a bundle, a loaded crossbow) are counted as items of their own at whoever holds the outer one, so putting them in or taking them out is no loss and no gain, and they are no part of the outer item's `components`. What the game makes out of something else (a crafter's output, a filled bucket, a remainder) is `Crafted`, and a loss from a player that nothing names is `Used`. A gain with no `from` and the cause `Other` is an item that nothing accounts for.

### Breaking and placing blocks

| Event | SDK type | Fields | Decisions |
|---|---|---|---|
| `orewyn:player/break-block` | `PlayerBreakBlock` | `player`, `block`, `updates`, `tool`, `drops`, `experience` | `cancel`, `add_drop`, `remove_drop`, `set_experience` |
| `orewyn:player/place-block` | `PlayerPlaceBlock` | `player`, `against`, `updates`, `item` | `cancel` |

`updates` has each block that changes, with its state and the state it gets, so a door, a tall plant or a bed is one event. `drops` has the loot of those blocks, one `BlockDrop` for each item; it is empty in creative mode and with a tool that harvests nothing. `add_drop` of exactly an entry that is there changes nothing: remove it first, or add another count. `experience` is what the block gives, as in vanilla: 0 for most blocks, in creative mode and with silk touch. `set_experience` changes it. The points drop as orbs at the block.

Buckets and lighting have [their own events](#buckets-and-lighting); carts and other uses of an item raise neither, so cancel [`use-item-on-block`](#an-item-used-on-a-block) for those. Blocks that break because they lost their support, and what a container held, are not in `drops`.

```rust
use orewyn::prelude::*;

fn diamonds_for_ore(ev: &PlayerBreakBlock) -> Decisions<PlayerBreakBlock> {
    match ev.drops.iter().find(|d| d.item == "minecraft:coal") {
        Some(coal) => Decisions::new()
            .remove_drop(coal.clone())
            .add_drop(BlockDrop::new("minecraft:diamond", coal.count)),
        None => Decisions::new(),
    }
}
# let _ = diamonds_for_ore;
```

The manifest lists the kinds that the plugin uses, such as `decide = { drops = ["add", "remove"] }` or `sets = ["cancel"]` under `[plugin.events."orewyn:player/break-block"]`. While a plugin also watches `dig` or `use-on-block`, the block changes one tick later than in vanilla.

### What a player changes

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/input` | `PlayerInput` | `player`, `keys` (`HeldKeys`) | no |
| `orewyn:player/toggle-sneak` | `PlayerToggleSneak` | `player`, `sneaking` | no |
| `orewyn:player/toggle-sprint` | `PlayerToggleSprint` | `player`, `sprinting` | no |
| `orewyn:player/jump` | `PlayerJump` | `player` | no |
| `orewyn:player/settings` | `PlayerSettings` | `player` | no |
| `orewyn:player/push` | `PlayerPush` | `player`, `velocity`, `adds` | no |
| `orewyn:player/toggle-glide` | `PlayerToggleGlide` | `player`, `gliding` | a start |
| `orewyn:player/toggle-flight` | `PlayerToggleFlight` | `player`, `flying` | yes |
| `orewyn:player/swap-hands` | `PlayerSwapHands` | `player`, `seq` | yes |
| `orewyn:player/teleport` | `PlayerTeleport` | `player`, `world`, `position`, `rotation`, `cause` (`TeleportCause`) | yes |
| `orewyn:player/game-mode` | `PlayerGameMode` | `player`, `from`, `to`, `cause` (`GameModeCause`) | yes |

A change is told once: a client that sends the same key again raises nothing. A `jump` is a move that leaves the ground upwards. For `settings`, read what changed with `ctx.client_info`. A `teleport` comes from the command, a plugin, an ender pearl or a spectator's menu, and a `game-mode` from the command, a plugin or the world that the player enters. A setback, a respawn, a join and a portal raise neither.

A `push` is a velocity that the server gives a player's own client: melee and projectile knockback, an explosion or wind burst, a mace smash, a spear's lunge, the pull of a fishing rod and `ctx.set_velocity`. `velocity` is in blocks per tick; with `adds` the client adds it to its own velocity, else it takes it instead. A plugin that reacts hears it before any move that it can explain, so a movement check can expect it. What a client does by itself, such as a firework boost, a riptide or a slime block, is not a push.

`input` says which of the movement keys a player holds: `forward`, `backward`, `left`, `right`, `jump`, `sneak` and `sprint`. It comes when a key is pressed or released, also while the player stands still, rides something or is held in place, so a plugin can steer its own vehicle by it. `ctx.held_keys(player)` (permission `host:clients/read`) reads the same at any time. `sprint` is the key, not whether the player sprints: that is `toggle-sprint`.

What a player does right now is `ctx.stance(player)` (permission `host:clients/read`): `sneaking`, `sprinting`, `swimming`, `gliding` and `using_item`, which holds while the player eats, drinks, draws a bow, crossbow or trident, or blocks with a shield.

Which way a player looks is `ctx.rotation(player)`, with the same permission: a `Rotation` of `yaw` and `pitch` in degrees. The client says it, and the yaw can be below 0 or above 360. Give the rotation to `set_respawn_point` to keep the way the player looks.

```rust
use orewyn::prelude::*;

fn no_flying(ev: &PlayerToggleFlight) -> Decisions<PlayerToggleFlight> {
    if ev.flying {
        Decisions::new().cancel()
    } else {
        Decisions::new()
    }
}
# let _ = no_flying;
```

The manifest asks with `sets = ["cancel"]` under `[plugin.events."orewyn:player/toggle-flight"]`, or `react = true` to hear of a change. While a plugin watches an event that can be cancelled, what it decides happens one tick later than in vanilla.

### Buckets and lighting

| Event | SDK type | Fields | Decisions |
|---|---|---|---|
| `orewyn:player/use-bucket` | `PlayerUseBucket` | `player`, `block`, `updates`, `item` | `cancel` |
| `orewyn:player/ignite` | `PlayerIgnite` | `player`, `block`, `updates`, `item` | `cancel` |

`use-bucket` is a bucket that takes up or puts down water, lava or powder snow, on the ground or in a cauldron, or lets a fish or another mob out. Pouring powder snow raises `use-bucket`, not `place-block`. `ignite` is flint and steel or a fire charge on a fire, a campfire, a candle or TNT. `item` is what the player holds before the use, and `updates` has each block that changes; a lit TNT block turns to air. A cancel keeps the blocks and the item. A dispenser and a mob raise neither.

```rust
use orewyn::prelude::*;

fn no_lava(ev: &PlayerUseBucket) -> Decisions<PlayerUseBucket> {
    match ev.item.as_str() {
        "minecraft:lava_bucket" => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = no_lava;
```

The manifest asks with `sets = ["cancel"]` under `[plugin.events."orewyn:player/use-bucket"]`. While a plugin watches one of these events, what it decides happens one tick later than in vanilla.

### An item used on a block

| Event | Type | Fields | Decisions |
|---|---|---|---|
| `orewyn:player/use-item-on-block` | `PlayerUseItemOnBlock` | `player`, `block`, `face`, `cursor`, `item`, `block_id` | `cancel`, `cost` |

It comes after the block's own use: a lever, a door or a chest is used first, and you hear of the click only when the block took nothing or the player sneaks. Use it to decide what an item does to a block. It is raised for the main hand only.

- `cancel` stops what the core does with the item, such as placing it.
- `take(cost)` takes the use. The core does nothing with the item, takes the `orewyn::blocks::ItemCost` from it, counts it as used and raises the `item_used_on_block` advancement trigger. Creative mode pays nothing, and Unbreaking and `orewyn:player/damage-item` apply. You change the blocks yourself.

```rust
use orewyn::blocks::ItemCost;
use orewyn::prelude::*;

fn wax(e: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
    if e.item == "minecraft:honeycomb" && e.block_id == "minecraft:copper_block" {
        Decisions::new().take(ItemCost::UseOne)
    } else {
        Decisions::new()
    }
}
# let _ = wax;
```

The manifest asks with `sets = ["cancel", "cost"]` under `[plugin.events."orewyn:player/use-item-on-block"]`. While a plugin watches it, the use happens one tick later than in vanilla.

Name the items that your plugin is about with `items`, and the blocks with `blocks`:

```toml
# orewyn.toml
[plugin.events."orewyn:player/use-item-on-block"]
sets = ["cost"]
items = ["minecraft:honeycomb"]
blocks = ["minecraft:copper_block"]
```

- Your handlers, `decide` and `react`, then hear only of a use of one of these items on one of these blocks. Other uses are not held back for you.
- Leave `items` out to hear of every item, and `blocks` out to hear of every block.
- Two plugins of one band can both set `cost`, or both set `cancel` with `closed = true`, without `events.rank`, if no item is in both `items` lists or no block is in both `blocks` lists. A list that you leave out holds everything.
- Each entry is a full ID. A tag such as `#minecraft:axes` is refused. A block is named without its states.

### Entities and projectiles

| Event | SDK type | Fields | Decisions |
|---|---|---|---|
| `orewyn:player/leash-entity` | `PlayerLeashEntity` | `player`, `target`, `fence` | `cancel` |
| `orewyn:player/unleash-entity` | `PlayerUnleashEntity` | `player`, `target` | `cancel` |
| `orewyn:player/shear-entity` | `PlayerShearEntity` | `player`, `target`, `drops` | `cancel`, `add_drop`, `remove_drop` |
| `orewyn:player/fish` | `PlayerFish` | `player`, `state`, `catch`, `experience`, `hooked` | `cancel`, `add_catch`, `remove_catch`, `set_experience` |
| `orewyn:player/shoot` | `PlayerShoot` | `player`, `item`, `projectile`, `speed` | `cancel`, `set_speed` |
| `orewyn:world/projectile-hit` | `ProjectileHit` | `projectile`, `shooter`, `impact` | `cancel` |
| `orewyn:player/edit-stand` | `PlayerEditStand` | `player`, `target`, `action`, `item` | `cancel` |
| `orewyn:player/break-hanging` | `PlayerBreakHanging` | `player`, `target` | `cancel` |
| `orewyn:world/break-entity` | `BreakEntity` | `target`, `cause`, `loss`, `player` | `cancel` |
| `orewyn:player/place-hanging` | `PlayerPlaceHanging` | `player`, `item`, `block`, `face` | `cancel` |

- `shear-entity` is also raised when the owner of a tamed mob takes its armour off with shears. `drops` is then the armour.
- `leash-entity` also covers moving a leash to a fence (`fence` is set) and back into the hand. `unleash-entity` is raised once for each lead that comes off, by hand, with shears or with the knot.
- To run fishing yourself, see [Run fishing](#run-fishing).
- `state` of `fish` is `Cast` or `ReelIn`. No fish bites by itself. `catch` and `experience` are set on `ReelIn` of a line with a bite.
- `speed` is in thousandths of a block per tick, at most 10000. A full bow shoots at 3000. A dispenser and a mob raise no `shoot`.
- A cancelled `projectile-hit` takes the effects of the hit. The projectile flies through an entity. On a block, an arrow or a trident sticks and does nothing, and anything else is gone.
- `break-entity` is a frame, a painting or an armour stand that no online player breaks, or a boat, a minecart or an end crystal that an explosion would harm. `cause` is `Explosion`, `Projectile` (a dispenser, a mob or an absent player) or `Support` (nothing holds it, or a block is in its box). `loss` is `Item` when a shot only knocks the item out of a frame, else `All`. A cancel keeps it. One without support is asked about again 100 ticks later. What an online player caused to a frame, painting or stand raises `break-hanging` or `edit-stand` instead. A boat, a minecart and an end crystal are asked about for each explosion, also one that a player caused: `player` then names them. A cancel keeps them from the harm and not from the push, and a kept TNT minecart is not lit.
- `edit-stand` is an armour stand or an item frame. `action` is `Put`, `Take` or `Turn` (frames only). A swap on a stand is one `Put`, and a name tag is a `Put` of `minecraft:name_tag`.
- `break-hanging` is an item frame, a painting or an armour stand. A stand raises it at each hit of a hand, also the first, which only wobbles it.

```rust
use orewyn::prelude::*;

fn keep_the_sheep(ev: &PlayerShearEntity) -> Decisions<PlayerShearEntity> {
    match ev.target.kind.as_str() {
        "sheep" => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = keep_the_sheep;
```

The manifest lists the kinds that the plugin uses, such as `sets = ["cancel"]` or `decide = { catch = ["add", "remove"], experience = ["set"] }` under `[plugin.events."orewyn:player/fish"]`. While a plugin watches one of these events, the act happens one tick later than in vanilla.

## Run fishing

The rod casts, floats and reels, and no fish bites by itself. [Fallow](https://github.com/orewyn/fallow)'s `fallow:fishing` runs fishing as vanilla does.

1. Hear the cast in `orewyn:player/fish`, or `orewyn:world/entity-spawned` with the kind `fishing_bobber`.
2. Read the bobber with `ctx.fishing_line(player)`: where it is, how fast, how deep in water, and the rod's Lure and Luck of the Sea. Open water is yours to check, with `ctx.blocks` and `ctx.has_collision`; `ctx.rains_at` says where rain falls.
3. When your fish bites, roll the catch with `ctx.roll_fishing` (it draws from random sequences of your plugin, apart from those of the game) and hang it on the line with `ctx.bite(player, &catch, experience, wear)`. Vanilla costs the rod 1. Show the splash yourself.
4. When it gets away, call `ctx.end_bite(player)`.

A reel brings up what hangs on the line. It raises `fishing_rod_hooked` and counts `fish_caught` as vanilla does.

| Call | Permission |
|---|---|
| `fishing_line` | `host:players/state` |
| `bite`, `end_bite` | `host:players/change` |
| `roll_fishing` | `host:loot/write` |
| `has_collision`, `rains_at` | `host:blocks/read` |

### Command blocks and their minecart

The instance runs no command block. A plugin does. `orewyn:player/set-command` (`PlayerSetCommand`, a `react` handler) is what a creative player with [`orewyn:game-master-blocks`](../commands.md#the-rights-of-operators) sets on the screen of a command block or of a command block minecart. The instance refuses everyone else first. While no plugin watches the event, the screen gets no data and nothing changes.

| Field | Value |
|---|---|
| `holder` | `CommandHolder::Block` with `pos`, `mode`, `conditional` and `always_active`, or `CommandHolder::Cart` with the UUID of the cart |
| `world` | The ID of the world |
| `command` | The command as typed |
| `track_output` | Whether the screen keeps the last output |

The instance keeps nothing of what was set. The plugin does this:

- For a block, write the block state with `ctx.set_blocks` and the block entity (`Command`, `TrackOutput`, `auto`, `SuccessCount`, `LastOutput`) with `ctx.set_block_entities`.
- For a cart, write `Command`, `TrackOutput`, `SuccessCount` and `LastOutput` with `ctx.merge_data_tag` on the UUID ([NBT](data.md#nbt-of-entities-players-and-storage)). `ctx.fetch_data` gives where it is.
- Run the command with `ctx.run_command` and a `CommandSource::server(world)` whose `position` is the block or the cart. It has no executor and level 2. `Ran` gives the result and the output.
- `SuccessCount` is the signal that a comparator reads, from the block and from the cart on a detector rail. `LastOutput` is what the screen shows.

The test plugin [`command-blocks`](../../../test/plugins/command-blocks/src/lib.rs) does this for one run. When it runs (redstone, repeat, chains and the minecart on a powered activator rail) is up to the plugin.

### Sleep and respawn points

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/wake` | `PlayerWake` | `player`, `bed`, `reason` (`WakeReason`) | only `Asked` |
| `orewyn:player/respawn-point` | `PlayerRespawnPoint` | `player`, `block` | yes |

The instance runs no vanilla beds, so a plugin that runs beds decides itself who lies down and who gets up in the morning. `bed` is the head of the bed, `block` the respawn anchor. A `wake` for `Hurt`, `Moved` or `BedGone` tells of a player who is up already, so a cancel does nothing. A player who leaves the instance raises none.

A plugin also does these itself, with `host:players/state` to read and `host:players/change` to change. What a plugin does raises neither event.

```rust
# use orewyn::prelude::*;
# fn nap(ctx: &mut Ctx, player: PlayerHandle, world: WorldHandle, bed: BlockPos) -> Result<(), Error> {
if ctx.bed(player)?.is_none() {
    ctx.sleep(player, bed)?;
}
ctx.set_respawn_point(player, world, bed, Rotation::default(), false)?;
let point = ctx.respawn_point(player)?;
ctx.wake(player)?;
ctx.clear_respawn_point(player)
# }
# let _ = nap;
```

`sleep` asks for no light, monsters or reach. It does nothing when the block is no bed, the bed is taken, or the player sleeps already, is dead or is a spectator. A point without `forced` is dropped at respawn when its bed or charged anchor is gone.

A click on a bed does nothing by itself: claim the use of beds to run sleep. `ctx.sleep` asks about no monsters; [`ctx.mobs_near`](data.md#mobs-near-a-point) finds them. A sleeper gets up when hurt, moved, when the bed breaks or when the client asks. The day and the weather do not change by themselves: set them with `set_world_time` and `set_world_weather`. `ctx.weather_timers(world)` and `set_world_weather_timers` read and write how long the weather lasts, which is saved with the world ([weather timers](../worlds.md#weather-timers)). `ctx.dimension(world)` and `ctx.world_clock(world)` (`rate`, `paused`) read the dimension type and the day clock, with `host:worlds/read`.

`ctx.set_world_clock_rate(world, rate)` (0.00001 to 1000) and `ctx.set_world_clock_paused(world, paused)` change the day clock, as `/time rate`, `/time pause` and `/time resume` do in vanilla, with `host:worlds/manage`. Both apply at the end of the tick and are saved with the world. Worlds of one save share a clock, and `orewyn:world/settings-changed` names only the world of the call. A plugin that runs the day itself reads `rate` and `paused` and follows them.

`ctx.local_difficulty(world, at)?` gives the [local difficulty](../../design/world-rules.md#local-difficulty) of the chunk of a `BlockPos`, whose `y` is not counted, 0 to 6.75, as the start of the tick had it. It fails when the chunk is not loaded. It needs `host:worlds/read`. Arm or strengthen the monsters of a place by it.

```rust
use orewyn::prelude::*;

fn keep_in_bed(ev: &PlayerWake) -> Decisions<PlayerWake> {
    match ev.reason {
        WakeReason::Asked => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = keep_in_bed;
```

The manifest asks with `sets = ["cancel"]` under `[plugin.events."orewyn:player/wake"]`. While a plugin watches one of these events, what it decides happens one tick later than in vanilla.

### Fights

| Event | Type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/attack` | `PlayerAttack` | `player`, `seq`, `target` (`HitTarget`) | yes |
| `orewyn:player/interact-entity` | `PlayerInteractEntity` | `player`, `seq`, `hand`, `target` (`HitTarget`) | yes |
| `orewyn:player/damage` | `PlayerDamage` | `player`, `attacker`, `attacker_mob`, `kind`, `damage`, `armor`, `toughness`, `armor_effectiveness`, `resistance`, `protection`, `absorption` | yes |

A `HitTarget` is `Player(PlayerHandle)` or `Entity(TargetEntity)`. A `TargetEntity` has the `kind` (without `minecraft:`, such as `item_frame`), the `position`, the `width` and `height` of its hit box in blocks (both 0 for one with no hit box, such as a display; a player target has neither field, and an NPC that looks like a player is 0.6 by 1.8), the `uuid` (the nil UUID for a minecart), and the `plugin` and `number` of the plugin that spawned it (empty and 0 for any other entity). The UUID names it for [stored values](data.md#values-on-items-worlds-chunks-blocks-players-and-entities). An NPC is an entity of kind `player`. Armour stands, item frames, paintings, interaction entities, minecarts and mobs are all reached. A client sends one `interact-entity` for each hand that it tries. The events are what the client says: a hit or use out of reach is raised too and then does nothing.

`attack` is a swing at a player or an entity. `damage` is a hit that is about to land, by a player, a mob or the surroundings. `attacker` names the player who did it. For a mob that bit, hit or shot the player, `attacker` is empty and `attacker_mob` is the mob, with its type, owner and `uuid`, the ID that a mind knows it by. For the surroundings both are empty and `kind` says what, such as `minecraft:lava`. All of them come, with the inputs of the reduction stages in the order they run; a change to an early one reaches the later ones. For example, `Decisions::new().modify_damage(Modifier::Times(2.0))` doubles a hit, and `.set_armor(0.0)` ignores armour. The manifest names the fields by their event names, such as `decide = { damage = ["modify"], armor-effectiveness = ["set"] }`. While a plugin watches `damage`, a hit lands one tick later. Melee between players and the surroundings raise it. A cancel of `damage` or of `orewyn:world/entity-damage` takes all that the hit would have done: the effects of an arrow or of a plugin's mob, the fire of a Flame arrow or a fireball, and the lightning of Channeling.

### Death and respawn

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/death` | `PlayerDeath` | `player`, `killer`, `kind`, `bypasses_invulnerability`, `main_hand`, `off_hand` | yes |
| `orewyn:world/entity-damage` | `EntityDamage` | `entity`, `attacker`, `kind` and the numbers of `PlayerDamage`, with its decisions (`decide = { damage = ["set"], cancel = ["cancel"] }`) | yes |
| `orewyn:world/entity-death` | `EntityDeath` | `entity`, `killer` (a player), `killer_mob` (the mob that bit, hit or shot it or blew up, with its type and `uuid`), `killer_charged` (whether it blew up charged), `kind`, `drops`, `experience`, `bypasses_invulnerability`, `main_hand`, `off_hand`: `cancel()` leaves the mob alive, with full health unless `set_health` says otherwise ([save the dying](#save-the-dying)); `add_drop`, `remove_drop` and `set_experience` change what it leaves (`decide = { drops = ["add", "remove"], experience = ["set"] }`) | yes |
| `orewyn:player/respawn` | `PlayerRespawn` | `player`, `to` | yes |

`death` is a player with no health left: `kind` is the damage type, such as `minecraft:fall`, and `killer` the player who dealt the last blow, if one did. A cancel leaves them alive, with full health unless `set_health` says otherwise. `set_keep_inventory` decides what the `keep_inventory` game rule otherwise would. `respawn` is a dead player who asked to come back, and `to` the world they would come back in; `set_respawn_world` sends them to the spawn point of another world, without their bed. A cancel leaves them on the death screen, where they can ask again.

```rust
use orewyn::prelude::*;

/// Nobody dies of a fall, and who dies otherwise keeps their things.
fn gentle(ev: &PlayerDeath) -> Decisions<PlayerDeath> {
    if ev.kind == "minecraft:fall" {
        Decisions::new().cancel()
    } else {
        Decisions::new().set_keep_inventory(true)
    }
}

fn to_the_lobby(_: &PlayerRespawn) -> Decisions<PlayerRespawn> {
    Decisions::new().set_respawn_world("orewyn:lobby")
}
# let _ = (gentle, to_the_lobby);
```

The manifest asks with `sets = ["cancel"]` under `[plugin.events."orewyn:player/death"]`, or `decide = { keep-inventory = ["set"] }` (and `health` and `totem` to [save the dying](#save-the-dying)), and `decide = { to = ["set"] }` under `[plugin.events."orewyn:player/respawn"]`. While a plugin watches one of these events, what it decides happens one tick later than in vanilla.

#### Save the dying

A cancel of `orewyn:player/death` or `orewyn:world/entity-death` can also say how the player or mob is left.

```rust
use orewyn::prelude::*;

/// A player who holds a totem lives with 1 health, but not in the void.
fn save(ev: &PlayerDeath) -> Decisions<PlayerDeath> {
    let totem = "minecraft:totem_of_undying";
    let holds = [&ev.main_hand, &ev.off_hand]
        .iter()
        .any(|hand| hand.as_deref() == Some(totem));
    if ev.bypasses_invulnerability || !holds {
        return Decisions::new();
    }
    Decisions::new().cancel().set_health(1.0).set_totem(totem)
}
# let _ = save;
```

`set_totem` shows the totem animation. The saved player sees the item that you name, and those near see the particles and hear the sound. The manifest asks with `decide = { cancel = ["cancel"], health = ["set"], totem = ["set"] }`.

A decide handler changes nothing, and a cancelled event reaches no `react` handler. To take the item or to give effects, keep the player or mob in `self` and do it in a `#[orewyn::tick]` system.

Orewyn has no totem of its own. A player that is saved with `set_totem("minecraft:totem_of_undying")` earns the advancement of vanilla for it. Count the statistic in the plugin.

### Status effects

`orewyn:player/effect-change` (`PlayerEffectChange`: `player`, `effect`, `action`, `amplifier`, `duration`, `particles`) is raised before a player gets or loses an effect, whatever does it: a command, food, a potion, a beacon or a plugin. `effect` is a name such as `speed`, `amplifier` the level minus one, and `duration` the ticks, or -1. `Decisions::new().cancel()` keeps the effects as they are. For `EffectAction::Add`, `set_amplifier`, `set_duration`, `modify_amplifier` and `modify_duration` change what the player gets (an endless effect counts as `i32::MAX` ticks in a modifier):

```rust
use orewyn::events::{EffectAction, Modifier};
use orewyn::prelude::*;

fn longer_speed(ev: &PlayerEffectChange) -> Decisions<PlayerEffectChange> {
    if ev.action == EffectAction::Add && ev.effect == "speed" {
        Decisions::new().modify_duration(Modifier::Times(2.0))
    } else {
        Decisions::new()
    }
}
# let _ = longer_speed;
```

The manifest asks with `sets = ["cancel"]`, and `decide = { duration = ["modify"] }` for the numbers, under `[plugin.events."orewyn:player/effect-change"]`. An effect that runs out, those that a death ends and an instant potion raise none. While a plugin watches the event, a change happens one tick later than in vanilla. A beacon raises it each time it refreshes its effect.

### Hands, slot and payloads

A `world-plugin` or `stateful-world-plugin` crate subscribes to what a player's client does. Each event has `player` and `seq`, which orders the events of a client across types; events of one type arrive in one batch, so compare `seq` when the order between types matters.

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `orewyn:player/swing` | `PlayerSwing` | `item`: a swing at nothing | yes: others see no arm move |
| `orewyn:player/dig` | `PlayerDig` | `stage` (`DigStage`), `block`, `face` (`BlockFace`), `item`, `block_id`, `point` | yes |
| `orewyn:player/use-on-block` | `PlayerUseOnBlock` | `hand`, `block`, `face`, `cursor`, `inside`, `item`, `block_id` | yes: the use of the item that follows from the same click is refused too |
| `orewyn:player/use-item` | `PlayerUseItem` | `hand`, `rotation`, `item`, `after_click` (it follows a click on a block or an entity) | yes |
| `orewyn:player/held-slot` | `PlayerHeldSlot` | `slot`, 0 to 8 | yes: the client goes back to the old slot |
| `orewyn:player/payload` | `PlayerPayload` | `channel`, `data` | no |
| `orewyn:player/dialog-answer` | `PlayerDialogAnswer` | `plugin`, `dialog`, `button`, `values`: a click on a button of a form that `ctx.show_dialog` showed | yes: see [refused text](#refused-text) |
| `orewyn:player/sign-answer` | `PlayerSignAnswer` | `plugin`, `editor`, `lines`: what a player left in a [sign editor](#books-and-sign-editors) of `ctx.open_sign_editor` | yes: see [refused text](#refused-text) |
| `orewyn:player/answer-refused` | `PlayerAnswerRefused` | `plugin`, `screen` (`AnswerScreen`): a text that you asked for was [refused](#refused-text) | no |
| `orewyn:player/message-click` | `PlayerMessageClick` | `plugin`, `id`, `data`: a [click in a message](#clicks-in-messages) | no |
| `orewyn:player/custom-click` | `PlayerCustomClick` | `id`, `payload` (SNBT), `sign`: a `custom` click event of a sign, or one that the client made and that is none of the instance's own. Check the ID; the client can send any | yes: see [refused text](#refused-text) |
| `orewyn:player/resource-pack` | `PlayerResourcePack` | `plugin`, `pack`, `state`: what the client says happened to a pack of `ctx.send_resource_pack` (accepted, downloaded, loaded, declined, a failure or discarded) | no |

```toml
# orewyn.toml
[plugin.events."orewyn:player/dig"]
sets = ["cancel"]
react = true
```

A cancelled event reaches no `#[orewyn::react]` handler. The values are what the client claims: check the reach and the face yourself. A `react` handler of an event that can be cancelled needs `react = true` in the manifest; that includes `swing` and `held-slot`.

### Refused text

A moderator can cancel what a player types for another plugin: `orewyn:player/menu-text` (the text field of an anvil), `dialog-answer` and `sign-answer`. It asks with `sets = ["cancel"]`, and with [`closed = true`](#a-check-that-must-answer) if nothing may pass while it fails.

The plugin that asked for the text does not get a cancelled one. It gets `orewyn:player/answer-refused` with its own ID and an `AnswerScreen`: `Menu`, `Dialog` or `Sign`, with its number for it. Ask again if you still need an answer. A dialog that the click closed and a sign editor do not open again by themselves.

In an anvil each key is an event with the whole text, so a refusal means that the text you kept before is out of date.

```toml
# orewyn.toml
[plugin.events."orewyn:player/menu-text"]
react = true

[plugin.events."orewyn:player/answer-refused"]
```

```rust
use orewyn::prelude::*;

fn refused(ctx: &mut Ctx, ev: &PlayerAnswerRefused) {
    if ev.plugin == "example:shop" {
        let _ = ctx.tell(ev.player, "Choose another name");
    }
}
```

In the `#[orewyn::handlers]` block, mark `fn refused(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAnswerRefused>)` with `#[orewyn::react("orewyn:player/answer-refused")]` and call `refused(ctx, &r.event)`.

A moderator can cancel `orewyn:player/custom-click` in the same way, because its payload can hold any text. No plugin asked for the click, so no `answer-refused` follows.

`menu-text`, `dialog-answer`, `sign-answer` and `custom-click` can be cancelled, so a `react` handler of one needs `react = true` in the manifest. An empty table asks to decide, not to react.

### Every click in one handler

`#[orewyn::interact]` takes a click on a block or on air, with either key, and a step onto a block that reacts. It is made of `swing`, `dig`, `use-on-block`, `use-item` and `step-on-block`, so the manifest subscribes all five, and the plugin has no `#[orewyn::on]` handler for any of them. One click gives one call for each hand. A cancel stops the act.

```rust
use orewyn::prelude::*;

fn wand(event: &PlayerInteract) -> Decisions<PlayerInteract> {
    if event.item.as_deref() == Some("minecraft:blaze_rod") {
        Decisions::new().cancel()
    } else {
        Decisions::new()
    }
}
```

In the `#[orewyn::handlers]` block, mark `fn interact(&mut self, _: &mut Ctx, event: &PlayerInteract) -> Decisions<PlayerInteract>` with `#[orewyn::interact]` and return `wand(event)`.

| Field | Value |
|---|---|
| `action` | `InteractAction`: `LeftClickBlock`, `LeftClickAir`, `RightClickBlock`, `RightClickAir`, `StepOn` |
| `hand`, `item` | The hand and the ID of its item; none for a step, and no item for an empty hand |
| `block`, `block_id` | The block and its ID; none on air |
| `face`, `point` | The face and the point in the world that was hit; none on air and for a step. The point of a left click is where the look of the player meets the face |

A decide handler tells the player nothing: keep what you saw in `self` and use it in a `#[orewyn::tick]` system.

### Other acts of a player

| Event | SDK type | Fields | Decisions | A cancel |
|---|---|---|---|---|
| `orewyn:player/step-on-block` | `PlayerStepOnBlock` | `player`, `block`, `block_id` | `cancel` | The plate or tripwire is not pressed until the player steps off |
| `orewyn:player/edit-sign` | `PlayerEditSign` | `player`, `block`, `front`, `lines` | `cancel`, `set_lines` | The sign keeps its text |
| `orewyn:player/edit-book` | `PlayerEditBook` | `player`, `slot`, `pages`, `title` (set when signing) | `cancel`, `set_pages`, `set_title` | The book is unchanged |
| `orewyn:player/rename-item` | `PlayerRenameItem` | `player`, `block`, `name` | `cancel`, `set_name` | The anvil keeps the name that it had |
| `orewyn:player/take-lectern-book` | `PlayerTakeLecternBook` | `player`, `block`, `item` | `cancel` | The book stays on the lectern |
| `orewyn:player/enchant-item` | `PlayerEnchantItem` | `player`, `block`, `item`, `button`, `level`, `cost` | `cancel`, `set_cost`, `modify_cost` | Nothing is enchanted or paid |
| `orewyn:player/experience` | `PlayerExperience` | `player`, `amount`, `levels`, `cause` (`ExperienceCause`) | `cancel`, `set_amount`, `modify_amount` | The experience does not change |
| `orewyn:player/creative-text` | `PlayerCreativeText` | `player`, `item`, `texts`, `dropped` | `cancel` | The slot keeps what it had, and nothing is dropped |

`experience` is raised for orbs, advancements, `ctx.give_experience`, `ctx.add_experience` and the payments of an enchanting table and an anvil. A cancelled payment makes the work free. A death takes experience without the event ([`death`](#death-and-respawn) decides that), and so does a plugin that sets a level. Only players raise `step-on-block`. A plugin that claims a block hears of the players and mobs on it with the [`step-on` and `fall-on` hooks](blocks.md#steps-and-falls). Like the events below, these change nothing until the plugins have answered.

A creative client makes items with any data, so it can write a text past the events for signs, books and anvils. `creative-text` is raised when such a client puts or drops a stack that carries text: a name, lore, book pages, title and author, sign lines, the name of a player head, and the same inside containers, bundles and the data of the entity or block. `texts` lists each string, also translation keys, their arguments and hover texts. A stack without text raises nothing, and neither does one with the texts of a stack that the server already gave this player.

Its `cancel` fails closed: when your handler traps or misses its deadline, the stack is refused. A moderation plugin also sets `closed = true`, so that it is never paused: see [a check that must answer](#a-check-that-must-answer).

```rust
use orewyn::prelude::*;

fn refuse_links(ev: &PlayerCreativeText) -> Decisions<PlayerCreativeText> {
    match ev.texts.iter().any(|text| text.contains("http")) {
        true => Decisions::new().cancel(),
        false => Decisions::new(),
    }
}
# let _ = refuse_links;
```

`rename-item` is for filters of what players type. The anvil makes nothing until the answer. A client sends the name again for each key: one question at a time is open, and the last name counts. A new name of a filter has at most 50 characters. A `cancel` that times out or traps counts as a cancel. That covers only a plugin that declares `cancel`, so a filter that only replaces names declares it too. A moderation plugin also sets [`closed = true`](#a-check-that-must-answer), so that the instance never pauses it:

```toml
[plugin.events."orewyn:player/rename-item"]
closed = true
decide = { cancel = ["cancel"], name = ["set"] }
```

Without `closed`, a plugin that the instance has paused for its traps hears nothing, and the names pass.

### Clicks in messages

`on_click` makes a text of a message a button for only the player who got it. No command is needed, so nobody else can type it ([ADR-0357](../../adr/ADR-0357-message-clicks.md)):

```rust
use core::time::Duration;
use orewyn::prelude::*;

fn invite(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    // Click 1 with the data "duel:Bob": once, within 30 seconds.
    let accept = Text::plain("[Accept]").on_click(1, "duel:Bob", 1, Duration::from_secs(30));
    ctx.tell(player, &accept)
}
# let _ = invite;
```

React to `PlayerMessageClick` and compare `plugin` with your own ID. Every plugin that subscribes to the event sees every click, so put no secret in `data`. The client gets only a number: it cannot read or change `id` and `data`. The instance drops a click that comes after the time, after the last use, or from a player who did not get it. It takes at least one use and at most a day, with 256 bytes of data. Spans of one message with the same click share its uses. A player holds at most 256 clicks; the oldest goes first. Clicks end when the player leaves the instance, and a move to another instance ends them too. Only `ctx.tell` and the pages of a [book](#books-and-sign-editors) offer them: anywhere else (a title, a dialog, an item, a hover) the text has no click.

### Books and sign editors

`ctx.open_book` shows 1 to 100 pages of styled text as a written book, without giving the player one. A click on a page works as a [click in a message](#clicks-in-messages). `ctx.open_sign_editor` opens the sign editor with four starting lines and no sign in the world; when the player closes it, the plugin gets `PlayerSignAnswer` with the number of the editor and what the lines hold. A player has one editor at a time. Both need `host:dialogs/write`.

```rust
# use orewyn::prelude::*;
fn show(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.open_book(player, &[text!("Page one"), text!("Page two")])?;
    ctx.open_sign_editor(player, 1, ["", "^^^^", "Type a name", ""])
}
# let _ = show;
```

Compare `plugin` with your own ID in the answer, as for a dialog.

### Cookies and transfers

A plugin moves a player to another instance, or to another network, without a proxy. It needs `host:clients/manage`:

```rust
# use orewyn::prelude::*;
fn send(ctx: &mut Ctx, player: PlayerHandle, signed: &[u8]) -> Result<(), Error> {
    ctx.store_cookie(player, "acme:ticket", signed)?;
    ctx.transfer(player, "arena.example.net", 25565)?;
    Ok(())
}
# let _ = send;
```

Behind a [proxy](../clusters.md), `ctx.send_to_instance(player, "arena")` moves the player to the game instance of that name in `cluster.games`, on the connection that the client has: no reconnect and no `allow-transfers`. The call succeeds when the move is asked for. If the proxy cannot make it (no such instance, the player is on it, it refuses them, or their client does not answer for its cookies), it tells the player why and they stay. A plugin of the proxy can [skip the loading screen](../clusters.md#move-with-no-loading-screen) of the move.

The client keeps a cookie through a move or a transfer and until the player leaves the game. A cookie holds at most 5120 bytes. The instance that receives the player needs `allow-transfers = true`.

The plugin there lists the cookies it reads in its manifest, at most 8, and subscribes to the login event:

```toml
# orewyn.toml, in the plugin's table
cookies = ["acme:ticket"]

[plugin.events."orewyn:player/login"]
decide = { cancel = ["cancel"], reason = ["set"] }
```

`PlayerLogin::cookie("acme:ticket")` is then the cookie, or `None` when the client has none. The instance asks the client for each listed name at every login, and at every move to it behind a proxy, and every plugin that subscribes to the login event sees all of them.

**A cookie comes from the client, so it proves nothing by itself.** The player can read it, change it, or make one up, and can show an old one again. Sign what another instance must believe, with a key that both instances have and no client does (an HMAC over the player's UUID, the value and an expiry), and check the signature, the UUID and the expiry at login. Do not store a secret in a cookie.

## Chat

`orewyn:player/chat` is raised for each chat message before anyone sees it. Subscribe with the kinds you use, in `orewyn.toml`:

```toml
[plugin.events."orewyn:player/chat"]
decide = { cancel = ["cancel"], message = ["set"], format = ["set"], recipients = ["remove"] }
```

```rust
use orewyn::prelude::*;

fn check(ev: &PlayerChat) -> Decisions<PlayerChat> {
    if ev.message.contains("secret") {
        return Decisions::new().cancel();
    }
    // `{name}` and `{message}` are filled in by the instance.
    Decisions::new().set_format(Text::plain("[team] {name}: {message}"))
}
# let _ = check;
```

`set_message` changes what was written, `add_recipient` and `remove_recipient` change who sees it (every player by default). The message is plain text: the instance never reads it as markup.

The event holds the text (`message`), whether the player signed it (`signed`) and a name for it (`id`).

A message stays signed when you cancel nothing but change who reads it, or change only the format, so players can report it and hide its author. It goes out without the signature when:

- you replace the text with `set_message`; readers never get the original;
- your format does not hold `{message}` exactly once.

A player without a chat session, for example in offline mode, sends unsigned messages. [`chat-signing`](../configure.md#signed-chat) sets who may chat.

**Remove a message.** `ctx.delete_chat_message(&ev.id)` removes a signed message from the chat of every player of the instance who got it signed. It fails for an unsigned message, which a client cannot remove, and for one that is unknown or older than the newest 1,024. It needs `host:chat/moderate`.

## Commands

Write a method, get a command. Put `#[orewyn::command("...")]` on a method of the handlers block:

```rust
# use orewyn::prelude::*;
#[orewyn::plugin]
struct Warps;

#[orewyn::handlers]
impl Warps {
    /// Goes to a place.
    #[orewyn::command("warp <place:spawn|arena>", needs_player)]
    fn warp(&mut self, ctx: &mut Ctx, cmd: &Command, place: &str) -> Result<Text, Error> {
        let x = if place == "spawn" { 0.5 } else { 40.5 };
        ctx.teleport(cmd.player()?, [x, 100.0, 0.5], [0.0, 0.0])?;
        Ok(text!("Welcome to {place}"))
    }

    #[orewyn::command(
        "warp send <who:players> <to:position>",
        permission = "acme:warp-admin"
    )]
    fn send(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        to: Vec3,
    ) -> Result<Text, Error> {
        for player in who {
            ctx.teleport(*player, to, [0.0, 0.0])?;
        }
        Ok(text!("Sent {} players", who.len()))
    }
}
# fn main() {}
```

That is all. Nothing is declared in `orewyn.toml` except the permissions that the code uses (`host:display/write` for replies), and the plugin builds with `features = ["world-plugin"]` (or `stateful-world-plugin`) on `orewyn`.

The instance does the rest for each command:

- checks what the player typed against the pattern, and says where it is wrong;
- completes words, choices and player names in the client;
- lists it in `/help` and in the client's command list, only for players who may run it;
- stops the start if two plugins have the name, or if it is a command that operates the instance (`help`, `list`, `stop`, `op`, `deop`, `kick`, the bans and the whitelist, `save-*`, `backup`, `pregenerate`, `profiler`, `instance`, `transfer`, `setidletimeout`). Any other built-in name, such as `give` or `teleport`, is yours to take: your command replaces the built-in one, with its other names (`tp`), and a built-in command answers again when your plugin is off. A `execute <chain:text>` of your own shows the client the tree of vanilla's `execute`.

**The pattern** is the name, then words and `<name:kind>` arguments. Words and choices may have capitals, such as `friendlyFire` or `<value:never|hideForOwnTeam>`, and are typed as written; the name of the command and of each argument is lower case. A word can also be `*` alone, as in `random reset *`. The doc comment's first line is the description. Methods with one name are one command with several forms; the most specific form wins, so `warp list` beats `warp <place:word>`.

| Argument | Parameter type |
|---|---|
| `<x:word>`, `<x:a\|b>`, `<x:text>` (the rest of the line, last) | `&str` or `String` |
| `<x:int>`, `<x:int(1..5)>` | `i32` or `i64` |
| `<x:bool>` | `bool` |
| `<x:player>` (a name, or a [selector](../commands.md#selectors) for one player) | `PlayerHandle` |
| `<x:players>` (also selectors for several players, such as `@a[distance=..5]`) | `&[PlayerHandle]` or `Vec<PlayerHandle>` |
| `<x:position>` (three numbers, `~` is where the sender is; as in vanilla, a whole x or z without `~` is the middle of that block, so `10 71 5` is `10.5 71 5.5`) | `Vec3` |
| `<x:decimal>`, `<x:decimal(0.5..2)>` | `f64` |
| `<x:duration>` (as in vanilla: `90` ticks, `4.5s`, `2d`) | `orewyn::cmd::Duration` |
| `<x:item>` (an item ID, with any components, such as `stick[max_stack_size=1]`) | `&str` or `String`, the ID with its namespace |
| `<x:block>` (a block state, such as `oak_stairs[facing=east]`) | `&str` or `String` |
| `<x:world>` (a world ID) | `&str` or `String` |
| `<x:entity>`, `<x:entities>` (a name, a UUID or a selector) | `orewyn::cmd::Entity`; `&[Entity]` or `Vec<Entity>` |
| `<x:offline_player>` (a player's name, online or not, or a [selector](../commands.md#selectors) of players) | `orewyn::cmd::Profile` for one player; `&[Profile]` or `Vec<Profile>` for all that a selector finds |
| `<x:score_holder>`, `<x:score_holders>` (as vanilla: a name that need not be a player, a UUID or a [selector](../commands.md#selectors); `*` for everyone with a score, `score_holders` only) | `&str` or `String`; `&[String]` or `Vec<String>`. The names under which the [scoreboard](data.md#the-scoreboard) keeps them |
| `<x:block_pos>` | `BlockPos` |
| `<x:column_pos>`, `<x:vec2>` (`x z`) | `[i32; 2]`, `[f64; 2]` |
| `<x:rotation>` (yaw and pitch, `~` is the source's), `<x:angle>` (a yaw) | `Rotation`, `f64` |
| `<x:int_range>`, `<x:float_range>` (`5`, `1..5`, `..5`, `3..`) | `orewyn::cmd::Range` |
| `<x:message>` (last; selectors become names for who may use them) | `&str` or `String` |
| `<x:id>`, `<x:resource(mob_effect)>`, `<x:resource_or_tag(item)>` (the client completes the registry) | `&str` or `String`, with its namespace |
| `<x:string>` (a word or quoted text), `<x:uuid>`, `<x:swizzle>` | `&str` or `String` |
| `<x:component>`, `<x:nbt>`, `<x:nbt_tag>` (SNBT, checked), `<x:nbt_path>` | `&str` or `String` |
| `<x:block_predicate>`, `<x:item_predicate>`, `<x:structure>`, `<x:biome>`, `<x:poi>`, `<x:slot>`, `<x:slots>`, `<x:particle>` | `&str` or `String`, as typed |

The values that are text become typed ones with `orewyn::values`, which needs `host:registry/read`:

| Argument | Call | Gives |
|---|---|---|
| `<x:component>` | `ctx.parse_text` | a `Text`; `selector`, `score` and `nbt` parts are not read |
| `<x:item>` | `ctx.parse_item` | an `Item` with its components, read as `give` reads it; `[!max_stack_size]` takes a default away, as `Item::without` does |
| `<x:item_predicate>` | `ctx.parse_item_predicate` | an `ItemPredicate` whose `matches(ctx, &item)` tests an `Item` |
| `<x:particle>` | `ctx.parse_particle` | a `Particle`, also of an item or a vibration; block particles need `host:blocks/read` too |
| `<x:nbt>`, `<x:nbt_tag>` | `ctx.parse_snbt` | a `Tag` |

A chain that no pattern declares, such as that of `execute`, is one `<chain:text>` that the plugin splits itself. `cmd.resolve(ctx, &source, &[Words::Entities("@e[type=cow,limit=1]"), Words::Position("^ ^ ^2")])` resolves its selectors, positions and rotations for a source that the plugin changed; the call returns a `Ticket`, and the values reach `#[orewyn::resolved]` in `resolved.answer`. Each `Entity` in them has its `world`, `position` and `rotation` as they are at that time, which is what `at` and `rotated as` take ([ADR-3684](../../adr/ADR-3684-a-source-says-its-anchor.md)). `resolved.run` goes on as part of the same command. It needs `host:commands/run`, and a selector a level of 2. One call takes at most 128 words, which match at most 65,536 entities and players together; past a limit the result is an error.

**Listing commands:** `cmd.fetch_commands(ctx, &source)`, or `ctx.fetch_commands` outside a command, asks for the commands that a source may run, those of every plugin among them, as `help` shows them. The call returns a `Ticket`, and a method with `#[orewyn::fetched_commands]` gets a `Listed` whose `answer` holds each command's `name`, `aliases`, `description` and `ways`. A way is the words after the name, such as `<player> [reason]`. A source without a player gets no way that needs one. Keep the command open with `cmd.later` to answer it from there. It needs `host:commands/run`, and a plugin gets at most 64 lists in a tick.

A predicate reads what vanilla's `clear` reads: every test, every sub-predicate after `~`, and the item's default components. The instance matches it, so `predicate.matches(ctx, &item)` is one host call for each item.

A vibration that flies to an entity is shown only where an entity or a player has the UUID.

A command that changes something answers with `cmd.succeed(ctx, message)` instead of returning the message: the sender hears it unless the game rule `send_command_feedback` is off, the other operators see it as a grey line, and the log gets it while `log_admin_commands` is on, [as for a built-in command](../commands.md#what-operators-hear). It needs `host:display/write`.

A player argument gives a handle. `ctx.player_name(player)` gives the name of a player who is online, to name the targets in the answer as vanilla does; `ctx.online_players()` gives everyone who is online, for a command that speaks to all or targets everyone by default. Both need `host:players/state`. `ctx.seed(world)` and `ctx.game_time(world)` give the seed of a world and the ticks it has run, and `ctx.world_of(player)` the world a player is in; all three need `host:worlds/read`.

The registries of `resource` and `resource_or_tag` are `attribute`, `banner_pattern`, `block`, `damage_type`, `enchantment`, `entity_type`, `game_rule`, `item`, `mob_effect`, `particle_type`, `point_of_interest_type`, `potion`, `sound_event`, `worldgen/biome`, `worldgen/configured_feature` and `worldgen/structure`. The instance does not check that an entry is in the registry. Vanilla's other argument types are choices, such as `<mode:survival|creative|adventure|spectator>`, or words, such as a team or an objective of your own.

A parameter of the wrong type does not compile. A name that fits no player online is answered with "No player was found", and other wrong values with vanilla's words; the method is not called. An `Entity` is what the entity was when the command ran: UUID, type, position and, for a player, its handle.

**Optional arguments** are written `[name:kind]`, after all others, and take an `Option`:

```rust
# use orewyn::prelude::*;
# #[orewyn::plugin]
# struct Warps;
# #[orewyn::handlers]
# impl Warps {
    #[orewyn::command("back [spot:position]")]
    fn back(&mut self, _ctx: &mut Ctx, _cmd: &Command, spot: Option<Vec3>) -> Text {
        text!("Back to {}", if spot.is_some() { "there" } else { "spawn" })
    }
# }
# fn main() {}
```

**Completions of your own.** A second method completes one argument with words that you know only when asked, such as the warps that players have made. The instance shows those that start with what is typed, at most 100. It needs `host:display/write`.

```rust
# use orewyn::prelude::*;
# #[orewyn::plugin]
# struct Warps;
# #[orewyn::handlers]
# impl Warps {
#     #[orewyn::command("home <name:word>")]
#     fn home(&mut self, _ctx: &mut Ctx, _cmd: &Command, _name: &str) {}
    #[orewyn::suggests("home <name:word>", "name")]
    fn homes(&mut self, _ctx: &mut Ctx, _at: &PlayerCommandSuggest) -> Vec<String> {
        // A real plugin lists the homes of `at.player`.
        Vec::from([String::from("base")])
    }
# }
# fn main() {}
```

`at.line` is the line so far, so the words can depend on the arguments before.

**The answer** is what the method returns: nothing, a `Text`, a `String`, a `&str`, or a `Result` of one of these, whose error is shown in red. `cmd.reply(ctx, ...)` sends more lines. `cmd.sender` is the player who typed it.

**Aliases:** `alias = "tp"` in the attribute of `teleport <target:player>` also runs the method for `tp <target:player>`. Give the key once for each other name.

**Without a player:** standard input and RCON run every command, and `cmd.sender` is then `None`; `cmd.reply` and the returned message answer them. A method that acts on a player says `needs_player` in the attribute, so that they are refused, and reads the player with `cmd.player()?`. The position of `~` without a player is `0 0 0` of the default world.

**An answer in a later tick:** what a method starts, such as `ctx.fetch_data`, is answered ticks later, when standard input and RCON have their answer already. `cmd.later(ctx)` keeps the command open and returns a `Later` to keep. Its `reply` and `set_result` answer the sender, player or not, and `done` ends the command ([example](data.md#answer-a-command-after-a-read)). Call `later` after the calls that can fail, so that no command stays open for an answer that never comes. A command that is not done after 100 ticks ends with what was said and a note. RCON itself gives up after 10 seconds. A command that `execute` or a function runs does not wait: its answer and result are those of its method. `later` needs `host:display/write` ([ADR-0757](../../adr/ADR-0757-a-command-waits-for-a-later-answer.md)).

**Signed messages:** an argument `<x:message>` is vanilla's `minecraft:message`, which the player's client signs. To send it on with that signature, give `ctx.send_player_message` the reader, `cmd.message()` and a `MessageLine` (`orewyn::message`): the chat type, such as `MessageType::Incoming` of a private message, the name that it shows, the other side and the text. While the text is what was typed, the reader can report it; a changed text arrives without a signature, as in chat. It needs `host:players/message`. The instance keeps the newest 1,024 messages. With `chat-signing = "require"`, a command with such an argument and no valid signature does not run.

**Where it runs:** `/execute` and functions run plugin commands as they run built-in ones. `cmd.executor()` is the entity or player that `@s` means, or `None`; `cmd.player()` is that player, which `execute as` changes, while `cmd.sender` stays who sent the line. `cmd.world()`, `cmd.position()`, `cmd.rotation()` and `cmd.level()` give the rest of the source. In a function nobody hears the command: `cmd.reply` and the returned message say nothing.

**Result:** `return run` and `execute` read a number from a command: 1 when the method returns no error, 0 when it returns one. `cmd.set_result(ctx, n)` gives another, as a command that counts does. What the method changes is applied before the next line of a function runs. Both need `host:display/write`. Only the plugin of a command reaches its answer and result: what another plugin says to its number goes to the log only.

**Running a command:** `cmd.run(ctx, source, line, tag)` runs a line as `execute` does, after the method returns. Start from `cmd.source()` and change what differs: the executor, the place, the world, who hears it. Set `eyes` to count `^` and `facing` from the eyes of the executor, as `anchored eyes` does. A change of the position, as with `positioned`, sets it back to `false`. Keep the source, and not a new one, when you run a line later: it carries the rights of what started the command, such as a function that keeps the caller's denials or a sign. Outside a command, `ctx.run_command(&CommandSource::server(world), line, tag)` does the same. With a `tag` other than 0, a method with `#[orewyn::command_ran]` gets a `Ran` with the tag, the result and `success()`; a line run for a waiting command passes its result on with `ctx.command_result(console, result)` when `ran.console` is `Some`. A result is what `return run` would read. Both need `host:commands/run`; `command_result` needs `host:display/write`. For a line with a tag that calls functions, such as `function #acme:start`, the result is the sum of what they return. A function that they call does not count. Without a returned value the result is 1, or 0 when the line failed. `ran.output` is the text of the last message that the line said, also when the source hears nothing, or an empty string.

The level is the lowest of what `source` says and what the line may have. That is 2, except when an operator of level 3 or 4 typed a command of this plugin, or one waits for it on standard input, RCON or a function: then it is theirs, so `cmd.run(ctx, &source, "ban Bob", 0)` bans for an operator of level 3 and does not for anyone below. A typed command gives its level in the tick in which it was typed and to that sender only; a line run later, from a task or a saved source, has level 2 at most. A command that a function or `execute` runs is different: its lines run in that sequence, after the method returns and before the next line of the function. They count against `max_command_sequence_length`, so a function that calls itself through a plugin goes as deep as with the built-in `function` ([ADR-3690](../../adr/ADR-3690-plugin-lines-run-from-the-function-stack.md)). The command has ended by then, so its `command_result` does nothing, and a `return run` that ran it gets the value of its first line. Outside a function, a command that runs commands goes at most 32 deep. A tick runs at most 65,536 lines, or `max_command_sequence_length` where that is more; a line past a limit is not run, is logged and gets no answer.

The lines of a plugin run as many commands of plugins in a tick as `max_command_sequence_length`, its own and others', by whatever way the line reaches them: one over that does not run and has the result 0, and the sender is told once. A plugin gets at most 64 answers in a tick, and the rest come in the next ticks, in order; the answers to lines of a running function or `execute` come at once. A command that waited for a later answer has ended by then, so its `command_result` does nothing, and the level it gave is gone. While 65,536 answers of a plugin wait, none of its lines run.

**Words of your own:** `cmd.resolve(ctx, source, &[Words::Entities("@e[type=pig]")])` resolves words that the method parsed itself, as a command of `source` would, and `#[orewyn::resolved]` gets a `Resolved` with one value for each. It needs `host:commands/run`. A chain such as that of `execute` takes several steps: `resolved.resolve` asks for the next words, `resolved.run` runs a line, and `resolved.set_result` gives the command its result, as `cmd.set_result` does. Both keep `resolved.console`, so the command answers standard input and RCON with `ctx.answer_console` after any number of steps. This works in a function too, where the words are resolved before the command ends. `Words::Function("acme:start")` runs a function or a tag as `execute if function` does, and its value says whether it passes. A chain that ends in `run` runs its line with a tag, and passes `ran.result` on with `ctx.command_result` for a command block.

**Running a function:** `cmd.run_function(ctx, source, "acme:start", "{n: 1}", tag)` and `ctx.run_function` run a function or a tag (`#acme:all`) as the built-in `function` does, also while a plugin holds that name. A `return` in the function ends it, and a command that waits for a result gets what the function returns. A plugin that holds `return` ends the function that runs its command with `ctx.end_function(value)` (`return fail` is 0) or `cmd.return_run(ctx, source, line)` ([ADR-3186](../../adr/ADR-3186-calls-for-the-command-ports.md)). They need `host:commands/run`, and count as lines of `run`.

**From a sign:** a click on a sign can run a command, at operator level 2 and with `~` at the middle of the sign. `cmd.sign` is then the sign's position, and `cmd.reply` and the returned message say nothing, as vanilla runs it in silence. A method that messages the sender another way checks `cmd.sign`.

**Who may run it:** everyone, unless the attribute says `level = 1..4` (the operator level) or `permission = "acme:name"`, a named permission of the manifest:

```toml
[plugin.named-permissions]
"acme:warp" = 2            # the operator level that has it
"acme:muted" = {}          # no level: nobody has it until a permission plugin allows it
"acme:vip" = { description = "Joins the VIP lounge" }   # no level, with a description
"acme:mod" = { level = 2, description = "Moderates" }
```

A permission without a level is for a marker such as a muted or a VIP player. No operator has it. Standard input and RCON have every permission, so they run a command that needs it. `[commands.permissions]` can give it a level, or take the level of another away with `false`.

Every command has a permission. Without `permission = …` it is named after the command's words, such as `acme:command.warp.mode`, also for a command that everyone may run. An `alias` has the permission of its command. An admin changes the level of each with `[commands.permissions]` in the config. `ctx.has_permission(player, "acme:warp")` (permission `host:clients/read`) checks one elsewhere. A [permission plugin](data.md#permissions-of-players) can allow or deny each to single players, and the command follows it. A permission or cluster service name is visible ASCII, with no space; a manifest with another does not load. One plugin declares a name: a start or a reload is refused when two plugins declare it, or when one declares the name that a command of the other generates.

**A click that runs a command** (a span of text, a dialog button, a written book) needs no permission: the command runs as the player who clicks. When the command needs an operator level, the client shows an operator the whole command and asks before it runs. A command that everyone may run is not asked about, so one that costs the player something, such as paying money, asks for itself. A name that runs alone only with a level, but has words everyone may use (`/arena` beside `/arena join`), asks an operator for those words too.

**To watch or stop any command**, subscribe to `orewyn:player/command` and set `cancel` in `decide`. `name()` and `args()` are the line as typed, and `player` is `None` for standard input and RCON.

## Plugin-defined events

A plugin defines an event in its manifest and raises it with `ctx.raise("acme:shop/opened", bytes)`. Other plugins subscribe with the same `on` attribute. One installed plugin defines an event: a start or a reload is refused when two define it, also when one of them is off. Only that plugin can raise it, and the payload is at most 64 KiB: the server drops any other raise and logs a warning. To let another plugin cause your event, offer it a contract and raise the event yourself. See the [events guide for admins](../events.md) for how the host orders decisions.

## Menus and stations

A menu shows items that no click moves (`host:menus/write`), and can have [slots that the player fills](#slots-that-the-player-fills). `Menu::new(rows, title)` is a chest; `Menu::on(screen, title)` is another vanilla screen, with the slots numbered as vanilla numbers them. What a player types in an anvil's field raises `orewyn:player/menu-text`, which a moderator can [refuse](#refused-text). Vanilla's field works only while slot 0 holds an item, and each key raises an event with the whole text.

```rust
use orewyn::prelude::*;

fn rename(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let tag = MenuItem::new("name_tag").name(text!("New name"));
    ctx.open_menu(player, 1, &Menu::on(Screen::Anvil, text!("Rename")).item(0, tag))
}

fn workbench(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.open_station(player, Station::Crafting)
}
# let _ = (rename, workbench);
```

### Slots that the player fills

`Menu::open_slot` lets the player put items into a slot and take them out, with every click that a chest takes. The slot holds no item of the menu; all other slots stay locked. `ctx.menu_items` reads what lies in the open slots, such as when the player clicks a button of the menu.

```rust
use orewyn::prelude::*;

fn recycler() -> Menu {
    let button = MenuItem::new("lime_dye").name(text!("Recycle"));
    Menu::new(1, text!("Recycler")).open_slot(0).item(8, button)
}

fn clicked(ctx: &mut Ctx, click: &PlayerMenuClick) -> Result<(), Error> {
    if click.slot == 8 {
        let items = ctx.menu_items(click.player, click.menu)?;
        ctx.tell(click.player, &format!("{} stacks", items.len()))?;
    }
    Ok(())
}
```

- What lies in the slots goes back to the player when the menu closes: by the player, by `close_menu`, by another screen, at death or on a change of worlds. It is dropped if the inventory is full. Read it before you close the menu.
- Opening the same number again keeps what lies in the slots that stay open and gives back the rest.
- A click in the player's own inventory raises no `menu-click`, also when a shift click moves a stack into the menu.
- An anvil has no open slots, and a dead player gets no menu with them.

### The trade screen of a mob

`ctx.open_trades` shows a player the villager screen on a mob, with your own offers. Name the mob by your number for one that your plugin spawned, or by `EntityName::Uuid` for any entity. The player pays and takes what is bought as on a villager, and `orewyn:player/menu-trade` says which offer was taken and how often.

```rust
use orewyn::prelude::*;

fn stall(sold: u32) -> TradeMenu {
    let bread = Trade::new(MenuItem::new("emerald"), MenuItem::new("bread").count(6));
    TradeMenu::new(text!("Baker"))
        .level(1, sold)
        .trade(bread.uses(sold, 12).xp(1))
}

fn open(ctx: &mut Ctx, player: PlayerHandle, mob: u32, sold: u32) -> Result<(), Error> {
    ctx.open_trades(player, 1, mob, &stall(sold))
}
# let _ = open;
```

- Call it on `orewyn:player/interact-entity`, when the target is your plugin's mob.
- To change the offers while the screen is open, call it again with the same number and mob. State the uses that each offer has by then: an offer with all its uses taken is closed.
- `Trade::second` adds a second cost, and `Trade::price` moves the first cost by demand and a special price as vanilla does. A screen has 1 to 64 offers.
- `TradeMenu::level` shows the level bar, level 1 to 5. Without it there is none.
- The screen closes when the mob is gone or the player walks away, and `orewyn:player/menu-closed` names it. `ctx.close_menu` closes it too. What lies in the payment slots goes back to the player.
- Nothing opens when the mob has no hit box, the player is too far, dead or a spectator, or another player trades with the mob.
- A trade gives the player no experience, statistic or advancement. Give those yourself on the event.

A plugin that shears gear off a mob does it at `orewyn:player/interact-entity`, which it has to be able to cancel. `ctx.mobs_near` tells what the mob wears (permission `host:entities/read`). When the slot holds something that shears take off, cancel the event. A decide handler changes nothing, so keep the mob and, in a `#[orewyn::tick]` system, empty the slot with `equip_any` and tell the advancements with `raise_player_sheared_equipment` (permission `host:progress/write`). Leave the event alone for a mob that wears nothing, so that the click still mounts it.

```rust,ignore
// test/plugins/progress/src/lib.rs
/// A decision changes nothing, so this runs in the tick after it.
fn shear(ctx: &mut Ctx, shorn: &Shorn) -> Result<(), Error> {
    ctx.equip_any(shorn.mob, &[(EquipmentSlot::Saddle, None)])?;
    ctx.raise_player_sheared_equipment(shorn.player, shorn.mob, &shorn.saddle)
}
```

A villager trade counts for advancements when your plugin tells of it with `raise_villager_trade` (permission `host:progress/write`): the player, the UUID of the entity that they traded with and the item that they got. A `minecraft:villager_trade` criterion then matches as in vanilla, on the `item` and on the type of the `villager`, in an advancement of a data pack too. The entity is in the player's world; nothing happens when there is none. A shift click that takes an offer several times is several trades to vanilla: call it once for each.

```rust
# use orewyn::prelude::*;
# fn bought(ctx: &mut Ctx, player: PlayerHandle, villager: orewyn::Uuid) -> Result<(), Error> {
ctx.raise_villager_trade(player, villager, &Item::new("bread").count(6))?;
# Ok(())
# }
# let _ = bought;
```

To run the trade of the villagers of a world, whose instance has none of its own:

1. React to `orewyn:player/interact-entity` with a villager, and read its data with `ctx.fetch_data` (permission `host:nbt/read`).
2. At `#[orewyn::data_read]`, build the offers from `Offers`, `VillagerData` and `Xp`, and open the screen with `EntityName::Uuid`. A villager with no offers yet draws them from the files `trade_set` and `villager_trade` of `host:vanilla-data`.
3. At `orewyn:player/menu-trade`, write the uses, the experience and the level back with `ctx.merge_data` (permission `host:nbt/write`), and tell the advancements with `raise_villager_trade`.

The test plugin [`trades`](../../../test/plugins/trades/src/lib.rs) does this.

## Stations with no block

`open_station` opens a station that works as a placed one does, with no block: `Crafting`, `Stonecutter`, `CartographyTable`, `Smithing` or `EnderChest` (the player's own). What lies in it goes back to the player when it closes.

## A check that must answer

A moderator of what players type uses [`#[orewyn::moderate]`](moderation.md), which does all of this for every kind of text.

An event goes on as if your plugin were not there when your handler traps or is late. A plugin that moderates what players write must not let that happen. Set `closed = true` on each event that it checks:

```toml
[plugin.events."orewyn:player/chat"]
closed = true
decide = { cancel = ["cancel"], message = ["set"] }

[plugin.events."orewyn:player/command"]
closed = true
sets = ["cancel"]

[plugin.events."orewyn:player/edit-sign"]
closed = true
decide = { cancel = ["cancel"], lines = ["set"] }

[plugin.events."orewyn:player/edit-book"]
closed = true
decide = { cancel = ["cancel"], pages = ["set"], title = ["set"] }

[plugin.events."orewyn:player/creative-text"]
closed = true
sets = ["cancel"]

[plugin.events."orewyn:player/rename-item"]
closed = true
decide = { cancel = ["cancel"], name = ["set"] }
```

- The event is cancelled when the handler traps or misses the hard deadline, when no handler is for the event, and when the host drops one of its decisions, such as a text that is too long.
- The player is told that the text was not checked and can send it again.
- The plugin is never paused, and it stays on until the next start. The instance does not start when the plugin is on and does not load.
- Commands from the console, RCON and functions run without the answer.
- A command of a player runs without the answer when it has no free text: its arguments are only choices, numbers, times, places, flags, UUIDs and players, such as `/gamemode creative` or `/tp Ann 0 64 0`. A selector with options, such as `@e[type=cow]`, a word such as an item ID, and a line that matches no command count as free text ([ADR-3525](../../adr/ADR-3525-commands-without-free-text-need-no-answer.md)).
- The event must have a `cancel` field, and the plugin must decide it.

To tell the player why you cancel, add `reason` to `sets` and answer `Decisions::new().cancel().set_refusal("...")`. Every event with typed text has the field.

To make chat wait instead of refusing it, add `hold = true`, as the next section says ([ADR-3521](../../adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).

## Chat that waits

A plugin that filters chat or picks who reads it can ask that no line passes while it does not answer:

```toml
[plugin.events."orewyn:player/chat"]
hold = true
decide = { recipients = ["remove"] }
```

A line that the plugin did not answer about waits, with every later line, and is tried again each second. The plugin is not paused for its traps. The queue takes 256 lines. The oldest line is given up after 30 tries, and its sender is told ([ADR-3216](../../adr/ADR-3216-chat-waits-for-a-plugin-that-holds-it.md)). Without `hold`, a line goes out as if the plugin were not there.
