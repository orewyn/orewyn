# Commands, operators and access lists

Players type commands with `/`. The [console](operations.md#console) takes the same lines, without or with the `/`, at operator level 4, with history and Tab completion. So does [RCON](operations.md#rcon), which shows the answer.

## Become an operator

Most commands, `/gamemode` among them, need operator level 2 or more, and a player starts at level 0: such a player is told that the command does not exist. Type this in the terminal that runs the instance:

```text
op YourName
```

It lasts, because it is written to the ops file. As an operator you also have the client's game mode switcher (hold F3 and press F4) and F3+N, which work as `/gamemode` does.

## Built-in commands

| Command | Level | What it does |
|---|---|---|
| `help [<command and words>]` | 0 | Lists what you may run; `help whitelist add` shows that one way |
| `list [uuids]` | 0 | Lists the players online, with `uuids` each with the UUID |
| `me <action>` | 0 | Says what you do |
| `msg <players> <message>` (`tell`, `w`) | 0 | Sends a private message, also [across a cluster](clusters.md#private-messages) |
| `say <message>` | 2 | Says something to everyone |
| `tellraw <players> <component>` | 2 | Sends a [text component](#text-components) to the chat |
| `title <players> title|subtitle|actionbar <component>`, `title <players> times <fade in> <stay> <fade out>`, `title <players> clear|reset` | 2 | Shows [titles](#text-components) and the line above the hotbar. A subtitle shows with the next title; `reset` also restores the default times |
| `playsound <sound> [<source> [<players> [<x y z> [<volume> [<pitch> [<min volume>]]]]]]` | 2 | Plays a [sound](#sounds) |
| `stopsound <players> [<source or *> [<sound>]]` | 2 | Stops [sounds](#sounds) |
| `give <players> <item> [<count>]` | 2 | Gives items; what does not fit drops at the player's feet. The item may have [components](#item-components) |
| `clear [<players>] [<item>] [<count>]` | 2 | Removes items from inventories; `<item>` is a name or an item predicate as in vanilla, such as the tag `#minecraft:planks`. A count of 0 only counts them. One line sums up all players, and it fails when nothing matches |
| `recipe give <players> <recipe or *>`, `recipe take <players> <recipe or *>` | 2 | Unlocks or locks recipes of the recipe book |
| `teleport` (`tp`) `[<entities>] <entity or x y z> [<yaw> <pitch>]` | 2 | Moves entities; yaw and pitch go with a position. An x or z without a decimal point is the centre of the block |
| `execute …` | 2 | [Runs a command as others, elsewhere and if something holds](#execute) |
| `function <name or #tag> [<arguments>]` | 2 | Runs [functions](#functions) of the world's data packs |
| `return <value>`, `return fail`, `return run <command>` | 2 | Ends a [function](#functions); outside one, `return run` only runs the command |
| `tag <targets> add|remove <name>`, `tag <targets> list` | 2 | Adds, removes and lists [tags](#tags) |
| `gamemode <mode> [<players>]` | 2 | Sets the game mode |
| `defaultgamemode <mode>` | 2 | Sets the mode of [new players](configure.md#game-mode-spawn-and-flight), also after a restart; with `force-gamemode` the players online take it too |
| `effect give <targets> <effect> [<seconds or infinite> [<amplifier> [<hideParticles>]]]`, `effect clear [<targets> [<effect>]]` | 2 | Gives and takes [status effects](#status-effects) |
| `experience add <players> <amount> [points|levels]`, `experience set <players> <amount> [points|levels]`, `experience query <player> points|levels` (`xp`) | 2 | [Gives, sets and asks experience](#experience) |
| `spectate [<player or entity UUID> [<player>]]` | 2 | Puts a spectator's view into a player or an entity; without a target, back ([spectating](run.md#spectating)) |
| `setblock <x y z> <block> [destroy|keep|replace|strict]` | 2 | Changes a block |
| `fill <from> <to> <block> [destroy|hollow|keep|outline|strict]` | 2 | Changes a box of blocks |
| `fill <from> <to> <block> replace [<filter> [destroy|hollow|outline|strict]]` | 2 | Changes the blocks of a box that the filter names |
| `place feature <feature> [<x y z>]`, `place structure <structure> [<x y z>]`, `place jigsaw <pool> <target> <max depth> [<x y z>]`, `place template <template> [<x y z> [<rotation> [<mirror> [<integrity> [<seed> [strict]]]]]]` | 2 | [Places parts of a world](#place) |
| `locate structure <structure or #tag>`, `locate biome <biome or #tag>`, `locate poi <type or #tag>` | 2 | Finds the nearest one |
| `seed` | 2 | Shows the seed of the world |
| `dialog show <targets> <dialog>`, `dialog clear <targets>` | 2 | Shows a dialog of the vanilla data, such as `server_links`, or closes the one shown. A dialog definition in the command is not taken |
| `time set <day|noon|night|midnight|ticks>`, `time add <ticks>`, `time query <daytime|gametime|day>` | 2 | The time of your world |
| `setworldspawn [<x y z> [<yaw> <pitch>]]` | 2 | Sets where players appear and which way they look; the angle is 0 0 if you give none. Saved in the world. A `spawn` in the config wins at the next start |
| `difficulty [peaceful|easy|normal|hard]` | 2 | Asks or sets the difficulty of your world, saved in the save's `level.dat` |
| `gamerule <rule> [<value>]` | 2 | Asks or sets a game rule of your world, saved in the save's `game_rules.dat`. [Which rules change something](../design/world-rules.md#which-rules-are-applied) |
| `waypoint list`, `waypoint modify <player> color …`, `waypoint modify <player> style …` | 2 | The [locator bar](#locator-bar) |
| `forceload add <x> <z> [<x> <z>]`, `forceload remove <x> <z> [<x> <z>]`, `forceload remove all`, `forceload query [<x> <z>]` | 2 | [Force loaded chunks](#force-loading) of your world |
| `weather clear|rain|thunder [<time>]` | 2 | The [weather](#weather) of your world |
| `summon <entity> [<x y z> [<data>]]` | 2 | Puts a mob or a `lightning_bolt` into your world. Other entity types are refused, and the only data taken is a negative `{Age:-24000}` on an animal that grows up (a baby), `Owner` with `Sitting`, `{Trusting:1b}` and `{InLove:600}` on an animal, `{IsBaby:1b}` and `{CanBreakDoors:1b}` on a `zombie` and `{powered:1b}` on a `creeper`. `Tags` on any mob, such as `{Tags:["keeper"]}`, gives it those tags at once |
| `worldborder get`, `worldborder set <width> [<time>]`, `worldborder add <width> [<time>]`, `worldborder center <x> <z>` | 2 | The [world border](#world-border) of your world |
| `worldborder damage amount|buffer <number>`, `worldborder warning distance <blocks>`, `worldborder warning time <time>` | 2 | Its other settings |
| `test run <test>`, `test runclosest`, `test resetclosest`, `test stop`, `test clearall [<radius>]` | 2 | The [game tests](#game-tests) of data packs |
| `kick <players> [<reason>]` | 3 | Disconnects players |
| `transfer <hostname> [<port> [<players>]]` | 3 | Sends players to another instance, on port 25565 unless one is given. It must have `allow-transfers = true` |
| `instance <name> [<players>]` | 2 | On a proxy only, which checks its own `ops.json`: [moves the players](clusters.md#move-players) there |
| `proxy-version` | 0 | On a proxy only: [shows what the proxy runs](clusters.md#see-what-the-proxy-runs) |
| `ban <players> [<reason>]` | 3 | Bans players |
| `ban-ip <address or player> [<reason>]` | 3 | Bans an address |
| `banlist [players|ips]` | 3 | Shows the bans |
| `pardon <name>`, `pardon-ip <address>` | 3 | Lifts a ban |
| `whitelist on|off|list|reload|add <name>|remove <name>` | 3 | Manages the whitelist |
| `op <name>`, `deop <name>` | 3 | Gives operator level `op-permission-level` (4 by default) or takes it |
| `backup`, `backup list` | 4 | [Backs up the saved worlds](worlds.md#back-up-and-restore) |
| `pregenerate start <radius> [<x> <z>]`, `pregenerate start border`, `pregenerate pause|resume|cancel|status` | 4 | [Generates your world ahead of its players](worlds.md#generate-a-world-ahead-of-its-players) |
| `profiler start|stop` | 4 | [Measures what each plugin costs](operations.md#plugin-profiler) |
| `setidletimeout <minutes>` | 3 | Sets `player-idle-timeout` until the instance stops; 0 turns it off. Not on a game instance, whose proxy holds the key |
| `save-all [flush]` | 4 | Saves the worlds and the players now, [beside the ticks](worlds.md#back-up-and-restore). It answers `Saved the game` once the files are written, so `flush` changes nothing. Inside a function the next command waits for the save |
| `save-off`, `save-on` | 4 | Stops and starts the [saving between ticks](worlds.md#back-up-and-restore). A stop, `save-all`, a backup and the unload of a chunk still save |
| `stop` | 4 | Stops the instance |

A player is named by name or by a [selector](#selectors), also for `op`, `deop`, `pardon` and `whitelist add` and `remove`, which change every player it finds. A selector in the reason of `kick`, `ban` or `ban-ip` becomes the names of what it finds. A coordinate is a number, or `~` with an offset from where the command runs; three of `^` with offsets count left, up and forwards from where it looks.

## Item components

`give` takes the components of an item as vanilla writes them: `give @s diamond_sword[enchantments={sharpness:5},damage=7]`. `name=value` sets a component, with the value in SNBT, and `!name` takes a default of the item away. A component that does not exist, that is written twice or whose value is not one of it is refused. A component that clients are not sent yet is stored as written and not checked. A text in a component, such as a custom name or a line of lore, must be one that vanilla reads: `custom_name={nonsense:1}` is refused.

## Text components

`tellraw` and `title` take a component written as in vanilla: a word or a quoted string, a list, or a compound such as `{text:"Hello",color:"gold",bold:true}`. JSON works too.

```text
tellraw @a ["",{text:"Join ",color:"gray"},{text:"the arena",color:"gold",click_event:{action:"run_command",command:"/instance arena"}}]
```

Read: `text`, `translate` with `with`, `keybind`, `extra`, `color`, `bold`, `italic`, `underlined`, `strikethrough`, `obfuscated`, `insertion`, `font`, `shadow_color` as one number, the click actions `run_command`, `suggest_command`, `open_url` and `copy_to_clipboard`, and the hover actions `show_text` and `show_item`. Refused, with a message: `selector`, `score` and `nbt` components and the other click and hover actions.

## Written books

A written book from a data pack, a loot table or a vanilla world can hold `selector`, `score` and `nbt` components. Orewyn fills them in when the book is first used, and marks the book as `resolved`, so the text stays as it was for later readers.

- `@s` is the reader. A lectern fills in the book when a player puts it there: `@s` is that player, and distances count from the lectern.
- A selector in a used book needs level 2, as in a command. Without it the page stays as written, and the book is marked as `resolved`, as in vanilla. A lectern fills in selectors for every player.
- A score shows nothing, as the instance has no scoreboard objectives.
- A lectern also fills in a book that it gets from block data, a structure, an item or a plugin. It has no `@s` then.
- A lectern of a saved world keeps its book as it is, as in vanilla.
- An `nbt` component shows the values that its path leads to in the data of the entities of `entity`, of the block entity at `block`, or of the command storage `storage`, as in vanilla: coloured SNBT, without colours with `plain`, or read as a text component with `interpret`. It needs level 2 only for a selector.
  - A player's data is what its player file holds, with world IDs for the dimension names, and `UUID` and `SelectedItem`.
  - The keys of a compound are in the order that the instance holds them, which can differ from vanilla's.
  - A command storage is what [`host:nbt`](sdk/data.md#nbt-of-entities-players-and-storage) put there. A storage that nothing was put in is empty.
- A page whose filled text is over 32,767 characters of JSON leaves the whole book as written.

## Sounds

A sound is a name of vanilla or of a resource pack, `entity.experience_orb.pickup`; the source is the volume slider it is under, `master` without one. Without players it plays for you, without a place where the command runs. A volume above 1 carries farther, 16 blocks each. A player farther away hears nothing, or with a min volume hears it that loud from 2 blocks towards the place.

Unlike vanilla, Tab does not complete sound names, and the source of `stopsound` is not completed.

## Status effects

`effect give` takes the name of an effect with or without `minecraft:`, such as `speed`. Without a time it lasts 30 seconds, and `infinite` never ends. The amplifier is the level minus one, 0 to 255. Effects change movement, combat and health as in vanilla and stay over a new join. `effect` reaches players and the mobs that have health, so `effect give @e[type=wolf] instant_damage 1 10` kills the wolves. A mob also gets effects from [potions and tipped arrows](../design/ai.md#potions-and-effects). Food gives and removes effects too: a golden apple, rotten flesh, milk.

## Experience

`experience add` takes points unless you say `levels`; a negative amount takes experience away, and a player who has less loses all of it. `experience set alice 30 levels` puts alice at level 30 and keeps the part of the next level. `set` in points fills that part, and only takes fewer points than the level holds. `query` answers the level, or the points into it. A plugin that watches [`orewyn:player/experience`](sdk/events.md) hears `add` with the cause `Command`, and can change or cancel it; `set` raises no event.

## Selectors

| Selector | Means |
|---|---|
| `@s` | What runs the command |
| `@p` | The nearest player |
| `@n` | The nearest entity |
| `@r` | A random player |
| `@a` | Every player |
| `@e` | Every entity |

As in vanilla, `@e` and `@n` find no dead player, and the others do. They also find minecarts, boats, armour stands, item frames, paintings, end crystals, falling blocks and primed TNT. `tp` moves those inside their own world and `tag` changes their tags, except for a falling block and primed TNT. `tag=` and `name=` read what is saved on them. A selector needs [`orewyn:selector`](#the-rights-of-operators), which operators of level 2 have. It takes vanilla's options in brackets, such as `@e[type=item,distance=..5,limit=2]`: `x`, `y`, `z`, `dx`, `dy`, `dz`, `distance`, `limit`, `sort`, `type` (also `#tag`), `name`, `gamemode`, `level`, `x_rotation`, `y_rotation`, `tag`, `team` (a team that a plugin made, [teams](sdk/data.md#teams)) and `scores` (`scores={kills=1..,deaths=0}`, on the [scoreboard](sdk/data.md#the-scoreboard) of the instance). Once a place or a distance is asked for, only the world of the command is searched. As in vanilla, `dx`, `dy` and `dz` find each entity whose hitbox meets the box, by its size, age and pose.

Where Orewyn differs:

- `advancements`, `nbt` and `predicate` are refused.
- The NPCs of plugins are not found.
- An entity that is no player is named after its type, such as `Item`.

## Tags

A tag marks a player or an entity, and the selector option `tag=` picks by it: `@e[tag=farm]` has the tag, `@e[tag=!farm]` does not, `@e[tag=]` has no tag and `@e[tag=!]` has one. An entity takes at most 1024 tags. They are saved with players and entities as vanilla's `Tags`, so the tags of a vanilla world are there too.

## Execute

`execute <step>… run <command>` runs a command after its steps, which are vanilla's: `as`, `at`, `positioned [as]`, `rotated [as]`, `facing [entity]`, `align`, `anchored`, `in`, and `if` or `unless` with `entity`, `block`, `blocks`, `biome`, `dimension`, `loaded` or `function`. A chain may also end in a condition, which answers whether it holds; `function` cannot end one.

```text
execute as @a at @s if block ~ ~-1 ~ stone run tp @s ~ ~1 ~
execute if entity @e[type=item,distance=..5]
```

As in vanilla, once `as`, `at` or another step with targets has run, failures are not told. Where Orewyn differs:

- `on`, `store`, `summon` and `if score`, `data`, `items` and `predicate` are not there yet.
- `if block` and `if blocks` do not compare the data of block entities.
- One line runs at most 65536 sources through its steps (the game rule `max_command_forks`), and `if blocks` counts as 1024 of them.
- A plugin's command cannot be run.

## Functions

A function is a file of commands, `<world>/datapacks/<pack>/data/<namespace>/function/<path>.mcfunction`, in a [data pack](worlds.md#data-packs) of the default world. `function <namespace>:<path>` runs it, and `function #<namespace>:<name>` runs the functions of the tag `data/<namespace>/tags/function/<name>.json`. The functions of `#minecraft:load` run once when the instance starts, those of `#minecraft:tick` every tick. An advancement that [rewards a function](worlds.md#data-packs) runs it in the tick after, as the player who earned it, at [the level of functions](#the-operator-level-of-functions). Only the `function` folders are read for this: recipes, loot tables and the rest of a pack are not. Files are read at the start, so a change needs a restart.

A file is written as in vanilla: one command a line without `/`, `#` starts a comment, a line that ends in `\` goes on with the next. A function runs as who called it, at least at [the level of functions](#the-operator-level-of-functions) and less what [plugins deny to that player](#permissions-of-single-players), and what its commands answer is told to nobody; `say` and `tellraw` still speak. A tick function and a load function run as the server at the world spawn.

- A **macro** line starts with `$` and takes `$(name)` from the arguments: `function t:greet {who:"Ann",count:3}`. Without them the function does not run.
- `return <value>` and `return fail` end the function; `function` then answers `Function t:x returned <value>`, `fail` being 0. `return run <command>` returns what the command answers.
- `execute if function <name or #tag> run …` runs the function and goes on if it returns something other than 0.
- One call and all it calls run at most `max_command_sequence_length` commands (65536), a game rule of the world; more than 1,048,576 counts as that. All tick and load functions of one tick share one such budget.

A file that cannot be read, or has a line that no command takes, is named in the log and left out; the others load. So is a tag with a required entry that nothing has.

Where Orewyn differs ([ADR-0515](../adr/ADR-0515-functions-run-from-a-stack.md)):

- The function of an advancement runs in the tick after it is earned, not at once.
- A line cannot name a command of a plugin. Arguments that name nothing, such as an unknown item, are found when the line runs, not when the file loads.
- `function … with block`, `entity` and `storage` are not there yet, and Tab does not complete function names.
- `return run` answers the count of what `clear`, `list` and `execute if entity` or `blocks` found and the value of `time query` and `gamerule`; every other command answers 1, or 0 when it fails.
- `execute if function` nests at most 32 deep.

### The operator level of functions

`function-permission-level` (default 2, 0 to 4) is vanilla's property of that name.

- A function may hold the commands of this level and no higher ones. A function with another command is left out, and the log names it. Set 3 or 4 for a pack that uses `op`, `ban` or `stop`.
- Tick, load and reward functions, and every function that is called, run at this level or 2, whichever is higher. A caller with a higher level keeps it.

At 3 or 4, a pack can change who is an operator, ban players and stop the instance, also when a level 2 operator calls its function. Set it only for packs that you trust.

## Blocks

A block is written as in vanilla, `oak_stairs[facing=east,half=top]`, without spaces; what you leave out is the block's default. A filter of `fill` can also be a tag, `#logs`. Modes, limits and answers are vanilla's: `fill` changes at most 32768 blocks, `strict` tells no neighbour, and `destroy` breaks what was there: a block drops its loot, and a container also drops what it held.

A block can end in the data of its block entity, `{...}`, written as in vanilla. Spaces are allowed inside the brackets and quotes:

```text
setblock 0 64 0 chest{Items:[{Slot:0b,id:"minecraft:diamond",count:3}]}
setblock 1 64 0 oak_sign{front_text:{messages:["Hello there","","",""]}}
fill 0 64 2 8 64 2 barrel{CustomName:"Stock"}
fill 0 64 2 8 64 2 air replace barrel{CustomName:"Stock"}
```

The data replaces what the block held, and a block without a block entity ignores it. In a filter it names a part of the data that a block must hold.

Where Orewyn differs:

- A tag takes at most 2 MiB, and one `fill` writes at most 32 MiB of block data.
- `fill` refuses a box with a chunk that is not loaded, where vanilla loads it.

## Locate

`locate` searches as far as vanilla does: 100 placement cells for a structure, 6400 blocks for a biome and 256 blocks for a point of interest. For a structure or a biome it reads nothing of the world, so it also finds what was never generated. A player's search runs beside the tick and the answer comes when it is done; one runs at a time. The position in a player's answer is green, and a click on it puts `/tp @s x y z` into the chat field, as in vanilla ([ADR-0356](../adr/ADR-0356-rich-text-parts.md)); `y` is `~` for a structure and a point of interest.

`locate poi` finds blocks that exist: a bed, a bell, a job site, a portal and the other [points of interest](../glossary.md) of vanilla. Chunks in memory are searched as their blocks are; the others are answered from the `poi/` files of the save. A chunk that an older Orewyn saved has only its portals in those files, so its other points are found once it has been loaded and saved again.

## Place

`place` puts into the running world what world generation would, at a position or where the sender is. It refuses a position whose chunks are not loaded, and for `feature` also the chunks around it.

- `feature` places a feature of the vanilla data, such as `oak` or `end_platform`. Which of its random shapes comes out differs from call to call, as in vanilla.
- `structure` places one start of a structure in the chunk of the position, whatever the biome there. It needs a world of the `vanilla` generators.
- `jigsaw` grows pieces from a template pool, as a jigsaw block's Generate button does.
- `template` loads a structure of the vanilla data, of a data pack or one that a structure block saved, as a structure block does. `rotation` is `none`, `clockwise_90`, `180` or `counterclockwise_90`, `mirror` is `none`, `left_right` or `front_back`, `integrity` is the share of blocks placed, from 0 to 1, and `strict` leaves the blocks as saved.

What differs from vanilla ([ADR-0513](../adr/ADR-0513-the-place-command.md)):

- `structure` and `jigsaw` bring the entities of their templates and the item frames, chest minecarts and end crystals of their pieces, as new entities each time. Mobs that vanilla spawns from piece code and not from a template, such as the witch of a swamp hut, the drowned of an ocean ruin and the illagers of a mansion, are not spawned ([ADR-0546](../adr/ADR-0546-placed-pieces-bring-their-entities.md)).
- `feature` sees plains as the biome, and features of data packs are not placed.

## Force loading

`forceload add` keeps the chunk of a block column loaded and ticking with nobody near it, or all chunks of the area between two columns, at most 256 in one command. `~` counts from where you are. The chunks stay forced over a restart, and vanilla finds them in a shared save. [What ticks around them](../design/worlds.md#chunk-tickets-adr-i0415). As vanilla, but the coordinates are not completed or checked as you type.

## Time

Each world has a day cycle, 24000 ticks long. The time stands until `time` or a plugin sets it. A saved world keeps it as vanilla does: the time of day in `data/minecraft/world_clocks.dat` and the age of the world in `level.dat`, so a save carries its time between Orewyn and vanilla. The overworld and the Nether of one save share a clock; the End has its own. In the Nether, `time` answers that there is no clock, except for `time query gametime`. A paused clock or another rate in a save is kept and followed. The time that an older Orewyn kept in `orewyn-time.json` is moved to vanilla's files at the first save.

## Locator bar

The bar above the hotbar points to the other players of your world. `waypoint list` names who is on it. `waypoint modify <player> color <name>`, `color hex <RRGGBB or RGB>` and `color reset` change a player's colour, and `style set <id>` and `style reset` its shape, a waypoint style of the client's resource packs. The change is saved with the player. `/gamerule locator_bar false` turns the bar off. [Who is on it and how precisely](../design/world-rules.md#locator-bar).

As vanilla, but `modify` takes only a player who is online, and no other selector than a name or one that finds one player.

## Weather

`weather rain` makes it rain and `weather thunder` brings a thunderstorm; `weather clear` holds the sky clear. A time says for how long, in ticks or with the suffix `s` or `d`; without one, it is drawn from vanilla's ranges. The sky changes over five seconds. The weather is saved in the save's `weather.dat`, and the game rule `advance_weather` stops it from changing by itself.

## World border

`worldborder set 1000` makes the border 1000 blocks wide at once; `worldborder set 100 60s` closes it to 100 over a minute, and `add` widens or narrows it from where it is. A time is in ticks, or has the suffix `s` or `d` (days of 24000 ticks). Each dimension has its own border, saved in the save's `world_border.dat`. `center` takes a whole number as the middle of that block, and `~` for where you are. [What the border stops](../design/world-rules.md#world-border).

## Game tests

`test run acme:door` sets a test instance block on the ground three blocks south of you and runs that [test of a data pack](run.md) there. Every player hears whether it passed or failed, and the console's log has the same line. `test runclosest` runs the test instance block nearest you again, and `test resetclosest` places its structure anew; both look 15 blocks around. `test stop` stops the run without a result. `test clearall` takes away every test instance block within 250 blocks, or the radius given (at most 1024), with its barriers, structure and the entities in its box.

Not yet as in vanilla: one test runs at a time, `run` takes one test by its full name (without a namespace it means `minecraft:`), only loaded chunks are searched, and the other sub-commands of vanilla are missing.

## What operators hear

As in vanilla, when a command changes something, the other operators online see it in grey italics (those with [`orewyn:notify.commands`](#the-rights-of-operators)): `[Ann: Set the time to 6000]`. The console is named `Server` and RCON `Rcon`. A command that only asks (`list`, `seed`, `time query`, `locate`), one that fails, and chat commands are not told. A plugin's command is told when it says that it changed something ([`cmd.succeed`](sdk/events.md#commands)).

The console's log gets the same line for a command of a player or of RCON, while the game rule `log_admin_commands` of the sender's world is on: `gamerule log_admin_commands false` stops it. A command typed at the console is not logged twice.

The game rule `send_command_feedback` of the sender's world turns this off: `gamerule send_command_feedback false`. A player's own commands are then not answered either, except to say why one failed; the console and RCON are always answered, and the log keeps its lines. To keep operators uninformed of the console or of RCON only (the second also keeps RCON's commands out of the log):

```toml
broadcast-console-to-ops = false
broadcast-rcon-to-ops = false
```

## Turn commands off and change levels

A plugin with the name of a built-in command, such as `give` or `stop`, replaces it, with its other names, also on the console and RCON. The built-in command answers again when the plugin is off ([ADR-3414](../adr/ADR-3414-a-plugin-takes-any-name.md)).

### Turn a command off

`commands.disabled` turns off each command of a name, whoever provides it: Orewyn, Fallow or another plugin. A command that is off is in no command tree, completion or `help`. A player, the console, RCON, a sign, `execute` and a function cannot run it, and are told that it does not exist.

- The other names of a command go with it: `teleport` also turns off `tp`. A name such as `tp` turns off only itself.
- To turn off every command of one plugin part, [turn the part off](configure.md#plugins) instead, such as `"fallow:commands/give" = false`.
- A name that no command has gives one warning at the start.
- A [proxy](clusters.md) reads its own key, for its own commands, [`instance`](clusters.md#move-players) and [`proxy-version`](clusters.md#see-what-the-proxy-runs), on every instance that its player is on. To turn off `/instance` on a game instance, set the key there.

```toml
[commands]
disabled = ["seed"]

[commands.permissions]
"orewyn:command.seed" = 0   # everyone may use /seed
"orewyn:command.me" = 2     # only operators may use /me
"acme:warp" = 0             # a plugin's named permission
```

`commands.permissions` sets the operator level, 0 to 4, or `false` for none, that the permission of a command needs ([every command has one](#permissions-of-single-players)), or one of [the rights of operators](#the-rights-of-operators). A plugin may register [many permissions with one expression](sdk/data.md#many-permissions-from-one-expression); the key is then one of its names, or the expression for all of them. A name that no permission has gives one warning at the start. Signs and data pack functions have level 2 (`function-permission-level`), so a command that you raise to 3 no longer runs from them.

On a [proxy](clusters.md), the key sets the level of `orewyn:command.instance` and `orewyn:command.proxy-version`, against the proxy's `ops.json`. A [permission plugin](#permissions-of-single-players) on a game instance allows or denies [these two to single players](clusters.md#allow-or-deny-a-proxy-command-to-a-player).

## Permissions of single players

Every command has a named permission, also one that everyone may run:

| Command | Permission |
|---|---|
| A built-in command of Orewyn | `orewyn:command.<name>`, such as `orewyn:command.teleport` for `/teleport` and `/tp` |
| A plugin command with `permission = "acme:warp"` | That name |
| Any other plugin command | `vendor:command.<words>`, made from the words that you type, such as `fallow:command.weather.clear` for `/weather clear` |

An alias has the permission of its command. A form that everyone may run and a form for operators can have the same words, and then the same permission. The first stays open to everyone, unless `commands.permissions` gives the name a level, which then applies to both.

A permission plugin allows or denies each permission to single players or to groups that it keeps, as on Bukkit:

- A player to whom a command is allowed sees and runs it without being an operator.
- A player to whom it is denied neither sees nor runs it, operators included, also not through `/execute run` or a function that they call.
- `fallow:command.*` covers every permission that starts so, and `*` covers all. The entry that holds the most of a name counts, and a denial before an allowance that holds as much.
- Where the plugin says nothing, the operator level decides.

Standard input and RCON are not players and run everything. Signs, lecterns and what the instance starts run commands up to their own level whatever is denied: tick and load functions, the reward functions of advancements, and every function that these call. A plugin command that one of these starts keeps that for the functions and lines that its plugin runs with the command's source, also later ([ADR-3597](../adr/ADR-3597-a-plugin-s-source-keeps-its-origin.md)).

A function that a player calls keeps what is denied to that player, operators included ([ADR-3566](../adr/ADR-3566-a-function-keeps-the-denials-of-the-player-who-calls-it.md)):

- This covers `function` and `execute if function`, also through `execute`, `return run`, a tag or another function.
- A denied line fails, and the lines after it run. A denied [right of operators](#the-rights-of-operators), such as `orewyn:selector`, is denied there too.
- A command that no plugin says anything about runs up to [the level of functions](#the-operator-level-of-functions), also for a player below it. So `orewyn:command.function` gives a player who is no operator the commands in functions that are not denied to them.
- A plugin command in such a function passes the denials on to the lines that its plugin runs for the player with the command's source, also after the command has ended ([ADR-3597](../adr/ADR-3597-a-plugin-s-source-keeps-its-origin.md)). A line with a source that the plugin made itself after the command counts as the plugin's own.
- A command that makes the instance start a function, such as one that grants an advancement, goes round a denial. Deny that command too.
### The rights of operators

What an operator level gives besides commands is a permission too. A permission plugin allows or denies each, and [`commands.permissions`](#turn-commands-off-and-change-levels) changes its level:

| Permission | Level | Right |
|---|---|---|
| `orewyn:selector` | 2 | Selectors such as `@a`, in commands, their reasons and books |
| `orewyn:game-master-blocks` | 2 | In creative mode: place, break and change command, structure, jigsaw and test blocks, change light blocks, and give signs, lecterns, command blocks and spawners their data from an item |
| `orewyn:spawn-protection.bypass` | 1 | Change and use blocks inside [spawn protection](configure.md) |
| `orewyn:notify.commands` | 1 | Hear what the commands of others did |
| `orewyn:notify.warnings` | 3 | The warnings about failing saves and a nearly full disk |

- `*` and `orewyn:*` cover these too.
- `orewyn:game-master-blocks` lets a player put commands on signs and command blocks, which run at level 2. Give it as you would give operator level 2.
- The vanilla client opens the screens of command, structure, jigsaw and test blocks only from operator level 2. So the client of a player with the permission and a lower level is told level 2. This gives the player no command and no other right, and plugins read the player's own level.

## Operators, bans and the whitelist

In a cluster with a service instance, operators and bans [hold on every game instance](clusters.md#operators-and-bans). The four files have vanilla's formats, so the files of a vanilla server can be copied over. They are read at start and written by the commands. Their keys are `ops-file`, `banned-players-file`, `banned-ips-file` and `whitelist-file`; see the [config reference](../reference/config.md). `white-list = true` lets in only the players on the whitelist and operators. `whitelist on` and `off` last until the instance stops. With `enforce-whitelist = true`, turning the whitelist on, taking a player off it and `deop` kick the players who are not on it.

At `max-players` a login is refused with `The server is full`, also for an operator. An operator whose entry in the ops file has `"bypassesPlayerLimit": true` joins anyway, whatever the level of the entry; bans and the whitelist still apply. As in vanilla, no command sets the flag: edit the ops file while the instance is stopped, or set it over the [management protocol](operations.md#management-protocol). `deop` removes the entry, and the flag with it.

`op`, `ban` and `whitelist add` also take the name of a player who is away. In offline mode the name gives the ID, and any name works. In online mode the ID comes from the user cache, `usercache.json`, which holds the players seen or looked up in the last month, and else from Mojang's profile service ([ADR-0329](../adr/ADR-0329-offline-players-by-name.md)). The answer comes when the service has answered, and the instance goes on meanwhile. It can also be:

- `That player does not exist`: no account has the name.
- `Could not look up <name>: the profile service did not answer. Try again later`: nothing changed. The log says why.
- `Too many names are being looked up. Try again`: eight lookups already wait.

The management protocol asks nobody: it knows the players who are online or on a list.

## Commands of plugins

A plugin adds commands in its code with `#[orewyn::command]`; see [the plugin guide](sdk/events.md#commands). A click on a [sign](run.md) can run one, at operator level 2; what the command returns is not shown then. Two plugins that add one name stop the start. Standard input and RCON run them too, at operator level 4, and show what the command says. A command typed before `stop` still runs, and can be heard after `Stopping the server`. A command that its plugin declares with `needs_player` is refused there with `The command <name> needs a player`, and Tab does not offer it.

[`/execute`](#execute) and [functions](#functions) run plugin commands too, as the entity, at the place and in the world that they set, and `return run` reads their result ([ADR-0565](../adr/ADR-0565-plugin-commands-run-where-they-stand.md)).

A plugin with `host:commands/run` runs command lines itself and reads their results, at level 2 at most unless a command of standard input, RCON or a function with a higher level waits for them, or an operator of level 3 or 4 typed a command of the plugin in that tick ([ADR-0600](../adr/ADR-0600-a-plugin-runs-a-line-at-the-sender-s-level.md)) ([ADR-0567](../adr/ADR-0567-a-plugin-runs-a-command.md)).

- RCON answers with what the plugin says while it runs the command, up to 64 KiB. What the plugin says later, such as after a database reply, reaches the log only, unless the plugin keeps the command open for it ([an answer in a later tick](sdk/events.md#commands)).
- The plugin gets the command.
