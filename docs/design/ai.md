# AI

Status: pathfinding with its host service for plugins, the movement of mobs that walk ([ADR-0274](../adr/ADR-0274-living-entities-on-physics.md)), the goal selector and brain, the spawn cycle, with plugins' spawn rules, and the animals of newly generated chunks are built (the mob AI milestone, in part). The sensors of living entities and players have their host service. `orewyn::mobs` and the mob template are built ([ADR-0276](../adr/ADR-0276-plugin-mobs-steer-through-one-batched-call.md)). Cows, mooshrooms, pigs, rabbits, sheep and zombies run goals ([vanilla mobs](#vanilla-mobs)); no vanilla mob runs a brain yet.

## Pathfinding

A native service in `orewyn::kernel::path` ([ADR-0165](../adr/ADR-0165-pathfinding-as-a-batched-service.md)).

| Piece | What it does |
|---|---|
| `PathWorld` | The world as pathfinding sees it: a `PathBlock` for each position, and box collisions. `MapWorld` draws one from ASCII layers for tests |
| `Mover` | A mob's size, position, mode (walk, swim, fly, climb), flags and costs (`Malus`) |
| `find_path` | One search with vanilla's A*: the path, partial if the target cannot be reached |
| `PathService` | Queue, limit of visited nodes per tick, pool jobs, cache, outcomes in entity-ID order |

Numbers are those of the 26.4.1 classes.

### For plugins

`host:paths/query` ([ADR-0272](../adr/ADR-0272-plugins-ask-for-paths.md)): a plugin with the permission `host:paths/find` asks for many paths in one call and gets them in later ticks. A query with `can_walk_on_lava` walks on lava as a strider does ([ADR-2649](../adr/ADR-2649-a-query-can-walk-on-lava.md)): lava costs nothing, and a mob in lava starts at its surface.

| Limit | Value |
|---|---|
| Nodes visited by one world in a tick | 5,000, passed by less than one search |
| Waiting queries of one plugin | 1,024; a call past that fails with `busy` |
| Width and height | over 0, at most 4 |
| Follow range | at most 64, so one search visits at most 1,024 nodes |
| Fall, targets | at most 32 blocks, 1 to 8 |

### Parity with vanilla

`crates/orewyn/tests/path/recording.json` holds, for each case of `cases.json`, the blocks, what the mob is, and the path that a vanilla server found. The test `kernel::path_vanilla` asks `find_path` the same and wants the same nodes, types, costs, target and distance. The cases cover walking, climbing, swimming and flying.

What each block state is to pathfinding comes from `reports/path.json`, which `cargo xtask extract-data` writes with the server's classes (`java/PathReport.java`) and `PathStates` reads. The report gives the path type of a block in no block tag, and `PathStates` applies the block tags of the world's packs, such as `#minecraft:fences` and `#minecraft:pathfinding/rails` ([ADR-2585](../adr/ADR-2585-path-and-spawn-data-follow-the-tags-of-packs.md)). A world of real states answers `PathWorld::collides` with `orewyn:physics/api`; the default, which `MapWorld` keeps, treats a shape as full width.

Not compared, because they are not built: amphibious mobs, striders and the random start cell of a small flying mob that starts inside a block.

### Cost

`cargo bench -p orewyn --bench path`, walkers on a 128 by 128 field with walls, target 10 blocks away, cache off, on a shared 4-core machine under load: 18 to 35 µs a request (about 29 visited nodes), 0.6 to 1.2 µs a node. The cost grows linearly from 100 to 10,000 requests; the spread between runs is larger than the difference between 1 and 4 workers on that machine. Vanilla was not measured.

The budget of 5,000 nodes a tick is then 3 to 6 ms of one core for each world. It is a constant until the mob benchmarks choose a default.

## Goals and brains

The engine is `orewyn_shared::ai` ([ADR-0273](../adr/ADR-0273-goals-and-brains-run-in-the-mob-s-own-code.md)): plain code with no I/O, which the native mobs and a plugin's mobs both compile. A mob's own view of the world is its context type, and the engine names no mob.

Vanilla splits the two ways a mob chooses, and so does the engine.

### Goals

`goals::GoalSelector` runs goals by priority; a lower number wins.

| Piece | What it does |
|---|---|
| `Goal` | `can_use`, `can_continue`, `start`, `stop`, `tick`, `flags` |
| `Flag` | Move, look, jump, target. Two running goals never share one |
| `tick` | Stops what is done, starts what can take its flags, ticks what runs |
| `tick_running` | The other half of the ticks: only goals with `every_tick` |
| `is_full_tick` | Which of the two a mob gets, from its age and entity ID |

A goal takes a flag from another one only with a lower priority number, and only when the holder is interruptable. A mob with a target selector has two selectors and ticks the target one first.

### Brains

`brain::Brain` is for mobs whose behaviour depends on what they remember.

| Piece | What it does |
|---|---|
| `Memories` | A value for each registered key, with an optional expiry in ticks |
| `Sensor` | Writes memories every `scan_rate` ticks (20 by default), first at a random offset |
| `Behaviour` | Starts when its memory conditions hold, runs until its duration ends or `can_continue` says no. It gets the brain's `Mind` (memories and activities), so it can switch the activity |
| `Gate` | Behaviours that start and stop together: ordered or shuffled by weight, run one or try all |
| Activity | Which behaviours may start: core activities always, one other chosen |
| `Schedule` | The activity for each time of day, looked at most once in 20 ticks |

One tick forgets outdated memories, runs the due sensors, starts the behaviours of the active activities in priority order, then ticks or stops every running one. A mob chooses its activity with `set_active_activity_to_first_valid`, `set_active_activity_if_possible` or `update_from_schedule`. Changing activity erases the memories that the old one names, and does not stop its running behaviours.

Schedules of 26.4.1 are timeline data (`timeline/villager_schedule.json`), so a `Schedule` is a list of keyframes that the mob gives.

### Parity with vanilla

`crates/orewyn-shared/tests/ai/recording.json` holds what vanilla did with the cases of `cases.json`: what started, ticked and stopped, the active activities and the memories after every step. The test `ai` of `orewyn-shared` wants the same from the engine.

Differences from vanilla, all where vanilla's answer is not fixed:

- Behaviours of one priority in different activities start in the order the activities were added. Vanilla walks a hash map there.
- Random numbers come from the mob's seeded source, not from the world's. A shuffled gate has vanilla's odds, not its draws.

Sensors that look at the world, and the memories of vanilla's mobs, come with the mobs (passive mobs milestone and later).

### Cost

10,000 mobs take 39 ns (goals) and 119 ns (brains) for each mob and tick natively, and 136 and 348 ns inside a plugin, against a budget of about 5 µs for a mob ([ADR-0273](../adr/ADR-0273-goals-and-brains-run-in-the-mob-s-own-code.md), `cargo bench -p orewyn --bench ai`).

## Sensors

`host:sensors/query` ([ADR-0397](../adr/ADR-0397-sensors-answer-many-mobs-in-one-call.md)): a plugin with the permission `host:sensors/read` asks about many of its mobs in one call and gets the answers in the next tick. The code is `orewyn::kernel::sensors`.

A mob learns what vanilla's two sensors would write in its memories, nearest first:

| List | Holds | Vanilla |
|---|---|---|
| `entities` | Living entities and players whose box is in the mob's box widened by the follow range | `NearestLivingEntitySensor` |
| `players` | Players within follow range, spectators left out | `PlayerSensor` |

Each entry says whether the mob sees it (`visible`) and may attack it (`attackable`):

- Sneaking, invisibility with the armour worn and a matching mob head shorten the range, to no less than 2 blocks. The attack target is not shortened.
- The line from eye to eye meets no collision shape, and is at most 128 blocks long.
- A spectator and an invisible armour stand are never seen, and a creative player is never attackable.
- A dead player is not among the living entities, and in `players` is neither seen nor attackable.

Not yet as in vanilla: worlds have no peaceful difficulty and no effect makes a player invisible, NPCs are not sensed, and shapes that depend on who looks (scaffolding, powder snow, bamboo) are those at the origin. Teams and the species rules of `canAttack` are the mob's own.

## Spawning

`vanilla:spawning` (`orewyn::vanilla::spawning`) runs vanilla 26.4.1's cycle for each world that moves by `vanilla:physics` ([ADR-0275](../adr/ADR-0275-the-spawn-cycle.md)). The blocks a mob has room in, those that endanger it and the redstone conductors follow the block tags of the world's packs ([ADR-2585](../adr/ADR-2585-path-and-spawn-data-follow-the-tags-of-packs.md)).

| Piece | What it does |
|---|---|
| Categories | The seven of `MobCategory`, each with a cap: monsters 70, creatures 10, ambient 15, water ambient 20, the others 5 |
| World cap | The cap times the chunks within 8 of any player, over 289 |
| Local cap | The cap for the mobs within 128 blocks of a player |
| Where | Simulated chunks within 128 blocks of a player, more than 24 blocks from every player and the world spawn point, inside the border |
| Which mob | The list of the structure at the position if it has one for the category, else that of the biome, by weight; the spawn costs are the biome's |
| Rules | The placement (on ground, in water, in lava), the light and block rule of the type, and room for its body |
| When | Every tick; creatures every 400 ticks. The game rules `spawn_mobs` and `spawn_monsters` turn it off |
| Despawning | At once past 128 blocks (64 for water ambient); past 32 blocks with a chance of 1 in 800 a tick after 600 ticks with no player near. Animals, villagers and golems stay |

A spectator counts for nothing. A mob that a plugin or an operator spawns by a call or a command neither counts nor despawns.

A plugin's `[plugin.spawns.<type>]` adds its mob to the list of each biome and structure it names ([ADR-0418](../adr/ADR-0418-plugin-mobs-join-the-spawn-cycle.md), [ADR-0559](../adr/ADR-0559-one-plugin-runs-every-mob.md)). The vanilla type gives the body and the blocks it may stand on, the rule gives the category, the conditions of block, height and light, the weight and group size. The mob counts towards the category's caps, despawns by it and belongs to the plugin. Mobs that fly or swim appear and are held where they are until their movement comes with them, but for the allay, the bee, the parrot, the fish, the axolotl, the drowned, the ender dragon, the dolphin, the guardians, the turtle, the frog, the tadpole and the nautiluses, which a plugin steers by the flight of its drive, and the strider, which walks on land and lava ([ADR-0517](../adr/ADR-0517-a-drive-holds-the-flight.md)).

A chunk that the vanilla generator finishes also gets the herds of animals that vanilla places while it generates it, at the same positions for the same seed and blocks ([ADR-0408](../adr/ADR-0408-animals-of-new-chunks.md)). The game rule `spawn_mobs` turns them off. Flat worlds and the End get none.

In a world whose mobs are a plugin's, the lists of biomes and structures are those of its provider ([ADR-0664](../adr/ADR-0664-the-provider-of-mobs-lists-what-spawns.md)). An entry of an empty type holds its share of a list and spawns nothing ([ADR-0763](../adr/ADR-0763-a-listed-mob-of-no-type-keeps-its-share.md)).

Structures with `spawn_overrides` replace the biome's list, and so the plugins' entries, for the categories they name: the nether fortress, the ocean monument, the swamp hut and the pillager outpost spawn their own mobs, and ancient cities and trial chambers none. An override holds within a piece or within the box around all pieces, as its data says; a fortress's monsters also spawn on any nether brick within that box. The kernel reads the structures of a chunk from the data it was generated or loaded with ([ADR-0409](../adr/ADR-0409-the-spawn-cycle-reads-structures-from-chunk-data.md)). The chunk of a start beyond the view distance loads for it, and the chunks that the structure reaches spawn nothing until it is read ([ADR-0705](../adr/ADR-0705-structure-starts-load-for-the-spawn-cycle.md)).

### Looks of new mobs

A mob that the spawn cycle, a new chunk, a spawner, a spawn egg or `/summon` adds looks as vanilla's `finalizeSpawn` draws it ([ADR-0502](../adr/ADR-0502-spawning-draws-the-looks-of-a-new-mob.md)):

| Mob | Looks |
|---|---|
| Cow, pig, chicken, frog, wolf | The variant whose `spawn_conditions` hold in the biome; the wolves of a group share one |
| Sheep | Vanilla's colour odds for warm, temperate and cold biomes, with one pink sheep in about 610 |
| Horse, llama | A random colour that the herd shares, and for a horse markings of its own |
| Rabbit | The coat of the biome, shared by the group |
| Fox | Snow or red by the biome, shared by the group; from the third on a baby |
| Parrot | One of five colours |

After the first of its group or herd a mob is a baby with vanilla's chance: 1 in 20 for most animals, 1 in 5 for donkeys, mules and pandas, 1 in 10 for dolphins, 1 in 2 for striders, and always for rabbits, ocelots and polar bears. So one from an egg or a command is grown. `/summon` with data, also `{}`, draws none, as vanilla does: what the data does not say stays plain. A plugin's mob looks as the plugin says.

Not as in vanilla: cats, axolotls, tropical fish, salmon and pandas get no random looks yet, a baby of a mob without a mind has the box of a grown one, and variants and colours are saved for Orewyn, not as `variant` and `Color` for vanilla.

Not built:

- A structure whose start chunk has not been loaded since the instance started is not seen. This takes a small view distance.
- The random gear of a new mob, which comes with each mob.
- Saving: a natural mob, also an animal of a new chunk, goes when its chunk unloads.
- Difficulty and thunder: every world is at normal difficulty with no storm.
- The sea level of a flat world is read as that of its dimension type.

The mobs that structure templates hold are a second source, such as the villagers of an igloo basement. Generation turns them with their template and puts them among the chunk's entities as persistent mobs, so the running world takes them up with the new chunk and saves them like any other ([ADR-0548](../adr/ADR-0548-template-mobs-are-entities-of-the-new-chunk.md)). One whose type a plugin's spawn rule looks like appears as that plugin's mob instead ([ADR-0277](../adr/ADR-0277-plugin-mobs-of-structure-templates.md)). The mobs that vanilla spawns from piece code, such as witches and illagers, do not appear.

## Monster spawners

The kernel (`kernel/spawners`) ticks each spawner of a simulated chunk as vanilla's `BaseSpawner` does ([ADR-0505](../adr/ADR-0505-spawners-count-down-in-the-live-state.md)), in every world whose game rule `spawner_blocks_work` is on. The rule `spawn_mobs` does not stop it.

| Piece | What it does |
|---|---|
| Settings | From the block entity: `Delay`, `MinSpawnDelay` (200), `MaxSpawnDelay` (800), `SpawnCount` (4), `MaxNearbyEntities` (6), `RequiredPlayerRange` (16), `SpawnRange` (4), `SpawnData` and `SpawnPotentials` |
| Rest | It counts only while a living player who is no spectator is in range |
| Place | Up to `SpawnRange` across, and one block below to one above, where no block, body or liquid is in the way |
| Rules | Those of the type for a spawner: monsters need the dark but no ground to spawn on, animals need light and grass, silverfish only the place that they like. `custom_spawn_rules` replace them with light limits. No monster appears in a peaceful world |
| Limit | With `MaxNearbyEntities` of the type within `SpawnRange`, it waits for the next delay |
| Client | A new delay and mob are saved and sent with a block event, which restarts the turning mob; a spawn shows level event 2004 |
| Spawn egg | Used on a spawner, it names the mob |

The rules and sizes come from `vanilla:spawning`, so a world without it has spawners that do nothing. The mobs despawn as those of the spawn cycle do. Vanilla mobs without a mind stand where they appear.

Not yet as in vanilla: the `equipment` of the spawn data and the `entity_data` of an egg are not applied, a mob shows no puff of smoke of its own, spawner minecarts do not spawn, and the delay that is saved is the one last drawn, so a restart starts that count again.

## Mobs of plugins

`orewyn::mobs` of the SDK is what a plugin's mob is written with ([guide](../guides/sdk/mobs.md), [ADR-0276](../adr/ADR-0276-plugin-mobs-steer-through-one-batched-call.md)): the engine above, `Walk` to follow a found path as vanilla's `PathNavigation` and `MoveControl` do, and `drive_mobs` (`host:entities/write.drive`), which steers up to `plugin-limits.entities` mobs in one call; `entities` of `host:entities/read` reads them all in one. A drive sets the yaw and the inputs that `vanilla:physics` moves the mob with until the next one; `side`, `ahead` and `speed` are at most 4, and a type that does not walk is passed over.

`Walk` is simpler than vanilla: it does not cut corners, does not look ahead past a node and does not notice that it is stuck. A new path every few ticks stands in for that.

The worm example (`test/plugins/worm`) shows it; `tests/it/mobs.rs` watches it walk around a wall past lava to a player, and go when no player is near.

## Gear

The kernel keeps what a mob holds and wears, as vanilla's six slots of `equipment`, beside its `drop_chances` and `CanPickUpLoot` ([ADR-0504](../adr/ADR-0504-the-gear-of-a-mob.md)). The NBT of `summon`, of a spawn egg and of a loaded chunk all set it, and a save writes it back into the same NBT. The other keys of `equipment`, such as `saddle` and `body`, stay as they are. A new mob of a [provider of mobs](#mobs-of-a-world) also gets the gear that the rules of its type give, and its mind takes and throws what the main hand holds.

| What | How |
|---|---|
| Shown | Every client that sees the mob gets its filled slots, and each change |
| Protection | Armour points, toughness, knockback resistance and protection enchantments count in a hit, by the stages that players have |
| Weapon | The held weapon and its sharpness raise what a hit of the mob deals (`kernel::combat::armed_damage`), such as the bite of an angry wolf |
| Death | With `mob_drops` on, each piece drops by its chance (8.5% for one the mob spawned with, 1% more for each level of looting) when a player hurt the mob a moment ago, damaged at random. A chance over 1 drops the piece whole whoever killed it. Curse of vanishing drops nothing, and a baby drops gear only if it is a monster |
| Picking up | A mob with `CanPickUpLoot` takes an item within 1 block of its box: armour with more points or toughness, a weapon with more damage, the same item less damaged or with more enchantments, or anything into an empty hand. What it replaces drops by its chance, what it took drops for certain, and it no longer despawns |

Not as in vanilla: a random enchantment and gear by difficulty ([#1325](https://github.com/orewyn/orewyn/issues/1325)), the attribute modifiers of items, the sound of putting a piece on, the item flying to the mob and a plugin's event for a pickup. The mobs that can be hurt, and so protected and made to drop, are those with health ([vanilla mobs](#vanilla-mobs)).

## Villager trade

A villager with a profession other than `none` and `nitwit` trades ([ADR-0507](../adr/ADR-0507-villager-offers-stay-in-the-entity-nbt.md)). The offers are vanilla's trade data: at each level the villager draws `amount` offers of that level's trade set, none twice, and keeps the ones it has. Its price is the data's count, plus `floor(count × demand × multiplier)` where demand is above 0, plus the special price, between 1 and a full stack. An offer locks after `max_uses`. A trade gives the villager the offer's experience and drops 3 to 6 points as orbs, 5 more when it reaches a level (at 10, 70, 150 and 250). One player trades with a villager at a time.

Not as in vanilla: trades that run a loot function (enchanted books and gear, dyed leather, maps, potions on arrows, stews) are not offered ([#251](https://github.com/orewyn/orewyn/issues/251)); nothing restocks an offer or raises demand, so demand is what a save holds ([#1326](https://github.com/orewyn/orewyn/issues/1326)); gossip and the hero effect change no price ([#1327](https://github.com/orewyn/orewyn/issues/1327)); a new level gives no regeneration; and the villager stands where it is.

## Mannequins

A mannequin is a body with no mind, so the core runs it ([ADR-2870](../adr/ADR-2870-the-core-runs-mannequins.md)). It shows what its data says (`profile`, `hidden_layers`, `main_hand`, `pose`, `immovable`, `description`, `hide_description` and the name keys). The client looks up the skin of a `profile` that has no textures. It has 20 health, its box follows its pose, and it falls and is pushed unless it is `immovable`. It never despawns and leaves no drops or experience.

Not as in vanilla: the pose changes the box that hits reach, not the box that falls and collides with blocks, and it does not move the eyes.

## Mobs of a world

A world's `mobs` key names who chooses for its mobs: `vanilla:mobs`, or a plugin that provides the engine contract `orewyn:mobs/api` ([ADR-0593](../adr/ADR-0593-a-plugin-runs-the-mobs-of-a-world.md), [guide](../guides/sdk/mob-providers.md)). With no provider they stand still. A plugin also lists which mobs spawn in each biome and structure, and the spawn cycle reads those lists instead of the data's ([ADR-0664](../adr/ADR-0664-the-provider-of-mobs-lists-what-spawns.md)). Each tick the kernel makes one `MobBatch` for each world. A plugin answers it in one call, and the host finds a mind that traps by halving the batch. At 800 cows a mind in a plugin costs about 14 µs a tick, and a built-in one 10 µs ([ADR-1771](../adr/ADR-1771-the-built-in-mobs-do-not-cross-the-contract.md)).

Its minds can also give each mob its own speed, jump strength and health, and tame one that a player rides ([ADR-0750](../adr/ADR-0750-each-mob-has-the-attributes-that-its-provider-gives-it.md), [guide](../guides/sdk/mob-providers.md#attributes-of-one-mob)). The provider also gives the rules of their bodies: how each type breeds, is tamed, healed and sheared, grazes and lays, and what [armour](../guides/sdk/mob-providers.md#armour-of-a-tamed-mob) its owner puts on it and whether shears take it off ([ADR-2593](../adr/ADR-2593-the-armour-of-a-pet-is-a-rule.md), [ADR-3028](../adr/ADR-3028-the-owner-shears-the-armour-off-a-pet.md), [ADR-0730](../adr/ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md), [guide](../guides/sdk/mob-providers.md#rules-of-the-body)). Elsewhere the rules are vanilla's. The numbers of [vanilla mobs](#vanilla-mobs) below are those rules.

The provider also breeds mobs of two types. A mind names a mate of another type and the type of the baby, and without that type the pair has none ([ADR-0744](../adr/ADR-0744-the-mind-that-names-a-mate-chooses-the-type-of-the-baby.md), [guide](../guides/sdk/mob-providers.md#breeding)). A rule can name an item that a breeding drops instead of a baby, as a sniffer drops its egg ([ADR-2597](../adr/ADR-2597-a-breeding-rule-can-drop-an-item.md)).

The provider also turns a mob into one of another type in place, and the mob keeps its name, gear, age, vehicle, riders, lead, tags, plugin values and whether it despawns. Lightning and shears turn mobs through the same code. A mob that rides something is asked too, but only its looks, its new type and what it turns away or throws back are applied ([ADR-2112](../adr/ADR-2112-the-mind-of-a-mob-turns-it-into-another-type.md), [guide](../guides/sdk/mob-providers.md#turn-into-another-type)).

The provider also has its mobs carry items and answer clicks ([ADR-0735](../adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md), [guide](../guides/sdk/mob-providers.md#items-and-clicks)). A mind can hand items to and from a player, choose what its own mob looks for, hear note blocks and jukeboxes and duplicate its mob ([ADR-2518](../adr/ADR-2518-the-mind-of-a-mob-runs-allays.md)).

| Part | Plugin | Core |
|---|---|---|
| Loose items | Names what each type wants | Tells a mind of up to 8 of them within 16 blocks, and what its main hand holds |
| Take, throw | When, and where to | Checks reach, pickup delay, empty hand and `mob_griefing`. What the mob takes drops for certain, and the mob no longer despawns |
| Keep | That what its main hand holds is its own, such as an item from a chest | Makes it drop for certain, and the mob no longer despawns ([ADR-2560](../adr/ADR-2560-a-mind-keeps-what-its-mob-holds.md)) |
| Spawn gear | `MobRules::gear`: slot, item and one in how many | Puts it on new mobs of the spawn cycle, new chunks, spawn eggs, spawners and `/summon` without data |
| Clicks | Names the items that each type answers, then uses up or changes the one in the hand | Sends the click to the mind instead of any other use of the item |

The provider also says how its mobs are ridden, and can throw their riders off ([ADR-0736](../adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md), [riding](riding.md#mounts-of-a-plugins-mobs)). It says what a mount wears and how large its chest is ([ADR-0754](../adr/ADR-0754-the-provider-of-mobs-says-what-a-mount-wears.md)).

A mind also says which projectiles its mob turns away, such as arrows for a shut shulker. One of them does no harm: an arrow bounces off, and no damage event is raised. The core has no such rule of its own for a type ([ADR-3182](../adr/ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md), [guide](../guides/sdk/mob-providers.md#turn-projectiles-away)).

It can also say which projectiles the mob throws back, as a breeze does. One of them flies back before the hit, at half its speed ([ADR-3190](../adr/ADR-3190-a-mob-that-throws-a-projectile-back-is-not-hit.md), [guide](../guides/sdk/mob-providers.md#throw-projectiles-back)).

The provider also chooses whom its mobs fight ([ADR-0691](../adr/ADR-0691-the-provider-of-mobs-chooses-targets-and-attacks.md)). The core picks no target in such a world. It can also shoot llama spit ([ADR-0781](../adr/ADR-0781-the-provider-of-mobs-shoots-llama-spit.md)), ghast fireballs and wither skulls ([ADR-2875](../adr/ADR-2875-ghast-fireballs-and-wither-skulls.md)), and dragon fireballs ([ADR-2877](../adr/ADR-2877-dragon-fireballs.md)).

| Part | Plugin | Core |
|---|---|---|
| Target | A player or mob by its ID, or nobody | Drops one that dies, leaves, goes into creative or spectator, or a player in peaceful |
| Senses | | Who hit the mob, and up to 8 living mobs of other types near it |
| Hit | Damage, effects, and when | Difficulty, armour, knockback, the death message |
| Shot | Arrow, snowball, small or large fireball, dragon fireball, wither skull, llama spit or trident, a point to aim at, speed and spread | The flight and the hit; the kill is the mob's |
| Looks | Variant, colour, pose and state that change ([ADR-0726](../adr/ADR-0726-the-provider-of-mobs-sets-how-they-look.md)) | Checks them against the type, shows them to every client and saves them |

## Vanilla mobs

`vanilla:mobs` (`orewyn::vanilla::mobs`), for a world that names it in `mobs`, gives a mind to each armadillo, bee, chicken, cow, creeper, goat, mooshroom, pig, rabbit, sheep, wolf and zombie, to each slime and magma cube ([slimes](#slimes-and-magma-cubes)), and to each cod, salmon, tropical fish and pufferfish, and to each squid and glow squid, in a world that moves by `vanilla:physics` ([ADR-0240](../adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md)). The kernel hands it the players and the blocks in each tick, and moves it by the drive that it answers (the traits of `orewyn_shared::world::mobs`). `[plugins]` turns all off with `vanilla:mobs`, or one with its own ID, such as `vanilla:mobs/pig`.

| Goal | What the animal does | Vanilla |
|---|---|---|
| Panic | A hurt animal runs to a random block within 5 to each side for 2 seconds, faster than it walks | `PanicGoal` |
| Sit | A tamed animal that its owner told to sit stays where it is | `SitWhenOrderedToGoal` |
| Attack | An angry wolf runs to the player and bites once a second what it reaches, see [Anger](#anger) | `MeleeAttackGoal` |
| Breed | An animal in love walks to the nearest one of its kind in love within 8 blocks; after 60 ticks together they have a baby | `BreedGoal` |
| Tempt | Follows the nearest player within 10 blocks who holds its food in a hand, and stops at 2.5 blocks | `TemptGoal` |
| Follow the owner | From 10 blocks away a tamed animal walks up to 2 blocks of its owner, and from 12 it jumps to a place near them | `FollowOwnerGoal` |
| Follow a parent | A baby walks to a grown one of its kind within 8 blocks, and 4 up or down, that is 3 blocks away or more | `FollowParentGoal` |
| Graze | A sheep now and then lowers its head for 40 ticks and eats the grass where it stands, see [Grazing](#grazing) | `EatBlockGoal` |
| Stroll | Now and then walks to a block within 10 to each side that it can stand on and that holds no water | `WaterAvoidingRandomStrollGoal` |
| Look at a player | Turns its head to a player within 6 blocks | `LookAtPlayerGoal` |
| Look around | Turns its head somewhere | `RandomLookAroundGoal` |

### Bees

A bee flies ([ADR-0517](../adr/ADR-0517-a-drive-holds-the-flight.md)): it has no gravity, the air slows it up and down as across, and its paths are flying ones that keep out of water. It breeds, follows a flower and follows a parent as above, at 1.25 times its speed where it follows. It does not panic, stroll or look around, as vanilla's does not. Instead, a bee that has arrived sets off with a chance of 1 in 10 to a place 1 to 3 blocks above the lowest free block over the ground, within 8 to each side (`BeeWanderGoal`). Its flying speed is 0.6 in the air and its walking speed 0.3 on the ground.

A bee gathers nectar at the nearest item of `bee_food` that is a block within 5 blocks, after 400 ticks at it (`BeePollinateGoal`). With nectar, at night, in rain or after 3,600 ticks without nectar, it flies to the nearest hive or nest within 20 blocks that holds fewer than three bees, and goes in at its entrance. The hive keeps it in its block entity under vanilla's `bees` key, for 2,400 ticks with nectar and 600 without, and longer at night and in rain ([ADR-0494](../adr/ADR-0494-bees-live-in-hives.md)). A bee that comes out with nectar adds a level of honey, now and then two. The bees of a hive that breaks come out, unless the drop keeps them, as with Silk Touch. With `vanilla:hives` off, a plugin takes bees in and lets them out instead ([ADR-0743](../adr/ADR-0743-a-plugin-moves-the-bees-of-a-hive.md)).

Not yet as in vanilla: no smoke, fire, anger or sting; no crop growth; a bee holds still at its flower and remembers no hive beyond its last look around; a wither rose does not wither it; it heads any way, not mostly where it looks; and it does not tilt its body as it climbs.

### Hits

The swing of a player runs through the stages of [`kernel::combat`](../../crates/orewyn-kernel/src/combat), as between players: weapon, cooldown, critical and the invulnerability ticks. Arrows, tridents, thrown things and explosions reach an animal through the same stages; while the ticks of invulnerability run, an arrow bounces off it. An animal that is hurt flashes, is knocked back, leaves love and panics; a wolf that a player hurts gets [angry](#anger) and does not run. One with no health left plays its death for 20 ticks, drops its lead at once, and a grown one the loot of its vanilla table (`minecraft:entities/<type>`, with the sheep's wool and the looting of the weapon) and 1 to 3 experience if a player hurt it in the last 100 ticks, unless the game rule `mob_drops` is off. The health of a hurt animal is saved as vanilla's `Health`. A projectile meets a mob that walks in the box of its body, and one that does not walk, such as a blaze, in the box of its type; an armor stand is still flown past. A snowball does 3 damage to a blaze and none to others. An ice ball does its speed times 1.3, rounded up.

A mob of a type that vanilla makes fire immune takes nothing from what burns, be it fire, lava, a magma block, a campfire or a fireball, and shows no flames: the blaze, the ender dragon, the ghast, the magma cube, the shulker, the strider, the vex, the warden, the wither, the wither skeleton, the zoglin and the zombified piglin.

**Axolotls** have a body that swims as a fish's does and walks on land, with no mind in `vanilla:mobs`: a provider runs them ([ADR-0767](../adr/ADR-0767-a-provider-can-run-axolotls.md)). They never drown or flop.

**Drowned** have a body that walks, also on the floor of water, and swims as a fish's does while their drive has a flight. They have no mind in `vanilla:mobs`: a provider runs them ([ADR-2750](../adr/ADR-2750-a-provider-can-run-drowned.md)). They never drown, and show the swimming pose while they swim under water.

**Dolphins** have a body that swims as a fish's does but breathes air, with no mind in `vanilla:mobs`: a provider runs them ([ADR-0776](../adr/ADR-0776-a-provider-can-run-dolphins.md)). They never flop. A dolphin holds its breath for 4,800 ticks, takes all its air at once at the surface, and its air is saved as vanilla's `Air`.

**Giants** and **frostbites** have a body that walks, with no mind in `vanilla:mobs`: a provider runs them.

**Parrots** have a body that walks and flies, with no mind in `vanilla:mobs`: a provider runs them. A parrot that nothing flies sinks slowly and takes no fall damage.

**The ender dragon** has a body that flies through blocks, with no mind in `vanilla:mobs`: a provider runs it. A drive with a negative `ahead` moves it head first, and the look `phase` sets what clients animate. A hit on its head or neck counts whole, and any other less ([ADR-2884](../adr/ADR-2884-the-ender-dragon-flies-and-is-hit-in-parts.md)).

**Striders** have a body that walks on land and on the surface of lava, with no mind in `vanilla:mobs`: a provider runs them ([ADR-2595](../adr/ADR-2595-a-provider-can-run-striders.md)). Nothing that burns hurts one, and water and rain do. The look `cold` shows one shaking and purple.

**Fish** have a mind of their own (`FishMind`, [ADR-0499](../adr/ADR-0499-fish-have-their-own-mind.md)), as `AbstractFish` of 26.4.1. In water a fish swims to a random place (one chance in 40 ticks, when it has arrived), keeps 8 blocks from players and darts off when it is hurt, along paths of the swimming kind. `vanilla:physics` moves it by vanilla's rules for fish (`Mover::swims`): a push of 0.01, a drag of 0.9 and a slow sinking that it holds up against. Out of water it does nothing of its own: it flops, holds its breath for 15 seconds and then takes 2 damage a second. A fish has 3 health, drops what its loot table gives, and cannot be fed, tamed or led. No current pushes a fish. Fish do not school and pufferfish do not puff up. The provider of a world's mobs can show one puffed up with the look `puff_state`, and its box grows with it ([ADR-0796](../adr/ADR-0796-the-box-of-a-pufferfish-follows-its-puff-state.md)).

**Squids** and glow squids have a mind of their own too (`SquidMind`, [ADR-0510](../adr/ADR-0510-squids-move-by-jets.md)), as `Squid` of 26.4.1. Their tentacles beat once every 31 to 63 ticks, and the clients hear of each new stroke. In the first half of a stroke the squid pushes off the way that it wants, which it changes about one tick in 50, and in the second half it glides and slows by a tenth each tick. `vanilla:physics` only moves it (`Mover::drifts`): no drag, no current and, in water, no gravity. A squid that a player hurts squirts 30 particles of ink and swims from that player while they are within 10 blocks, and a glow squid goes dark for 100 ticks. Out of water it sinks, holds its breath for 15 seconds and then takes 2 damage a second. A squid has 10 health and drops what its loot table gives. There are no baby squids, and squids cannot be led.

A mob with `NoGravity` keeps its height, as in vanilla: gravity does not pull it, in the air or in a fluid. The flag is the one that the clients are told of, so a mob from a world file, a bucket or a summon has it alike. Dropped items, experience orbs, falling blocks, primed TNT, boats, minecarts, arrows, tridents and thrown things keep their height too. A fishing bobber falls all the same, as in vanilla. As in vanilla, water still lifts an item or a boat without gravity, and flowing water above a boat still sinks it.

A mob with `NoAI` neither thinks nor moves by itself, as in vanilla: it does not walk, fall or give way to a push, a leash or a boat, also after a restart. It can still be hit and used, its surroundings still hurt it, and a lit creeper still explodes. The halves of a split slime or magma cube have the flag too. The clients are not told of it.

The surroundings hurt them as they hurt players, by the same code ([ADR-0493](../adr/ADR-0493-mobs-share-the-exposure-of-players.md)): fire, lava, campfires, magma, cactus, wither roses, powder snow, cauldrons that put them out, water over the head, a block around the eyes, the void and long falls (bees and chickens take nothing from a fall). A burning animal shows flames and leaves cooked meat. The world border hurts only players, as in vanilla.

A mob keeps its fire, air and fall distance over a save, as `Fire`, `Air` and `fall_distance`. Not yet as in vanilla: a burning one does not look for water or melt powder snow, sweet berry bushes do not scratch it, a sweep passes animals over, and no kill is counted. A plugin hears of each blow and death and can change or cancel them, with `orewyn:world/entity-damage` and `entity-death` ([ADR-0516](../adr/ADR-0516-plugins-hear-the-damage-of-mobs.md)).

### Potions and effects

A splash or lingering potion, a tipped or spectral arrow and the `effect` command give their effects to an animal as they give them to a player, by the same code ([ADR-0503](../adr/ADR-0503-mobs-share-the-effects-of-players.md)). Healing and harming work at once and poison, wither and regeneration over time; speed, slowness, jump boost, levitation and slow falling change how it moves; fire resistance, water breathing, resistance, health boost, absorption, invisibility and glowing work as on a player. Clients see the particles, the invisibility, the glow and the health. Effects run out and are saved as vanilla's `active_effects`. The types in `#inverted_healing_and_harm` (the undead) are healed by harming and hurt by healing, and a type takes no effect whose `#immune_to_…` tag holds it: the undead no poison or regeneration, spiders no poison, withers and wither skeletons no wither. The tags are those of the world's data packs ([ADR-2314](../adr/ADR-2314-core-rules-follow-the-tags-of-packs.md)). A type that `#can_breathe_under_water` holds never drowns (the undead among them); a fish or a squid in it still suffocates out of water. Milk takes no effect off a mob, as in vanilla. A thrown water bottle puts a burning animal out. It does 1 damage to a blaze, an enderman, a snow golem or a strider that it bursts near, as in vanilla, splash and lingering alike.

Not yet as in vanilla: no undead mob can be hurt yet, so their rules show only once one can; and no plugin hears of a change. Wind charged, weaving and oozing act when the body of a mob or a player goes, and infested at each hit, as in vanilla ([ADR-2861](../adr/ADR-2861-potion-death-effects.md)).

### Leads

A player uses a lead on an animal to lead it, and uses the animal again to take the lead back, which drops it unless the player is in creative. Nobody takes what another player leads. A led animal walks to within 2 blocks of its holder, whatever its goals ask. A leash longer than 6 blocks, less the widths of both ends, pulls, and one longer than 12 breaks and drops the lead, as does one whose holder dies or leaves; the game rule `entity_drops` turns the drop off.

A sneaking player who leads animals and uses a mob that can be led, but for a young one, or a boat, passes on to it those that are within reach of it, and it holds them; a lead takes one back, and the old lead drops. A boat, horse, donkey, mule, camel or sniffer that a ghast or happy ghast holds hangs from four leashes, with vanilla's springs. A leash of a ghast or happy ghast pulls past 10 blocks and breaks past 16. A leash to a mob is saved as the UUID of the mob, and the lead drops if the mob has not loaded 100 ticks after what it holds ([ADR-3147](../adr/ADR-3147-mobs-and-boats-hold-leashes.md)).

A player who leads animals and uses a fence ties them to a knot on it. Using a knot takes them over, or passes on the ones that the player leads. A knot goes when a player hits it, when its fence is broken and when nothing is tied to it. A leashed animal does not despawn. A tied animal saves the position of its fence and never the knot, which is made again when the animal loads ([ADR-0394](../adr/ADR-0394-leash-knots-come-with-leashing.md)). The kernel keeps the leash, and the mind only hears where the holder is.

### Taming

A player tames a wolf with bones: one bone in three does it, with hearts, and the others show smoke. A tamed wolf sits at once. Its owner, and nobody else, tells it to stand or sit by using it with the main hand. As in vanilla, a sitting one that anything hurts stands up; the kernel does this, also in a world whose mobs are a plugin's. It saves its owner and whether it sits as vanilla's `Owner` and `Sitting`, never despawns and earns the `tame_animal` advancement trigger ([ADR-0477](../adr/ADR-0477-a-tamed-animal-keeps-its-owner-and-its-order.md)). Which items tame a type, and how often, is a rule of the mob. A wild mob takes such an item as a try to tame it, not as food. A rule can give trust instead of an owner, as for an ocelot: no order to sit, saved as vanilla's `Trusting` and not inherited ([ADR-0751](../adr/ADR-0751-a-taming-rule-takes-several-items-or-gives-trust.md)); sitting and following are shared. As in vanilla, the baby of a tamed parent has its owner and is born standing, unless the `wild_young` rule of its type has it born wild. A rule can have food heal a tamed mob that is hurt, and have only tamed ones take food ([ADR-2592](../adr/ADR-2592-food-heals-a-tamed-mob-by-a-rule.md), [guide](../guides/sdk/mob-providers.md#food-of-a-tamed-mob)). Vanilla's wolves cannot be fed yet, so only wolves that a vanilla world or a plugin brought in love have one.

### Anger

A player who hurts a wolf that lives through it makes it angry for 20 to 39 seconds, and with it each calm wolf within 16 blocks to the sides and 10 up or down; a tamed wolf calls only those of its own owner ([ADR-0497](../adr/ADR-0497-the-kernel-keeps-a-mob-s-anger.md)). An angry wolf stands up, runs to the player and bites for 4, which the difficulty scales as any mob's damage. Armour, a shield and thorns answer the bite, and a player killed by it "was slain by Wolf". It calms down when the time is up, when the player dies, leaves the world or goes into creative or spectator, and in peaceful. Nobody angers a wolf from creative, and its owner does not. An angry wolf takes no bone. A wild wolf has 8 health and a tamed one 40. Its anger shows on the client by the synchronised `anger_end_time`. Which mob fights back, and how hard, is the mob's; the anger and the bite are shared.

### Zombies

A monster goes for players on sight ([ADR-0508](../adr/ADR-0508-a-monster-s-target-is-its-anger.md)). Every half second a zombie with no target takes the nearest player within 35 blocks, less for one who sneaks or wears a zombie head, whom it sees along the line from eye to eye; peaceful, creative and spectator players are passed over. It forgets a target that it has not seen for 3 seconds. While it goes for one it raises its arms, runs at 0.23 (a baby at 0.345) and bites once a second for 3, which the difficulty scales to 2.5, 3 and 4.5. Hurt, it calls the zombies within 35 blocks to the sides and 10 up or down.

A zombie has 20 health and 2 armour, is undead (Smite, Instant Health hurts it) and leaves 5 experience, a baby 12, and its loot table, babies too. One new zombie in twenty is a baby for good. In a hard world a few break wooden doors (`CanBreakDoors`): they plan paths through them, knock for 12 seconds while the door cracks, and take it away without a drop. While the game rule `mob_griefing` is off, the door gets no cracks and no knocks and stays. In daylight, under open sky, a zombie catches fire unless it wears something on its head or is in water, rain or powder snow. `/summon zombie` takes `IsBaby` and `CanBreakDoors`.

Not yet as in vanilla: it goes for no villager, golem or turtle egg, calls no reinforcements, is born with no armour, wears its helmet out in no sun, drowns into no drowned, and whether it is a baby or breaks doors is not saved. The chance to break doors is that of the lowest local difficulty ([#1325](https://github.com/orewyn/orewyn/issues/1325)). No recording of vanilla is compared with it.

### Slimes and magma cubes

Slimes and magma cubes have a mind of their own (`CubeMind`), as `Slime` and `MagmaCube` of 26.4.1. They move only by jumps, every 10 to 29 ticks, a third of that while they go for a player, and four times as long for a magma cube. One goes for a player within 16 blocks that it sees and that is at most 4 blocks up or down, and else takes another way every 2 to 5 seconds. It hurts the players that it reaches.

The size is what clients see of it, so the kernel reads everything that follows from it (`kernel::entities::cubes`):

| Size n | Slime | Magma cube |
|---|---|---|
| Box | n times 0.52 | the same |
| Health | n² | n² |
| Damage | n, none for the smallest | n + 2 |
| Armour | none | 3n |
| Jump strength | 0.42 | 0.42 + 0.1n |
| Experience | n | n |

A new one of the spawn cycle, a spawn egg or `/summon` without data has size 1, 2 or 4. When the body of one larger than 1 goes, 2 to 4 of half its size take its place. Slime balls and magma cream come from the loot tables, which ask for the size. A magma cube takes no harm from fire, lava, magma blocks or falls. Where slimes appear (slime chunks, and swamps by the moon) is a [spawn rule](#spawning). `[plugins]` turns each off with `vanilla:mobs/slime` or `vanilla:mobs/magma_cube`.

Not yet as in vanilla: local difficulty makes no larger one likelier ([#2147](https://github.com/orewyn/orewyn/issues/2147)), one does not give up a target after 15 seconds, a magma cube jumps no higher in lava, a plugin's cube does not split, and a size is saved for Orewyn, not as `Size` for vanilla.

### Creepers

A creeper goes for players as a zombie does, within 16 blocks, and calls no other creeper ([ADR-0509](../adr/ADR-0509-a-creeper-s-fuse-counts-in-its-mind.md)). Within 3 blocks of its target it stands still, hisses and swells for 30 ticks; past 7 blocks, or out of sight, the swelling runs back down. Then it explodes with radius 3, or 6 when charged by lightning or `powered`: it takes blocks unless `mob_griefing` is off, their loot decays by `mob_explosion_drop_decay`, and the death message names it. Flint and steel or a fire charge lights it for good. It runs from cats and ocelots within 6 blocks. It has 20 health, leaves 5 experience and gunpowder, and a music disc when a skeleton kills it, which no skeleton can yet.

Not yet as in vanilla: it does not leap at its target, leaves no cloud of its own effects, `ignited` of `/summon` and of a saved world is not read, and a charged one knocks no head off a mob.

### Grazing

A sheep eats the short grass, short or tall dry grass or fern that it stands in (the tag `edible_for_sheep`), else the grass block below, which turns into dirt. The plant goes without drops. A shorn sheep has its wool again, and a lamb takes a minute off the time that it has left to grow. A grown sheep starts with a chance of 1 in 1,000 a tick and a lamb with 1 in 50. With the game rule `mob_griefing` off the blocks stay and the sheep gets the same. No plugin hears of the bite ([ADR-0491](../adr/ADR-0491-grazing-raises-no-block-event.md)).

### Breeding and growth

A player feeds an animal by using it: wheat for cows, goats, mooshrooms and sheep; a carrot, potato or beetroot for pigs; seeds for chickens; spider eyes for armadillos. A grown animal falls in love for 30 seconds and shows hearts. A baby takes a tenth off the time that it has left to grow. When two have a baby, both rest for 5 minutes, an experience orb of 1 to 7 appears if the game rule `mob_drops` is on, and the player who fed them gets the statistic `animals_bred` and the `bred_animals` advancement trigger. A baby grows up after 20 minutes. What an animal eats is the mob's; its age and love are `orewyn_shared::world::mobs::Life`, which the kernel keeps with the entity.

### Armadillos

An armadillo is scared by an undead mob, by a player who sprints or rides, and by a hit, within 7 blocks to each side and 2 up and down. It rolls up (10 ticks), hides, and unrolls (30 ticks) once it has seen no danger for 50 ticks, peeking now and then while the danger stays. Rolled up it does not walk, eats no food, loses its love, and takes (damage − 1) / 2. Water, a lead and damage from its surroundings open it, and it runs from the last of these only, not from who hits it. A grown one drops a scute every 5 to 10 minutes (not while `mob_drops` is off) and gives one to a brush. The mind keeps the memory of danger and answers each step of the shell (`Curl` of `orewyn_shared::world::mobs`); the state that clients see is what the kernel reads for the damage ([ADR-0501](../adr/ADR-0501-the-shell-of-an-armadillo.md)).

### Goats

One new goat in fifty screams and one in ten lacks a horn. A kid takes the voice of the parent that it takes after, or screams on its own one time in fifty, and has both horns. A screaming goat sounds different when milked or fed. A goat takes 10 points off the damage of a fall. `/summon` takes `{IsScreamingGoat:1b}` or `0b`. The kernel keeps all of this; the mind is that of any farm animal.

### Rabbits

A rabbit moves by hops, as vanilla's move and jump controls do: after each it stands for 10 ticks, or 3 when it runs, and the hop is higher when it runs and higher again up a block. The mind says when it hops and how strong (`MobAction::hop`), and the kernel tells the client and plays the sound. It runs from a player within 8 blocks who is not in creative mode, unless they hold its food or the world is peaceful, and it follows no grown rabbit. Its coat comes from its biome when it appears (white in snowy biomes, gold in deserts, else brown, salt or black), which `vanilla:spawning` answers. A kit has the coat of a parent, or one time in 20 that of the place. It does not raid carrot crops or run from wolves and monsters, and there is no killer bunny.

### Chickens

A grown chicken lays an egg after 6,000 to 12,000 ticks and starts to wait anew: what `minecraft:gameplay/chicken_lay` gives for its variant, a white egg, a brown one of the warm kind or a blue one of the cold kind, with the sound of laying. It lays nothing while the game rule `mob_drops` is off. The mind counts the wait and says when (`MobAction::lays`); the kernel drops the egg. A falling chicken keeps 0.6 of its speed of falling in each tick.

The mobs of all worlds choose at once on the workers, from the worlds as they stand, and then act world by world in the order of their IDs ([ADR-0552](../adr/ADR-0552-mobs-compute-on-the-workers.md)). Each mob gets paths until it has visited 5,000 nodes in the tick, apart from the budget of plugins' paths. A mob that a plugin owns, or that the instance's host spawned or steers, has no mind.

Not as in vanilla:

- No recording of vanilla is compared with these goals yet; their numbers are those of the 26.4.1 classes.
- The wait for an egg is not saved, so it starts anew after a restart, and there are no chicken jockeys.
- An armadillo runs goals and not the brain of `ArmadilloAi`. It takes an undead mob to be as big as a player, and whoever hit it to stay near for 5 seconds. The time to its next scute is not saved, and its state is saved for Orewyn, not as `state` for vanilla, though `state` is read from a vanilla world.
- A goat does not ram, so it drops no horn, and does not make long jumps. It runs the goals of the table and not the brain of `GoatAi`. A goat born or summoned here saves its voice and horns for Orewyn, not as `IsScreamingGoat` and `HasLeftHorn` for vanilla.
- A wolf fights for nobody, and only players anger it. Its anger is not saved, it does not leap at its target, it bites through a corner, and no plugin hears of its bite's attacker. It does not breed, beg, heal by meat or take a dyed collar, and it looks at players from 6 blocks and not 8. It jumps to its owner also onto leaves.
- A baby has half the box of its type and takes its variant or colour from one parent, so a lamb gets no mix of dyes. The name of a parent and its shorn wool are not taken.
- A leash that a player or a boat holds is not saved, so it is gone after a crash; a tie to a fence or a mob is saved with the animal, as `leash`.
- But for the four leashes on a ghast, a taut leash pulls straight towards its holder, without the springs that also turn the animal, and of the vanilla mobs only those with a mind can be led. Spawn eggs and `/summon` give grown animals only.
- A stroll takes the first block that will do, not the one that the mob likes best.
- Line of sight, sneaking and invisibility do not change what a mob notices.
- Minds are not saved, and the movement is in no replay.

## Where the code of a mob lives

Decided in [ADR-0240](../adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md) and [ADR-0273](../adr/ADR-0273-goals-and-brains-run-in-the-mob-s-own-code.md).

| Code | Place |
|---|---|
| Goals and brains | `orewyn_shared::ai`, compiled into whoever runs the mob |
| Movement, sensors of the world, paths, spawning | The kernel side; third-party mobs reach it through `orewyn::mobs` of the SDK |
| Behaviours that vanilla mobs share: breeding, growth, taming, following, panic, leashing, anger | The module `mobs::behaviour` of the vanilla module, native; it names no mob |
| One vanilla mob | A module of `mobs` in the vanilla module, native, with its own ID `vanilla:mobs/<name>` |
| A third-party mob | A WebAssembly plugin |
