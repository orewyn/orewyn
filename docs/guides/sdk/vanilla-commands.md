# The vanilla commands and the calls they need

A plugin can provide the vanilla commands: it takes their names ([events](events.md#commands)), and they run from players, signs, standard input, RCON, `execute` and functions. This page names, for each command that a plugin may take, the call that does its work, and the issue of each thing that the SDK cannot do yet. Command blocks do not run yet ([#1363](https://github.com/orewyn/orewyn/issues/1363), [#1364](https://github.com/orewyn/orewyn/issues/1364)).

The instance keeps `help`, `list`, `stop`, `op`, `deop`, `kick`, the ban and whitelist commands, `save-all`, `save-off`, `save-on`, `backup`, `pregenerate`, `profiler`, `instance`, `transfer` and `setidletimeout`. A plugin cannot take these names.

## What every command needs

| Need | Call | Missing |
|---|---|---|
| Arguments of every kind, selectors among them | `#[orewyn::command]` | |
| Who runs it, as whom and where | `cmd.source()`, `cmd.executor()`, `cmd.world()`, `cmd.position()`, `cmd.rotation()` | |
| Answer and result | the return value, `cmd.reply`, `cmd.set_result`; `cmd.succeed` for a command that changed something, which the operators and the log hear | |
| Running another command | `cmd.run`, `ctx.run_command`, `#[orewyn::command_ran]` | Levels 3 and 4: [#1749](https://github.com/orewyn/orewyn/issues/1749) |
| Targets that are players | the `PlayerHandle` of each entity of `<x:entities>` or `<x:players>`; its name with `ctx.player_name` | Everyone, with no argument: [#1733](https://github.com/orewyn/orewyn/issues/1733) |
| Targets that are other entities | only the plugin's own (`ctx.teleport_entity`, `ctx.remove_entity`) | [#1722](https://github.com/orewyn/orewyn/issues/1722) |

## Command by command

| Command | Call | Missing |
|---|---|---|
| `advancement` | `ctx.grant_advancement`, `revoke_advancement`, `grant_criterion`, `revoke_criterion` | `everything`, `from`, `until`, `through`: [#1747](https://github.com/orewyn/orewyn/issues/1747) |
| `attribute` | `ctx.attribute`, `set_attribute`, `reset_attribute` | Modifiers: [#1732](https://github.com/orewyn/orewyn/issues/1732); other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `bossbar` | the plugin keeps its bars and shows them with `ctx.boss_bar`, `remove_boss_bar` | A name given as a component: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `clear` | `ctx.inventory`, `take_items`, `clear_inventory`, `set_slot` | Item predicates: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `clone` | `ctx.blocks`, `block_entities`, `set_blocks`, `set_block_entities`, `fetch_chunks` | Biomes: [#1744](https://github.com/orewyn/orewyn/issues/1744) |
| `damage` | `ctx.damage_player` | Cause and attacker: [#1731](https://github.com/orewyn/orewyn/issues/1731); other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `data` | `ctx.block_entities`, `set_block_entities` for block entities | Entities, players, storage: [#1727](https://github.com/orewyn/orewyn/issues/1727) |
| `datapack`, `reload` | none | [#1730](https://github.com/orewyn/orewyn/issues/1730) |
| `defaultgamemode` | none | [#1738](https://github.com/orewyn/orewyn/issues/1738) |
| `dialog` | `ctx.show_dialog`, `close_dialog` for dialogs that the plugin builds | Dialogs of data packs: [#1730](https://github.com/orewyn/orewyn/issues/1730) |
| `difficulty` | `ctx.difficulty`, `set_difficulty` | |
| `effect` | `ctx.add_effect`, `remove_effect`, `clear_effects` | Other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `enchant` | `ctx.held_slot`, `inventory`, `set_slot` with the `minecraft:enchantments` component | Other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `execute` | `cmd.run` with a changed source; `ctx.blocks`, `biomes`, `dimension` for conditions | Its chain: [#1729](https://github.com/orewyn/orewyn/issues/1729); `store`: [#1724](https://github.com/orewyn/orewyn/issues/1724), [#1727](https://github.com/orewyn/orewyn/issues/1727); functions and predicates: [#1730](https://github.com/orewyn/orewyn/issues/1730) |
| `experience`, `xp` | `ctx.vitals`, `give_experience`, `set_level`, `set_progress` | |
| `fill`, `setblock` | `ctx.block_state`, `set_blocks`, `fill`, `set_block_entities`, `break_naturally` | Block data typed as text: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `fillbiome` | none | [#1744](https://github.com/orewyn/orewyn/issues/1744) |
| `forceload` | `ctx.keep_chunk`, `release_chunk` | Saved, listed, past 256: [#1745](https://github.com/orewyn/orewyn/issues/1745) |
| `function`, `return`, `schedule` | `ctx.run_command("function …")` and `ctx.after` while the built-in `function` is there | Providing them: [#1730](https://github.com/orewyn/orewyn/issues/1730) |
| `gamemode` | `ctx.set_game_mode` | |
| `gamerule` | `ctx.game_rule`, `set_game_rule` | |
| `give` | `ctx.give_items` | Components typed as text: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `item` | `ctx.set_slot`, `set_container`, `container` | Item modifiers: [#1730](https://github.com/orewyn/orewyn/issues/1730); other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `kill` | `ctx.damage_player` with `generic_kill` | Other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `locate` | `ctx.locate_structure` | Biomes and points of interest: [#1742](https://github.com/orewyn/orewyn/issues/1742) |
| `loot` | `ctx.roll_loot`, `give_items`, `set_slot` | Context and drops: [#1746](https://github.com/orewyn/orewyn/issues/1746) |
| `me`, `msg`, `say` | `ctx.tell_styled` to each player | Everyone: [#1733](https://github.com/orewyn/orewyn/issues/1733) |
| `particle` | `ctx.particle`, `show` | Options typed as text: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `place` | `ctx.place` for a structure file | [#1743](https://github.com/orewyn/orewyn/issues/1743) |
| `playsound`, `stopsound` | `ctx.play_sound`, `play_sound_from`, `stop_sound` | |
| `random` | the plugin's own random numbers, `ctx.random` | |
| `recipe` | none; `ctx.add_recipe` changes the recipes, not a player's book | [#1736](https://github.com/orewyn/orewyn/issues/1736) |
| `ride` | none | [#1735](https://github.com/orewyn/orewyn/issues/1735) |
| `rotate` | `ctx.teleport` for players | Other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `scoreboard`, `trigger` | only what one player sees (`ctx.sidebar`, `below_name`, `list_scores`) | [#1724](https://github.com/orewyn/orewyn/issues/1724) |
| `seed` | none | [#1741](https://github.com/orewyn/orewyn/issues/1741) |
| `setworldspawn` | `ctx.set_world_spawn` | |
| `spawnpoint` | `ctx.set_respawn_point` | |
| `spectate` | none | [#1734](https://github.com/orewyn/orewyn/issues/1734) |
| `spreadplayers` | `ctx.height`, `teleport` | Teams and other entities: [#1725](https://github.com/orewyn/orewyn/issues/1725), [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `summon` | `ctx.strike_lightning`; `ctx.spawn_entity` makes an entity of the plugin | [#1726](https://github.com/orewyn/orewyn/issues/1726) |
| `tag` | none | [#1723](https://github.com/orewyn/orewyn/issues/1723) |
| `team`, `teammsg` | only what one player sees (`ctx.team`) | [#1725](https://github.com/orewyn/orewyn/issues/1725) |
| `teleport`, `tp` | `ctx.teleport`, `move_player_to` | Other entities: [#1722](https://github.com/orewyn/orewyn/issues/1722) |
| `tellraw`, `title` | `ctx.tell_styled`, `title`, `action_bar`, `clear_title` | A component typed as text: [#1728](https://github.com/orewyn/orewyn/issues/1728) |
| `test` | none | [#1750](https://github.com/orewyn/orewyn/issues/1750) |
| `tick` | `ctx.tick_rate` reads the rate | [#1739](https://github.com/orewyn/orewyn/issues/1739) |
| `time` | `ctx.world_time`, `world_clock`, `set_world_time` | `pause`, `resume`, `rate`: [#1740](https://github.com/orewyn/orewyn/issues/1740) |
| `waypoint` | none | [#1737](https://github.com/orewyn/orewyn/issues/1737) |
| `weather` | `ctx.weather`, `set_world_weather` | |
| `worldborder` | `ctx.world_border`, `set_border_center`, `set_border_size`, `set_border_harm` | |
