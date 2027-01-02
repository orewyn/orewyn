# Advancements and statistics

`orewyn::vanilla::progress` is the core of advancements in the [advancements milestone](../milestones/advancements.md) ([ADR-0132](../adr/ADR-0132-the-orewyn-progress-crate.md)). A running instance awards those of data packs and plugins; it holds none of vanilla's, which a plugin brings (Fallow's `fallow:advancements` does). The kernel reports what players do ([ADR-0285](../adr/ADR-0285-the-kernel-reports-deeds.md)), the client gets the screen, the toast and the chat message (unless the game rule `show_advancement_messages` is off), completion pays experience and unlocks recipes, and progress is saved in `players/advancements/<uuid>.json` of the default world, or in the [cluster service](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md). [Statistics](#statistics) are stored and shown.

## Parts

- **Catalogue**: every advancement, built from the [data packs](#data-pack-advancements) and the JSON of plugins: the tree, criteria, requirements, rewards, display data and positions ([ADR-0136](../adr/ADR-0136-siblings-are-laid-out-in-identifier-order.md)). It is immutable and shared.
- **Progress**: one player's criteria with their times. `handle` takes a trigger event, `grant` and `revoke` serve commands, and `take_update` gives the client's changes: what became visible or hidden, and the progress of visible advancements.

## Data pack advancements

The `advancement` folders of the default world's [data packs](../guides/worlds.md#data-packs) are read at the start and at each reload ([ADR-0708](../adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)). A plugin's advancement wins over a pack's of the same name, except under `minecraft:`. There the packs win, whether they give the name or a filter takes it away, so that a pack changes a plugin's vanilla tree as it changes the server's ([ADR-3184](../adr/ADR-3184-data-packs-win-over-plugins-under-vanillas-names.md)).

A pack's advancement passes the checks of a plugin's: every condition can be checked, and the icon and texts are ones that a client reads. One that fails is named in the log and left out, and a plugin's of its name under `minecraft:` does not show. So does an advancement with a part that is not checked. An advancement whose parent is not there is left out too.

A `function` reward runs the pack's function of that name in the next tick, as in vanilla: as the player, at operator level 2, with nothing said. The plugin event is raised as well.

## Plugin advancements

A plugin with `host:advancements/write` adds advancements in a reaction to `orewyn:advancement/load` ([ADR-0392](../adr/ADR-0392-plugins-add-advancements.md), [guide](../guides/sdk/events.md#advancements)). They complete from the same triggers as vanilla's. A plugin may also add under `minecraft:`, up to 4096 ([ADR-0782](../adr/ADR-0782-plugins-add-vanillas-advancements-when-they-are-off.md)). A reload or a plugin turned off takes them off the screen, and the players' progress is kept.

| Reward | Given as |
|---|---|
| `experience`, `recipes` | As vanilla |
| `loot` | A roll of each table, plugin tables too, into the inventory; what does not fit drops |
| `function` | The [function](../guides/commands.md#functions) of a data pack that has the name, and the event `orewyn:advancement/reward`, which plugins react to |

## Plugins and progress

A plugin reads, grants and revokes advancements, reads and changes statistics and shows toasts with `host:progress/read` and `write`, tells the advancements of an eye of ender that it threw ([ADR-0681](../adr/ADR-0681-plugins-tell-advancements-of-an-eye-of-ender.md)), unlocks and locks the recipes of a player's recipe book ([ADR-0821](../adr/ADR-0821-plugins-give-and-take-recipes.md)), and hears of completions, revokes and counted changes ([ADR-0379](../adr/ADR-0379-plugins-change-progress.md), [guide](../guides/sdk/events.md#a-players-progress-and-toasts)).

## Statistics

`orewyn::model::statistics` holds the counters by type and key, with the changes since the client last asked. A key is kept by its registry ID, so counting copies no text; the custom statistics, which hold the counters of time, are one list by ID ([ADR-3862](../adr/ADR-3862-statistics-are-counted-by-number.md)). Plugins count them (Fallow's `fallow:statistics` does, by vanilla's rules), from the events of [what a player did](../guides/sdk/events.md); the instance counts none. The statistics screen asks for them, and they are saved in `players/stats/<uuid>.json` of the default world ([ADR-0286](../adr/ADR-0286-statistics-travel-with-the-player-data.md)), or in the cluster service ([ADR-0459](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)). So `time_since_death` and `time_since_rest`, which [phantoms](world-rules.md) read, start over only when a plugin says so.

## Triggers

A trigger event is a `Trigger` and a tree of facts ([ADR-0133](../adr/ADR-0133-triggers-as-a-table-with-three-valued-conditions.md)). The table in `crates/orewyn-behaviour/src/progress/trigger/mod.rs` names the condition fields and facts of each trigger. A fact that is missing leaves a condition undecided; it is never guessed. Criteria are indexed by the subject of the event ([ADR-0134](../adr/ADR-0134-criteria-are-indexed-by-subject.md)).

### Item predicates

An item predicate reads `items`, `count`, and these components of a stack ([ADR-1342](../adr/ADR-1342-item-facts-carry-the-components.md)):

| Part | What is checked |
|---|---|
| `components` | `minecraft:damage`, `minecraft:item_name` and `minecraft:banner_patterns`, each exactly |
| `predicates` | `minecraft:enchantments` by name and level, and `minecraft:jukebox_playable` without a song |

Another part is not checked: the catalogue lists it, and a pack or plugin advancement that has one is refused. Every part that vanilla's advancements use is checked. `husbandry/repair_wolf_armor` waits for its mob to do its part. `adventure/voluntary_exile` is earned for a kill of a raider that wears the ominous banner, which the plugin that runs the raid gives its captain. The weapon of a blow is told without components, so a condition on them is undecided.

### What feeds each trigger

| Trigger | Fed by, or what it waits for |
|---|---|
| `tick`, `location` | Once a second for each player. A location's biome, dimension and the structures with a piece there are known. The player's `vehicle` is known on every trigger, with its type and the type of each `passenger`. The structures are read through the world's spawning provider, so a world without one has none. `stepping_on` is the block under the middle of the feet of a player on the ground |
| `inventory_changed` | A slot of the player's inventory that changed since the last tick |
| `placed_block` | Placing a block |
| `item_used_on_block`, `any_block_use`, `default_block_use` | Using a block: an item on it, either way, and a use that does not use the item. Whether a campfire's smoke reaches the block, up to five blocks above a lit one, is told with it. Binding a compass to a lodestone is one of these uses |
| `enter_block` | The block at the feet or the head, when it is new there |
| `changed_dimension`, `nether_travel` | The player's dimension type changing. Where it left the overworld is not kept over a restart |
| `filled_bucket` | A use that turns the held item into a bucket, and catching a fish, axolotl or tadpole with one |
| `item_durability_changed` | A tool that wears |
| `player_generates_container_loot` | Opening a container that fills from its loot table, and a plugin telling of loot that it rolled itself |
| `recipe_unlocked` | A recipe new to the recipe book |
| `recipe_crafted` | Taking a crafting result that the recipe book has, or that a special recipe makes, such as the decorated pot's. Taking the result of a smithing table tells its recipe. With either: the stacks that it was made of |
| `crafter_recipe_crafted` | A plugin that runs a crafter and tells of it, with the recipe and the ingredients |
| `hero_of_the_village`, `voluntary_exile` | A plugin that runs a raid and tells of it |
| `cured_zombie_villager` | A plugin that cures a zombie villager and tells of it, with both entities |
| `bee_nest_destroyed` | A plugin that breaks a nest or a hive and tells of it, with the block, the tool and the number of bees |
| `consume_item` | Finishing a food or a drink, one that a plugin claims too, with the stack as it was before |
| `using_item` | Each tick of any use over time: food, drink, a bow, crossbow or trident, a shield, a spyglass, a goat horn, a spear, a bundle or an item that a plugin holds in use. A spyglass also tells the type of what the player looks at, `looking_at`: the first entity on the view within 100 blocks that no block hides. No other trigger tells it, and the ender dragon is one box, not its parts |
| `player_hurt_entity`, `entity_hurt_player` | A blow that hurts a player or a mob, by a swing, a projectile or anything else, told to a player who was hit and to a player who struck. With it: the damage type, the direct entity and the one behind it. What was struck is told as a killed entity is. A direct entity that is the player is also told with what it holds and wears. And whether a shield blocked it: one that a shield stops fully is told too |
| `player_killed_entity` | A player killing a mob or another player, with the killing blow. The [killed entity](../adr/ADR-3726-one-description-of-an-entity-for-advancements.md) is told with its type, place, distance from the player, baby or not, what it holds and wears, the body of an animal too, and its variant. No other flag is known |
| `entity_killed_player` | A player killed by another player, with the killing blow |
| `used_ender_eye` | A plugin that throws an eye of ender and tells of it |
| `villager_trade` | A trade on a villager's screen, and a trade that a plugin runs and tells of. A condition on more than the type of the villager and the ID and count of the item is undecided |
| `player_sheared_equipment` | A plugin [shearing gear off a mob](../adr/ADR-3506-a-plugin-shears-gear-off-a-mob.md) and telling of it. A condition on more than the type of the mob and the ID, count and components of the item is undecided |
| `player_interacted_with_entity`, `thrown_item_picked_up_by_entity`, `thrown_item_picked_up_by_player` | A plugin [telling of an item](../adr/ADR-3743-plugins-tell-advancements-of-items-passed-with-mobs.md) that a player used on a mob, that a mob picked up or that a mob threw to the player. The mob is told as a killed entity is |
| `allay_drop_item_on_block` | A plugin telling of the item that an allay dropped at a block |
| `used_totem` | A plugin [saving a player](../adr/ADR-3484-plugins-alone-run-the-totem-of-undying.md) with a totem of undying |
| `killed_by_arrow` | An arrow of a player's bow or crossbow killing. One that pierces tells all that it has killed |
| `levitation` | Each tick of a player with levitation, with the way and the time since it started |
| `spear_mobs` | A spear that is held up hurting, pushing or unhorsing someone, with how many players and mobs it has met since it was raised. `count` is the least that holds, and a jab does not feed it |
| `kill_mob_near_sculk_catalyst` | A plugin whose catalyst blooms and tells of it, with a mob that a player [killed](../adr/ADR-3745-plugins-tell-advancements-of-raids-cures-and-hives.md) and the killing blow |
| `shot_crossbow` | Shooting a loaded crossbow |
| `effects_changed` | A status effect that the player got, kept longer or lost, told with those it has then. Its source is the one that a plugin named with `add-effect-from`; any other change has none |
| `channeled_lightning`, `lightning_strike` | A bolt that a trident called, and a bolt that goes out near the player |
| `fishing_rod_hooked` | Reeling in a fishing rod with a catch, or with an item on the bobber. Which entity the bobber hung on is not told, so a condition on it is undecided |
| `target_hit` | A player's projectile hitting a target block, with the signal of the hit and the way from the player |
| `avoid_vibration` | A sneaking player who moves or shoots within range of a plugin's [listener](../guides/sdk/data.md#hear-vibrations) that counts and hears no other, as vanilla's sculk sensors and warden count |
| `bred_animals` | A baby of two animals that the player fed. A condition on more than the type of the parents or the child is undecided |
| `tame_animal` | Taming an animal, told as a killed entity is |
| `summoned_entity` | A golem or the wither built from blocks, told to the players within 5 blocks of a golem and 50 of the wither. And a mob that a plugin built and [tells of](../adr/ADR-3696-plugins-tell-advancements-of-a-built-mob.md) |
| `construct_beacon` | A beacon beginning to shine, told to the players near its pyramid |
| `brewed_potion` | Taking a potion out of a bottle slot of a brewing stand |
| `enchanted_item` | A press of an enchanting table's button |
| `started_riding` | A player getting on a vehicle or mob, and anyone getting on [beside them](../adr/ADR-3732-riding-is-looked-for-each-tick.md). Not a join that finds them seated |
| `ride_entity_in_lava` | Each tick of a ride through lava after the first, with where it went in and how far the player is from there |
| `slept_in_bed` | Lying down in a bed |
| `slide_down_block` | Moving down in the air against the side of a honey block, which also starts the fall again |
| `fall_from_height` | A fall that ends alive: a landing, or what starts it again, such as water or a ladder. A teleport ends it untold |
| `fall_after_explosion` | The top of the throw of a wind burst, with the distance from where the burst threw the player. Other explosions do not feed it yet |
| `impossible` | Never fires, as in vanilla |

## Visibility

As vanilla: an advancement with a display is shown when it or a descendant is done, or when a done one is among its two nearest ancestors, unless it is hidden. A tree with no display, such as the recipe advancements, is never sent.

## Player files

The formats of vanilla's `advancements/<uuid>.json` and `stats/<uuid>.json` ([ADR-0135](../adr/ADR-0135-player-files-keep-what-they-do-not-understand.md)). Times are `yyyy-MM-dd HH:mm:ss Z` and come from the caller: the instance's clock, so a replay has no advancements. A test loads and saves the files that the vanilla server wrote (`crates/orewyn-behaviour/tests/fixtures/player-files/`), so both formats stay readable and unchanged in meaning.

## Left for later

The triggers that wait in the table above, item components in toasts' icons.
