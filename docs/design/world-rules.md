# World rules

Weather and sleeping are the module `orewyn::vanilla::rules` ([ADR 0185](../adr/0185-the-world-rules-crate.md)). It holds state and makes decisions; the server applies them. Game rules are `orewyn_shared::world::game_rules`, and the kernel applies them ([ADR 0663](../adr/0663-the-kernel-holds-the-game-rules.md)). The world border is `orewyn_shared::world::border`, and the kernel ticks, shows and enforces it ([ADR 0710](../adr/0710-the-kernel-ticks-and-enforces-the-world-border.md)). The wiring of weather and sleeping into the tick, the packets and the commands is not built yet: it is part of [0.5.2](../milestones/0.5.2.md). The day cycle belongs to [0.2.4](../milestones/0.2.4.md).

## Game rules

One typed registry holds every rule of vanilla 26.4.1 with its ID, category, type, default and bounds ([ADR 0186](../adr/0186-the-game-rule-registry.md)). A typed key (`KEEP_INVENTORY`, `RANDOM_TICK_SPEED`) reads a value of the right type. A change returns a `RuleChange`. No plugin event carries it yet.

`/gamerule` asks and sets the rules of the sender's world. A change is saved at once and applies at once. A world with no saved rules starts with vanilla's defaults, and `random_tick_speed` with the config's `tick.random-tick-speed`.

### Which rules are applied

| Rule | What it changes |
|---|---|
| `advance_time` | Whether the time of day passes |
| `random_tick_speed` | Random ticks in each section, at most 4096 |
| `water_source_conversion`, `lava_source_conversion` | Whether a flow between two sources becomes a source |
| `spread_vines` | Whether vines spread |
| `tnt_explodes` | Whether TNT can be primed and primed TNT explodes |
| `tnt_explosion_drop_decay` | Whether some of the loot of blocks that TNT takes is lost |
| `fire_spread_radius_around_player` | 0 stops fire and lava from setting fires. Every other value burns wherever blocks tick |
| `players_nether_portal_default_delay`, `players_nether_portal_creative_delay` | Ticks in a Nether portal before travel |
| `allow_entering_nether_using_portals` | Whether a portal leads into the Nether |
| `max_block_modifications` | The most blocks of one `fill` |
| `player_movement_check`, `elytra_movement_check` | Whether a move that is too fast is refused, on foot and gliding |
| `send_command_feedback` | Whether a player is answered when a command works, and whether [other operators hear of it](../guides/commands.md#what-operators-hear) |
| `locator_bar` | Whether clients are told where other players are ([locator bar](#locator-bar)) |
| `log_admin_commands` | Whether the console logs what a command of a player or of RCON changed |

Every other rule is kept and saved and changes nothing yet: its behaviour is not built, and comes with the rule's effect. A replay starts from the default rules.

## Weather

`Weather` is the saved state: a clear time, a rain time, a thunder time and two flags. While `advance_weather` holds, each tick counts the timers down and draws new ones. `WeatherLevels` belong to a dimension with a sky, no ceiling and that is not the End; they fade by 0.01 a tick. It rains above a rain level of 0.2 and thunders when thunder times rain is above 0.9. `tick` returns what moved, for the packets to players.

A loaded chunk can be struck (one in 100,000 each thunder tick) and gets a snow and ice tick with one chance in 48, `random_tick_speed` times. Each decision takes the few facts it needs (a heightmap height, the block light, whether a neighbour is water) and returns what to do.

Vanilla draws these from unseeded generators, so there is no seed to match. orewyn takes a seeded generator and draws in vanilla's order, so a run can be repeated.

## Sleeping

`Sleepers` counts active players, sleepers and players asleep for 100 ticks. It is a sum, so each region counts its own and one global task of the world adds them up. The night is skipped when both sleeper counts reach `players_sleeping_percentage` of the active players, rounded up and at least one. The skip wakes everyone, moves the clock if `advance_time` holds, and ends rain if `advance_weather` holds.

## World border

A square around a centre, with a size that can change over ticks. Each dimension has its own. While it moves, its edges are where they were a tick ago, as in vanilla. The warning distance and time are sent to the client, which draws the warning. [`/worldborder`](../guides/commands.md#world-border) asks and sets the border of the sender's world.

It hurts a survival or adventure player who is farther out than the safe zone (`damage buffer`): each tick the blocks beyond it times `damage amount`, rounded down and at least 1, as the damage type `outside_border`, unless a block suffocates the player in that tick. The invulnerability after a hit spaces the hits out. A player cannot walk, glide or fly out of it: such a move is set back. One who is already outside, as after the border closed in, moves freely, and a spectator passes. Blocks outside cannot be broken, placed, used or poured into by players; commands and plugins are not limited. A Nether portal leads inside the destination's border.

The harm that the safe zone and the damage amount describe is kept and saved, and not applied yet.

## Locator bar

Each client is told where the other players of its world are, as vanilla does, once a tick ([ADR i0416](../adr/i0416-waypoints-are-worked-out-each-tick.md)). How much it is told depends on the distance:

| The other player is | The client is told | Told again when |
|---|---|---|
| In a chunk in its view | The block | The block changes |
| Beyond its view, within 332 blocks | The chunk | The chunk changes |
| Farther than 332 blocks | The direction | It turns by more than half a degree |

A player is off the bar while it sneaks on foot, while it wears a carved pumpkin or a mob or player head, and for everyone but spectators while it spectates. The client's view is the instance's view distance, without the ring of neighbour chunks.

Where orewyn differs: players have no attributes yet, so `waypoint_transmit_range` and `waypoint_receive_range` cannot be changed, and a head hides by its item, not by its components. Only players are waypoints, and there are no teams to give one its colour.

## Where they are saved

As vanilla 26.4.1 does, in gzip NBT `{data, DataVersion}` files, read and written by `orewyn::storage::anvil` ([ADR 0187](../adr/0187-world-rules-are-saved-as-vanilla-does.md)):

| State | File | One for each |
|---|---|---|
| Game rules | `data/minecraft/game_rules.dat` | save |
| Weather | `data/minecraft/weather.dat` | save |
| World border | `dimensions/<namespace>/<path>/data/minecraft/world_border.dat` | dimension |
