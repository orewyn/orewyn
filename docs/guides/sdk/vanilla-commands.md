# The vanilla commands and the calls they need

A plugin can provide the vanilla commands: it takes their names ([events](events.md#commands)), and they run from players, signs, standard input, RCON, `execute` and functions. This page names, for each command that a plugin may take, the call that does its work, and the issue of each thing that the SDK cannot do yet. Command blocks run commands only through a plugin ([command blocks](events.md#command-blocks-and-their-minecart)).

A plugin can take every name, those of the commands that operate the instance too, such as `help` and `stop` ([ADR-3414](../../adr/ADR-3414-a-plugin-takes-any-name.md)). The instance still provides these commands: they leave it ([ADR-3413](../../adr/ADR-3413-the-commands-that-orewyn-provides.md)) once the SDK has their calls ([#3415](https://github.com/orewyn/orewyn/issues/3415), [#3416](https://github.com/orewyn/orewyn/issues/3416)). `backup`, `pregenerate` and `profiler` become calls without a command ([#3417](https://github.com/orewyn/orewyn/issues/3417)), and `instance` moves to the proxy ([#3424](https://github.com/orewyn/orewyn/issues/3424)).

A plugin does the work of `op`, `deop`, the ban commands and `whitelist` with [`host:access`](data.md#operators-bans-and-the-whitelist).

## What every command needs

| Need | Call | Missing |
|---|---|---|
| Arguments of every kind, selectors among them | `#[orewyn::command]` | |
| Who runs it, as whom and where | `cmd.source()`, `cmd.executor()`, `cmd.world()`, `cmd.position()`, `cmd.rotation()` | |
| Answer and result | the return value, `cmd.reply`, `cmd.set_result`; `cmd.succeed` for a command that changed something, which the operators and the log hear | |
| Running another command | `cmd.run`, `ctx.run_command`, `#[orewyn::command_ran]` | Levels 3 and 4 only for a sender who has them and typed the command, in the same tick |
| Targets that are players | the `PlayerHandle` of each entity of `<x:entities>` or `<x:players>`; its name with `ctx.player_name` | Everyone, with no argument: `ctx.online_players` |
| Targets that are other entities | the `uuid` of each, with the `*_any` methods ([any entity](data.md#any-entity)); permission `host:entities/any` | |

## Command by command

| Command | Call | Missing |
|---|---|---|
| `advancement` | `ctx.grant_advancement`, `revoke_advancement`, `grant_criterion`, `revoke_criterion`; `everything`, `from`, `until` and `through` over `ctx.advancements`, which gives each one with its parent ([listing](events.md#list-the-advancements)) | |
| `attribute` | `ctx.attribute_value`, `attribute`, `set_attribute`, `reset_attribute`, `attribute_modifiers`, `add_attribute_modifier`, `remove_attribute_modifier`; other entities `attribute_value_any`, `attribute_any`, `set_attribute_any`, `attribute_modifiers_any`, `add_attribute_modifier_any` | |
| `bossbar` | the plugin keeps its bars and shows them with `ctx.boss_bar`, `remove_boss_bar`; a name given as a component with `ctx.parse_text` | |
| `clear` | `ctx.inventory`, `take_items`, `clear_inventory`, `set_slot`; a predicate with `ctx.parse_item_predicate` | |
| `clone` | `ctx.blocks`, `block_entities`, `set_blocks`, `set_block_entities`, `fetch_chunks`; scheduled ticks with `ctx.scheduled_ticks` and `schedule_ticks`; biomes with `ctx.biomes` and `set_biomes` | |
| `compute` | `ctx.compute_int`, `compute_float` ([number providers](data.md#number-providers)) | |
| `damage` | `ctx.damage_player`; other entities `damage_any`; `at` `damage_any_at`; `by` and `from` `damage_any_by` | |
| `data` | `ctx.block_entities`, `set_block_entities` for block entities, with [paths on the NBT](data.md#paths-on-a-value-that-you-hold); `fetch_data`, `merge_data`, `set_data`, `remove_data` for [entities, players and storage](data.md#nbt-of-entities-players-and-storage) | |
| `datapack`, `reload` | `data_packs::packs` and `ctx.reload_data_packs` ([switch and reload packs](data.md#switch-and-reload-packs)) | |
| `defaultgamemode` | `ctx.set_default_game_mode` | The save of the default world [keeps it over a restart](../configure.md#game-mode-spawn-and-flight), as with the built-in command. |
| `dialog` | `ctx.show_dialog` for dialogs that the plugin builds, `show_named_dialog` for those of data packs and of vanilla and for one that is [written out](data.md#written-out-values); `close_dialog` for the first kind, `close_any_dialog` for whatever is open | The dialog list of the pause screen and the quick actions hold no dialogs of packs: [data packs](data.md#data-packs) |
| `difficulty` | `ctx.difficulty`, `set_difficulty`, `local_difficulty` | |
| `effect` | `ctx.add_effect`, `remove_effect`, `clear_effects`; other entities `add_effect_any` and its like | |
| `enchant` | `ctx.held_slot`, `inventory`, `set_slot` with the `minecraft:enchantments` component | Reading what another entity holds: `fetch_data` |
| `execute` | `cmd.run` with a changed source (`eyes` for `anchored eyes`); its chain with `cmd.resolve` and `resolved.resolve`, and its result with `resolved.set_result`; resolved entities give `at` and `rotated as` their world and rotation; `ctx.blocks`, `biomes`, `dimension` for conditions | `if data` with `fetch_data`, whose answer is empty where nothing matches; `store` into data with `set_data`, into scores: [#1724](https://github.com/orewyn/orewyn/issues/1724); `if function` with `Words::Function`; `store` of `function` with `cmd.run` and a tag; `if predicate` with `ctx.test_predicate`, which takes a [written out](data.md#written-out-values) predicate |
| `experience`, `xp` | `ctx.vitals`, `add_experience`, `set_level`, `set_progress` | |
| `fill`, `setblock` | `ctx.block_state`, `set_blocks`, `fill`, `set_block_entities`, `break_naturally`; block data typed as text with `ctx.parse_snbt` | |
| `fillbiome` | `ctx.biome_id`, `set_biomes` with each block of the box; `replace` with `ctx.biomes` | |
| `forceload` | `ctx.add_forced_chunk`, `remove_forced_chunk`, `forced_chunks` | |
| `function`, `return`, `schedule` | `cmd.run_function` and `ctx.run_function`, also while a plugin holds `function`; `ctx.end_function` for `return <value>` and `return fail`, `cmd.return_run` for `return run` ([running a command](events.md#commands)); `ctx.after` | The files and what a function returns: `data_packs` and `#[orewyn::command_ran]` ([data packs](data.md#data-packs)) |
| `gamemode` | `ctx.set_game_mode` | |
| `gamerule` | `ctx.game_rule`, `set_game_rule` | |
| `give` | `ctx.give_items_owned`; components typed as text with `ctx.parse_item` | |
| `item` | entities: `ctx.fetch_item_slots`, `set_item_slot` ([every item slot](data.md#every-item-slot)); blocks: `set_container`, `container` | `item modify` with `ctx.modify_item`, which takes a [written out](data.md#written-out-values) modifier |
| `kill` | `ctx.kill_any` | |
| `locate` | `ctx.find_structure`, which takes a tag and says the ID that it found; `ctx.locate_biome`, `ctx.locate_point`; `ctx.locate_structure` for one ID within a radius | |
| `loot` | `ctx.roll_loot_with`, `roll_fishing`, which take a [written out](data.md#written-out-values) table, `give_items`, `set_slot`, `spawn_item` | |
| `me`, `msg`, `say` | a `<x:message>` argument and `ctx.send_player_message` to each reader, which keeps the player's signature ([events](events.md#commands)) | |
| `particle` | `ctx.particle_burst` (spread, speed, count, force), `particle`, `show`; options typed as text with `ctx.parse_particle` | |
| `place` | `ctx.place` for a structure file. Vanilla's features, jigsaws, structures and templates are [Fallow's](https://github.com/orewyn/fallow/tree/main/plugins/fallow-commands): its `/place` places them with `ctx.block`, `ctx.build` and `ctx.restore_entities`. `structures::saved` reads what a structure block saved | |
| `playsound`, `stopsound` | `ctx.play_sound`, `play_sound_at`, `play_sound_from`, `stop_sound` | |
| `posteffect` | `ctx.post_effects`, `add_post_effect`, `remove_post_effect`, `clear_post_effects` ([post effects](data.md#post-effects)); whether a change does anything, which the answer of vanilla says, from the list before it | |
| `random` | the plugin's own random numbers, `ctx.random` | |
| `recipe` | `ctx.give_recipe`, `take_recipe`, with `*` for every recipe; how many they change, with `recipes_to_give` and `recipes_to_take` before the call ([progress](events.md#a-players-progress-and-toasts)); `ctx.add_recipe` changes the instance's recipes | |
| `ride` | `ctx.mount_any`, `dismount_any`, and `riding_any` for its messages ([any entity](data.md#any-entity)); refuse what vanilla refuses, such as a player as the vehicle | |
| `rotate` | `ctx.turn` for players, with `Angle::By` for `~`, and `look_at` or `look_at_entity` for `facing` ([turn a player](data.md#turn-a-player)); `turn_any` for any entity | |
| `scoreboard`, `trigger` | `<x:score_holders>` and `<x:score_holder>` for the holders; `ctx.set_objective`, `set_score`, `add_score`, `set_trigger`, `set_score_display` ([scoreboard](data.md#the-scoreboard)) | |
| `seed` | `ctx.seed` | |
| `setworldspawn` | `ctx.set_world_spawn`, with a `Rotation` for the angle | |
| `spawnpoint` | `ctx.set_respawn_point` | |
| `stop`, `save-all`, `save-off`, `save-on`, `setidletimeout` | `ctx.stop_instance`, `save_instance` with `#[orewyn::saved]`, `set_autosave`, `autosave`, `set_idle_timeout` ([operate](data.md#stop-save-and-the-idle-timeout)) | |
| `spectate` | `ctx.spectate`, `stop_spectating` ([camera](events.md#camera)); refuse a player who is no spectator, as vanilla does | |
| `spreadplayers` | `ctx.height`, `teleport`, `teleport_any`; to keep teams together, `ctx.team_of` | |
| `summon` | `ctx.summon` for a mob with its NBT, `strike_lightning`; `ctx.spawn_entity` makes an entity of the plugin | |
| `swing` | `ctx.play_swing_any`, which does nothing to what is not living; refuse a selection with nothing living, as vanilla does | |
| `tag` | `ctx.add_tag_any`, `remove_tag_any`, `tags_any`, for players and other entities alike | |
| `team`, `teammsg` | `ctx.set_instance_team`, `add_team_member`, `remove_team_member`, `remove_instance_team`, `send_team_message`; `deathMessageVisibility` is `Team::death_messages` ([teams](data.md#teams)) | |
| `teleport`, `tp` | `ctx.teleport`, `move_player_to`; other entities `teleport_any` | |
| `tellraw`, `title` | `ctx.tell`, `title`, `action_bar`; the parts of `/title` with `set_title`, `set_subtitle`, `set_title_times`, `hide_title` (`clear`) and `clear_title` (`reset`); a component typed as text with `ctx.parse_text` | |
| `test` | `ctx.run_test`, `rerun_test`, `reset_test`, `clear_test`, `stop_tests` ([game tests](data.md#run-game-tests)); the block for `run` and the closest block with `ctx.height` and `ctx.block_entities`; why a test would not start with `check_test`, and `in_test_environment` | |
| `tick` | `ctx.set_tick_rate`, `set_frozen`, `step_ticks`, `sprint_ticks`; `ctx.ticking` and `tick_time` for `query` | |
| `time` | `ctx.world_time`, `game_time`, `world_clock`, `set_world_time`, `set_world_clock_rate`, `set_world_clock_paused` | |
| `waypoint` | `ctx.waypoints`, `waypoint`, `set_waypoint` ([locator waypoints](data.md#locator-waypoints)) | Only players have a waypoint |
| `weather` | `ctx.weather`, `weather_timers`, `set_world_weather`, `set_world_weather_timers` | |
| `worldborder` | `ctx.world_border`, `set_border_center`, `set_border_size`, `set_border_harm` | |
