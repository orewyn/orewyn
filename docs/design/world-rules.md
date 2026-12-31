# World rules

The rules of a whole world are the module `orewyn::vanilla::rules` ([ADR-0137](../adr/ADR-0137-the-world-rules-crate.md)). It holds state and makes decisions; the server applies them. Weather is `orewyn_shared::world::weather`, which the kernel ticks, shows and saves ([ADR-0288](../adr/ADR-0288-the-kernel-ticks-the-weather.md)). Sleeping is counted by `orewyn_shared::world::sleep` and applied by the kernel ([ADR-0289](../adr/ADR-0289-sleep-beds-and-respawn-points.md)). Game rules are `orewyn_shared::world::game_rules`, and the kernel applies them ([ADR-0237](../adr/ADR-0237-the-kernel-holds-the-game-rules.md)). The world border is `orewyn_shared::world::border`, and the kernel ticks, shows and enforces it ([ADR-0255](../adr/ADR-0255-the-kernel-ticks-and-enforces-the-world-border.md)). The day cycle belongs to [chat and commands](../milestones/chat-and-commands.md).

## Game rules

One typed registry holds every rule of vanilla 26.4.1 with its ID, category, type, default and bounds ([ADR-0138](../adr/ADR-0138-the-game-rule-registry.md)). A typed key (`KEEP_INVENTORY`, `RANDOM_TICK_SPEED`) reads a value of the right type. A change returns a `RuleChange`. No plugin event carries it yet.

`/gamerule` asks and sets the rules of the sender's world. A change is saved at once and applies at once. A world with no saved rules starts with vanilla's defaults, and `random_tick_speed` with the config's `tick.random-tick-speed`.

### Which rules are applied

Who owns each rule and whether it is applied is in the [vanilla audit](../reference/vanilla-audit.md#game-rules). The rules that Orewyn applies itself:

| Rule | What it changes |
|---|---|
| `advance_time` | Whether the time of day passes |
| `random_tick_speed` | Random ticks in each section, at most 4096 |
| `water_source_conversion`, `lava_source_conversion` | Whether a flow between two sources becomes a source |
| `spread_vines` | Whether vines spread |
| `tnt_explodes` | Whether TNT and TNT minecarts can be primed and explode |
| `tnt_explosion_drop_decay` | Whether some of the loot of blocks that TNT takes is lost |
| `fire_spread_radius_around_player` | 0 stops fire and lava from setting fires. Every other value burns wherever blocks tick |
| `players_nether_portal_default_delay`, `players_nether_portal_creative_delay` | Ticks in a Nether portal before travel |
| `allow_entering_nether_using_portals` | Whether a portal leads into the Nether |
| `max_block_modifications` | The most blocks of one `fill` |
| `max_command_sequence_length` | The most commands that one [function](../guides/commands.md#functions) call, or all tick functions of one tick, run. Values above 1,048,576 count as that |
| `max_command_forks` | The most sources that one `execute` line takes through its steps and runs. Values above 1,048,576 count as that, so that a line always costs the tick a bounded time |
| `limited_crafting` | Whether a player crafts only the [recipes unlocked](progress.md) in its book. The client is told. A grid that no entry of the book makes, such as a dyed item, is never refused |
| `global_sound_events` | Whether an end portal that opens is heard by every player of the instance, or only by those near it |
| `player_movement_check`, `elytra_movement_check` | Whether a move that is too fast is refused, on foot and gliding |
| `send_command_feedback` | Whether a player is answered when a command works, and whether [other operators hear of it](../guides/commands.md#what-operators-hear) |
| `players_sleeping_percentage` | How many must be in bed to [skip the night](#sleeping) |
| `spawn_phantoms` | Whether [phantoms](#phantoms) come |
| `respawn_radius` | How far from the world spawn [players appear](#spread-around-the-spawn-point) |
| `spectators_generate_chunks` | Whether a spectator loads and generates chunks. Off, it sees those that others keep loaded |
| `locator_bar` | Whether clients are told where other players are ([locator bar](#locator-bar)) |
| `log_admin_commands` | Whether the console logs what a command of a player or of RCON changed |
| `fall_damage`, `fire_damage`, `drowning_damage`, `freeze_damage` | Whether players take the damage types of vanilla's `is_fall` (which holds the landing of an ender pearl), `is_fire`, `is_drowning` and `is_freezing` tags. Air, flames and frost still show |
| `reduced_debug_info` | Whether the client's debug screen hides coordinates and the like, told when the rule or the player's world changes |
| `ender_pearls_vanish_on_death` | Whether the pearls that a player has in the air go when it dies |
| `keep_inventory`, `show_death_messages`, `immediate_respawn` | What [happens at death](../adr/ADR-0270-death-and-respawn.md) |
| `max_entity_cramming` | How many others may overlap a player or mob before it is [crammed](#pushing-and-cramming); 0 turns cramming off |
| `pvp`, `natural_health_regeneration` | Whether players can hurt each other (with `pvp` off no player hurts another in any way, and arrows and tridents fly past them), and whether a fed player heals |
| `advance_weather`, `max_snow_accumulation_height` | Whether the [weather](#weather) changes by itself, and how deep snow gets |
| `spawn_mobs`, `spawn_monsters` | Whether mobs, and monsters among them, spawn |
| `mob_drops`, `mob_explosion_drop_decay` | Whether mobs drop loot, and whether some of the loot of blocks that a mob's explosion takes is lost |
| `spawner_blocks_work` | Whether monster spawners work |
| `block_drops`, `entity_drops`, `projectiles_can_break_blocks`, `block_explosion_drop_decay` | Whether broken blocks, carts, boats, item frames and paintings drop, whether projectiles break decorated pots, and whether beds and anchors that explode lose loot |
| `mob_griefing`, `show_advancement_messages` | Whether a burning projectile removes the powder snow that it hits and a [grazing](ai.md#grazing) sheep takes the grass, and whether advancements are announced |

Item frames and paintings still drop with `entity_drops` off ([#2739](https://github.com/orewyn/orewyn/issues/2739)), and zombies still break doors with `mob_griefing` off ([#2738](https://github.com/orewyn/orewyn/issues/2738)).

Orewyn keeps and saves every other rule and applies none of it. A plugin that has the behaviour, such as [Fallow](https://github.com/orewyn/fallow)'s, reads the value with `ctx.game_rule` and tests the effect there. A replay starts from the default rules.

## Pushing and cramming

Once a tick, each mob that a player keeps active and each player pushes what its box overlaps, by vanilla's numbers ([ADR-0680](../adr/ADR-0680-mobs-and-players-crowd-in-one-step.md)). Only mobs are moved: a client pushes its own player. A body that at least `max_entity_cramming` others overlap, riders not counted, takes 6 damage as `cramming`, one tick in four. With the default of 24, that takes 25 in one place.

A spectator, the dead, armour stands and bats take no part. A mob or player on a ladder or vine, or a spider on a wall, pushes others and is neither pushed nor counted. What is ridden does not move, and does not part from its riders.

Where Orewyn differs: minecarts neither push nor crowd, boats push but do not crowd, a team's collision rule holds only in clients, and only mobs that have health in Orewyn are hurt.

## Weather

`Weather` is the saved state: a clear time, a rain time, a thunder time and two flags. While `advance_weather` holds, each tick counts the timers down and draws new ones. `WeatherLevels` belong to a dimension with a sky, no ceiling and that is not the End; they fade by 0.01 a tick. It rains above a rain level of 0.2 and thunders when thunder times rain is above 0.9. `tick` returns what moved, for the packets to players.

A player is told of rain and thunder when they change, and on entering a world where it rains, as vanilla does. A new world starts clear on the client, so a clear one says nothing. [`/weather`](../guides/commands.md#weather) sets them. They dim the sky light of the day as vanilla does: rain takes 3 and thunder 5 from noon, so a thunderstorm lets players sleep by day, and a skipped night ends rain and thunder.

Each chunk within the simulation distance gets a weather tick of one column with one chance in 48, `random_tick_speed` times a tick. There, where the biome is cold and the block light low, water freezes from the edges, snow falls into layers up to `max_snow_accumulation_height` while it rains, and rain or snow fills cauldrons. Snow and ice melt by random ticks in block light. Rain puts out fire and burning players, and wets farmland.

Vanilla draws these from unseeded generators, so there is no seed to match.

In a thunderstorm the sky is as dark to monsters as at night, riptide and conduits take rain for water, and a channeling trident that hits under an open sky calls a bolt. Lightning strikes ticking chunks in vanilla's chance, is drawn to a lightning rod within 128 blocks or to an exposed living entity, and starts fire on normal and hard, powers rods and cleans copper. It harms players, turns pigs into zombified piglins and villagers into witches, charges creepers, recolours mooshrooms, removes turtles (leaving a bowl) and loose items, and damages carts. Now and then it leaves a skeleton horse whose trap springs when a player comes within 10 blocks ([ADR-0427](../adr/ADR-0427-the-kernel-runs-lightning.md)). Cases of all of it are recorded from vanilla.

A plugin hears of a strike before it happens and can cancel it (`orewyn:world/lightning-strike`, [ADR-0433](../adr/ADR-0433-plugins-decide-lightning-strikes.md)). A villager that a bolt spares without fire, within sight of a player, earns that player `lightning_rod_with_villager_no_fire`, and a channeled bolt on a villager earns its thrower `very_very_frightening`.

Not built yet: bolts and traps are not saved, and the helmets and bows of the skeletons of a trap are never enchanted. The ice and snow of the weather raise no plugin event.

## Local difficulty

The difficulty of a place, vanilla's `DifficultyInstance`, is `orewyn_shared::world::weather::effective_difficulty`: 0 on peaceful, else 0.75 to 6.75. It grows with the difficulty of the world, the days that the world has run (from day 3 to day 63), the moon and the inhabited time of the chunk (full after 3,600,000 ticks). Cases of it are recorded from vanilla.

The inhabited time is vanilla's `InhabitedTime`: it grows while a player who is no spectator is within 128 blocks of the middle of a chunk that is simulated. The kernel counts it once a second, in steps of 20 ticks, and not while the ticks are frozen ([ADR-0698](../adr/ADR-0698-the-kernel-counts-inhabited-time.md)). It is saved in the chunk when the chunk unloads and at a flush, such as `/save-all` and a stop; an autosave writes it only for a chunk that changed otherwise. A crash loses what was counted since. Slime worlds keep it, Polar worlds do not.

It decides the skeleton traps of [lightning](#weather) and how often [phantoms](#phantoms) come. A plugin reads it with `ctx.local_difficulty` (`host:worlds/read.local-difficulty`), for loaded chunks. What it does to the gear and ranks of monsters is a plugin's ([#2107](https://github.com/orewyn/orewyn/issues/2107)).

## Sleeping

A click on a bed sets the player's respawn point, and in the dark the player lies down. As vanilla, a bed refuses with its message when it is too far (3 blocks, 2 up or down), covered by a full block, taken, when it is day, or, outside creative mode, when a monster is within 8 blocks (5 up or down). A sleeper gets up with the button of its client, when day comes, when it is hurt or moved, and when its bed is gone. It then stands beside the bed. A straw bed sets no respawn point and falls apart when its sleeper gets up.

Plugins decide through `orewyn:player/sleep`, `wake` and `respawn-point` ([ADR-0419](../adr/ADR-0419-plugins-decide-sleep.md), [guide](../guides/sdk/events.md#sleep-and-respawn-points)).

`Sleepers` counts active players, sleepers and players asleep for 100 ticks, once a tick for each world. The night is skipped when both sleeper counts reach `players_sleeping_percentage` of the active players, rounded up and at least one; players read the count above the hotbar. The skip moves the clock to the next morning if `advance_time` holds, and wakes everyone.

## Respawn points

A player's respawn point is a bed or a respawn anchor, kept in its player data as vanilla's `respawn`, with the yaw and the pitch that the player looks with when it comes back. A bed or an anchor that a player sets itself keeps a level pitch ([ADR-0765](../adr/ADR-0765-a-respawn-point-keeps-its-pitch.md)). A respawn anchor holds up to four charges, which a plugin puts in with glowstone (`fallow:daylight` does), and a click on a charged one in the Nether sets the respawn point there. Each respawn at it takes a charge. A respawn waits for the chunk of the point to load. When the bed or the charge is gone, the player is told and comes back at the world's spawn point, [spread](#spread-around-the-spawn-point) as a new player is. A player who leaves from the death screen is saved with no health and respawns the same way when it joins again ([ADR-0432](../adr/ADR-0432-a-player-who-leaves-dead-respawns-at-the-join.md)).

### Spread around the spawn point

A new player, and a dead one with no respawn point, appears within `respawn_radius` blocks of the world's spawn point, or less where the [world border](#world-border) is nearer. The columns of that square are tried once each, in a scattered order, and the first that can be stood in is taken: on the top full block, with no fluid above it and room for a body. With none, or a radius of 0, the player appears on the spawn point. A search waits for the chunk of a column to load, for 10 seconds at most.

A spawn point that the config sets is exact, and so is that of a spectator, of an adventure player and of a world without sky light ([ADR-0450](../adr/ADR-0450-a-configured-spawn-is-exact.md)). Against vanilla, only a full cube counts as ground, so no spot is on a slab or stairs.

In the Nether and the End a bed explodes when used, as does a charged anchor outside the Nether. The explosion sets fire on solid ground, and whoever it kills dies by "Intentional Game Design". An anchor is heard when it becomes a respawn point; the player who respawns at it hears a charge go.

## Phantoms

Every 1200 to 2400 ticks of a dark world, phantoms may appear (at most one more than the difficulty's number, none on peaceful) 20 to 34 blocks above each player who is under the open sky at sea level or higher and has not slept for three days (`time_since_rest`). The longer without sleep, and the higher the [local difficulty](#local-difficulty) of the player's chunk, the likelier. They despawn as other mobs do, and `spawn_mobs` and `spawn_monsters` stop them too.

Where Orewyn differs: the link in the death message of such an explosion does not open the bug report. Phantoms hover where they appear (their flight comes with the mob AI).

## World border

A square around a centre, with a size that can change over ticks. Each dimension has its own. While it moves, its edges are where they were a tick ago, as in vanilla. The warning distance and time are sent to the client, which draws the warning. [`/worldborder`](../guides/commands.md#world-border) asks and sets the border of the sender's world.

It hurts a survival or adventure player who is farther out than the safe zone (`damage buffer`): each tick the blocks beyond it times `damage amount`, rounded down and at least 1, as the damage type `outside_border`, unless a block suffocates the player in that tick. The invulnerability after a hit spaces the hits out. A player cannot walk, glide or fly out of it: such a move is set back. One who is already outside, as after the border closed in, moves freely, and a spectator passes. Blocks outside cannot be broken, placed, used or poured into by players; commands and plugins are not limited. A Nether portal leads inside the destination's border.

The harm that the safe zone and the damage amount describe is kept and saved, and not applied yet.

## Locator bar

Each client is told where the other players of its world are, as vanilla does, once a tick ([ADR-0322](../adr/ADR-0322-waypoints-are-worked-out-each-tick.md), [ADR-0577](../adr/ADR-0577-the-locator-bar-looks-only-at-pairs-that-changed.md)). How much it is told depends on the distance:

| The other player is | The client is told | Told again when |
|---|---|---|
| In a chunk in its view | The block | The block changes |
| Beyond its view, within 332 blocks | The chunk | The chunk changes |
| Farther than 332 blocks | The direction | It turns by more than half a degree |

A player is off the bar while it sneaks on foot, while it wears a carved pumpkin or a mob or player head, and for everyone but spectators while it spectates. The client's view is the instance's view distance, without the ring of neighbour chunks.

Where Orewyn differs: players have no attributes yet, so `waypoint_transmit_range` and `waypoint_receive_range` cannot be changed, and a head hides by its item, not by its components. Only players are waypoints, and there are no teams to give one its colour.

## Where they are saved

As vanilla 26.4.1 does, in gzip NBT `{data, DataVersion}` files, read and written by `orewyn::storage::anvil` ([ADR-0139](../adr/ADR-0139-world-rules-are-saved-as-vanilla-does.md)):

| State | File | One for each |
|---|---|---|
| Game rules | `data/minecraft/game_rules.dat` | save |
| Weather | `data/minecraft/weather.dat` | save |
| World border | `dimensions/<namespace>/<path>/data/minecraft/world_border.dat` | dimension |
