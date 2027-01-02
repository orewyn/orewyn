# Worlds

An instance runs one or more worlds. A world has a name, a spawn point and its players. With no `[worlds."..."]` table the instance has the default world `orewyn:world`: the [flat world](#the-flat-world) of the core (`orewyn:flat`), saved as Anvil in `worlds/world` (`vanilla:anvil`) and lit as vanilla lights it (`vanilla:lighting`). A table that you write keeps exactly the keys that you write, so an empty table is a void world.

## Configure worlds

```toml
[worlds]
default = "orewyn:lobby"   # players join this world
max = 64                 # most worlds, persistent and temporary

[worlds."orewyn:lobby"]
spawn = [0.5, 64.0, 0.5]

[worlds."orewyn:arena"]
spawn = [0.5, 100.0, 0.5]
```

- The keys of a world, all optional:

  | Key | Meaning |
  |---|---|
  | `type` | The dimension type: `minecraft:overworld` (default), `minecraft:the_nether` or `minecraft:the_end`. |
  | `seed` | An integer, or text that is hashed as vanilla does. Empty picks a random seed that storage keeps. A seed that storage holds wins over the config. |
  | `generator` | A plugin ID that provides `orewyn:world-gen/api`. Empty: a void world. |
  | `storage` | A built-in storage: `vanilla:anvil`, `linear:storage`, `slime:storage` or `polar:storage`. A plugin cannot provide one ([ADR-0476](../adr/ADR-0476-storage-is-not-a-plugin-contract.md)). Empty: nothing is written. Chunks that changed stay in memory, and unchanged ones unload where the generator can make them again ([loading chunks](../design/worlds.md#loading-chunks-adr-0092)). Needs `path`. |
  | `structures` | Whether a vanilla generator places structures, as vanilla's `generate-structures`. Default `true`. They shape the terrain and are saved as chunk data, and every vanilla structure type places its blocks. Mineshafts have their chest minecarts, whose loot a plugin rolls when they are first opened, end city ships the item frame with the elytra, and a taiga village armoury (`taiga_armorer_2`) its two armour stands. Generated chunks hold no other entities, so monuments have no elder guardians and ocean ruins no drowned. |
  | `preset` | The vanilla [world preset](#world-presets) of a generator that has it: `normal` (default), `flat`, `large_biomes`, `amplified` or `single_biome_surface`. |
  | `biome` | The biome of `orewyn:flat` and of the `flat` and `single_biome_surface` presets. Default `minecraft:plains`. |
  | `flat` | The settings of the `flat` preset, a table. `orewyn:flat` takes its `layers`. |
  | `lighting` | The built-in lighting `vanilla:lighting`. A plugin cannot provide one ([ADR-0479](../adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)). Empty: full sky light, no block light. |
  | `mobs` | A plugin ID that provides `orewyn:mobs/api`, such as `fallow:mobs` ([guide](sdk/mob-providers.md)). Mobs move only in a world with `physics`. Empty: mobs stand still, and none appear by themselves. |
  | `physics` | A plugin ID that provides `orewyn:physics/api`, normally `vanilla:physics`. It also moves the mobs that walk: they fall, float and are stopped by blocks. Empty: the instance trusts the positions that clients send, and mobs stay where they are put. |
  | `game-mode` | `survival`, `creative`, `adventure` or `spectator`, given to a player who joins or enters. Empty: the mode is kept on entry, and a new player gets the `gamemode` key. |
  | `path` | The settings that storage gets, for example the folder of an Anvil world. |
  | `spawn` | `[x, y, z]`. Missing: the generator finds the spawn point; without a generator it is `[0.5, 64.0, 0.5]`. |
  | `read-only` | `true`: the stored world is read and never written ([below](#read-only-worlds)). Default `false`. |

- A world with a `generator`, `storage`, `lighting`, `physics` or `mobs` loads chunks around its players, as far as `view-distance`, and sends them to the client in batches. A world from the config with none of them stays a void world and sends no chunks. A temporary world with no template and no generator is void too, but has empty chunks that a plugin can write in; a player there falls unless a plugin put a block under them. This works on every instance, also one whose configured worlds are all void and that has no template. The server links `orewyn:flat`, `vanilla:anvil` and `vanilla:lighting` by plugin ID; only `generator` can also name a plugin of your own. A name that no plugin provides stops the start with the name of the world and the key.
- The core generates no vanilla terrain: that is the plugin `fallow:world-gen` ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). A config that names `vanilla:overworld`, `vanilla:nether` or `vanilla:end` stops the start.
- The `[worlds]` table also has `view-distance` (10), `save-interval` (6000 ticks) and `unload-delay` (600 ticks). Chunks are generated and lit on threads beside the ticks, `generation-threads` in the `[tick]` table (as many as the cores): set fewer when the instance shares the machine or its container has a CPU quota. The full list is in the [config reference](../reference/config.md).
- A world with `physics` checks every move and sets the player back when it goes too fast or into a block ([ADR-0150](../adr/ADR-0150-movement-validation-behind-the-movement-event.md)). Chunks that are still loading stop nothing, so a player who flies ahead of world generation is not set back ([ADR-0190](../adr/ADR-0190-moves-into-unloaded-chunks-count.md)).
- When `vanilla:anvil` stores the default world, its folder also keeps each player's position, rotation and game mode in `players/data/`. A player in a world that shares this `path` is saved with vanilla's dimension name, such as `minecraft:the_nether`, so a player is in the same place when you open the folder in vanilla, and back again. Vanilla does not know the other worlds of the instance and puts a player who left in one of them in its overworld ([ADR-3761](../adr/ADR-3761-a-player-file-names-the-dimensions-of-its-save.md)). Maps and lodestone compasses name dimensions the same way, so those of a vanilla world work in Orewyn, and those that Orewyn saved work in vanilla ([ADR-3852](../adr/ADR-3852-maps-and-compasses-name-the-dimensions-of-their-save.md)).
- A world has one provider of each contract. If two plugins provide the same contract in one world, the start stops and the message names both plugins, the world and the contract.
- A world ID is `namespace:name`, and it is the dimension name that the client sees. The `minecraft` namespace is reserved.
- With no world table the instance has one world, `orewyn:world`, the flat world above. If `worlds/world` already holds a world that was made another way, such as a vanilla overworld, the start stops: install `fallow:world-gen` and name it as the `generator` of the world. For a void world write `[worlds."orewyn:world"]` with no keys; its spawn point is `[0.5, 64.0, 0.5]`.
- `default` must name a configured world. It can stay empty when only one world is configured.
- The config is refused if it lists more than `max` worlds. The join packet lists the persistent worlds as dimension names.
- Worlds from the config are persistent. A plugin with `host:worlds/manage` creates temporary worlds and unloads them; it cannot unload a persistent world or the default world. Unloading a world first moves its players to the default world.

## The flat world

`orewyn:flat` is the generator of the core: the same layers and biome in every chunk, with no features, lakes or structures ([ADR-0556](../adr/ADR-0556-the-core-has-a-flat-generator.md)). It works for every dimension type and needs no plugin.

```toml
[worlds."orewyn:world"]
generator = "orewyn:flat"
storage   = "vanilla:anvil"
path      = "worlds/world"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
mobs      = "fallow:mobs"
biome     = "minecraft:desert"      # default: minecraft:plains

[worlds."orewyn:world".flat]
layers = ["minecraft:bedrock", "3*minecraft:sandstone", "minecraft:sand"]
```

- Without `flat.layers` the world is bedrock, two dirt and grass.
- `features`, `lakes`, `structure-sets` and a `preset` other than `flat` stop the start.
- Anvil and Linear worlds keep the layers and the biome, and a stored one wins over the config.

## World presets

`preset` is vanilla's `level-type` for a world whose generator has it, such as `fallow:world-gen`. The Nether and the End have none. Each preset makes the same terrain as vanilla for the seed.

```toml
[worlds."orewyn:flat"]
generator = "fallow:world-gen"
preset    = "flat"                  # superflat
biome     = "minecraft:desert"      # default: minecraft:plains

[worlds."orewyn:flat".flat]         # vanilla's generator-settings; every key is optional
layers         = ["minecraft:bedrock", "3*minecraft:sandstone", "minecraft:sand"]
features       = true               # the trees, grass and ores of the biome; default false
lakes          = false              # lava lakes; default false
structure-sets = ["minecraft:villages"]   # default: strongholds and villages; [] for none

[worlds."orewyn:desert"]
generator = "fallow:world-gen"
preset    = "single_biome_surface"
biome     = "minecraft:desert"
```

- `flat.layers` go from the bottom of the world up, as `block` or `count*block`, at most 384 blocks together. Without the key the layers are vanilla's: bedrock, two dirt and grass. `[]` is a void world. A block is placed in its default state.
- A layer that does not block motion, such as snow, is placed with the other layers. Vanilla places it after the features.
- A block, biome or structure set that does not exist stops the start.
- A world that storage holds with another preset than `normal` keeps it: the `preset` key is then ignored, with a warning when they differ. So a superflat, large biomes, amplified or single biome world saved by vanilla goes on generating the same terrain with no `preset`. Anvil and Linear worlds keep the preset in `data/minecraft/world_gen_settings.dat`. Slime and Polar files keep none, so set `preset` for them.
- A stored `normal` leaves the config's `preset` to apply, also to the new chunks of an old normal world. So does a preset that Orewyn does not make (debug, or a generator of a data pack) or that names a block, biome or structure set that only a data pack has.
- A copy of a template takes the template's preset.

## Generate a world ahead of its players

New terrain is the largest cost of a crowd that joins. `pregenerate` makes it before anyone is there. Vanilla has no such command.

```text
pregenerate start 5000          # the square that reaches 5000 blocks from the spawn point
pregenerate start 5000 100 -200 # the same around the column x = 100, z = -200
pregenerate start border        # everything inside the world border
pregenerate status              # how far it is, how fast, and how long it still takes
pregenerate pause
pregenerate resume
pregenerate cancel
```

- It needs operator level 4, and works on the world of whoever runs it; from the console that is the default world. `execute in <dimension type> run pregenerate …`, such as `execute in the_nether`, moves it to a world of that dimension type: your own if it has that type, else a linked one, else the first by world ID. It cannot name a world. Each world has one run at a time.
- The world must be saved: a world with no `storage`, a read-only world and a copy of a template are refused.
- Chunks that storage holds already are only read. The new ones are the chunks that a player would have made: the same generator, seed and lighting.
- Players can play while it runs. Their chunks go first, and the run shares `tick.generation-threads` with them. It asks for 64 chunks at a time and frees them again, so memory does not grow with the area.
- The log says how far it is every 600 ticks, and when it is done.
- A panel starts, steers and follows runs with the [management protocol](operations.md#management-protocol) (`orewyn:pregeneration`), where it names the world.
- A run goes on after a restart. `pregenerate-file` (`pregenerate.json`) records how far it is at each periodic save (`save-interval`) and at a stop, so after a crash at most the chunks of one interval are read again.
- A run that chunks which fail to load or generate hold up is paused after a minute; the log says why.
- A border wider than 1,000,000 blocks is refused: set the border first. The largest radius is 1,000,000 blocks.

## Back up and restore

```text
backup          # back up what is saved now
backup list     # the backups that there are, the oldest first
```

`backup` needs operator level 4. A panel does the same with the `orewyn:backups` methods of the [management protocol](operations.md#management-protocol). At the end of the tick the instance notes what each changed chunk and each other file holds. It writes the chunks and then copies the worlds and the database, all beside the ticks, so the game goes on. It answers `Made the backup <name>` when the copy is done; the name is the time in UTC, such as `2026-12-25_03-00-00`. A schedule makes them by itself:

```toml
[backup]
folder   = "backups"
interval = 72000     # ticks, an hour; 0, the default, makes none
keep     = 10        # the oldest are removed
```

- A backup holds the whole `path` of each world of the config that is saved by `vanilla:anvil`, `linear:storage`, `slime:storage` or `polar:storage` and is not `read-only`. That includes entities, points of interest, what plugins stored on the world, and the player data in the default world's folder. 
- It holds the [saved worlds](#saved-worlds) that plugins created: all of `worlds.saved-folder`.
- It holds the plugin database if `[database] url` is a `sqlite:` file, with the `<schema>.db` files beside it. Each file is one consistent state, which can be a little newer than the chunks. Back up a MySQL or PostgreSQL database with its own tools. The schema of a disabled plugin is held only if the config names it in `[plugins."<id>".database]`.
- It does not hold the memory of plugins, which a restart loses too, whatever their [save hooks](sdk/reload.md) return ([ADR-0475](../adr/ADR-0475-backups-hold-only-what-a-restart-keeps.md)). A [service instance](clusters.md#back-up-the-service-instance) backs up its own storage.
- Players play on while the files are written and copied. No chunk of the copied worlds is written after the backup's start until the copy is done: changes wait in memory, and a `pregenerate` run pauses. Other files, such as the data of a player who leaves, are written as usual, but the backup holds them as they were when it began. For that the tick stands for a moment, longer the more players the world has seen.
- A `save-all`, a `server/save` or a plugin's save during a backup answers when the backup is done and everything is written, and the game goes on meanwhile. A `save-all` inside a function, a stop, or a plugin that saves one world, or unloads, copies or deletes a saved world, waits for the backup, and the game stands still for that time.
- Each backup folder looks like a full copy. A file that holds the same bytes as in the backup before takes its space only once: the two are hard links to one file. So the folder needs about the size of the worlds, plus the files that changed between backups. On a disk without hard links each backup is a full copy, and the folder needs up to `keep` times the size of the worlds. To compare, each such file is read twice.
- You can remove any backup, or copy its folder away, and the others stay whole. Do not change files in a backup, and do not run an instance on a backup folder: a write into a shared file changes it in each backup that holds it. Damage on the disk does the same, so keep a second copy on another disk.

To copy the world folders with a tool of your own instead, run `save-off` and `save-all flush` first and `save-on` afterwards, as on a vanilla server. A chunk that unloads and a player who leaves are still written in between, so such a copy is not the pinned picture that `backup` takes.

To restore, stop the instance and run:

```sh
orewyn restore <name> --config orewyn.toml
```

To bring back single worlds and keep the others as they are, name them:

```sh
orewyn restore <name> --config orewyn.toml --world orewyn:arena --world orewyn:lobby
```

- `--saved-worlds` adds the saved worlds of plugins, and `--database` the plugin database. Either also works without `--world`. With one of the three, nothing else is restored.
- Worlds that share a folder, or whose folder is inside another's, are restored together. The command names them before it changes anything.
- The player data is in the folder of the default world. A restore of that world also takes back inventories.
- A world that the backup does not hold is refused, and so is a folder that now holds a world which it did not hold at the backup. Nothing is changed then ([ADR-3752](../adr/ADR-3752-a-restore-can-name-single-worlds.md)).

Without these options, each world path, the saved-worlds folder and the database files get what the backup holds. What was there is renamed to `<path>.before-restore-<name>`, not removed; delete it once the world is as you want it. On Unix only the instance user can read a database in a backup, and a restored one. A world is found by its ID, so it may have another `path` than when the backup was made. A running instance on the same worlds is refused; a `slime` or `polar` world is one file with no lock, and nor does a database have one, so nothing can check them. A `path` that is a link is followed, but a link inside a world folder fails the backup.

## Hardcore worlds

```toml
[worlds."orewyn:world"]
storage  = "vanilla:anvil"
path     = "worlds/world"
hardcore = true
```

The difficulty of a hardcore world is `hard` and stays so. A player who dies in it respawns as a spectator, also after a restart, until an operator changes the game mode. An Anvil world that vanilla saved as hardcore is hardcore without the key, and the key writes the flag into `level.dat` unless the world is read-only. Worlds that share a `path` are hardcore together. The client shows hardcore hearts when the default world is hardcore; through a proxy it shows normal ones.

## Read-only worlds

```toml
[worlds."orewyn:lobby"]
storage   = "vanilla:anvil"
path      = "worlds/lobby"
read-only = true
```

Players and plugins change a read-only world as any other, but nothing of it is ever written to disk. The changes are gone when the instance stops.

- The world must exist. Nothing is created, so a wrong `path` stops the start. With a `generator`, chunks that the save does not hold are generated and not saved.
- Changed chunks stay in memory until the instance stops, so memory grows with what players change. Unchanged chunks unload as usual.
- The storage takes no session lock. `vanilla:anvil`, `slime:storage` and `polar:storage` open read-only; a storage that cannot stops the start.
- A world of an older version is refused, because upgrading would write it. `orewyn upgrade` refuses a read-only world too.
- A world with no stored seed gets a new random one at each start, so set `seed` if it has a generator.
- When the default world is read-only, players return with what its folder holds for them, and nothing new about them is kept.
- The time of day starts each time from what the folder holds.
- Worlds that share a `path` are all read-only or none is.
- Plugin state and the plugin database are not part of a world and are still written.

## Structures

An operator in creative mode saves, loads and measures structures with structure blocks, as in vanilla. The files are vanilla's `.nbt` structures, in the folder of the default world, so a world moves between Orewyn and vanilla with them.

- **Save** writes the box that the block shows, with its air and without structure voids, to `<world>/generated/<namespace>/structure/<path>.nbt`. A name without a namespace is `minecraft:`. A read-only world, or one that is not kept in a folder, saves nothing.
- **Load** reads that file, or else the structure of a data pack in `<world>/datapacks/<pack>/data/<namespace>/structure/`. The first press on a structure of another size only sets the size of the block; the second places it, mirrored and then turned around its corner. **Integrity** below 1 leaves out blocks, chosen by the seed (0 draws another choice each time), and **strict** places the blocks as saved: they do not hear of being placed, so floating sand stays and held water does not flow until something next to it changes. Without it, the blocks join those around them. A block that can hold water keeps the water source that it is placed into.
- **Detect** takes the size from the structure blocks in corner mode with the same name within 80 blocks along x and z, in loaded chunks. With one corner, the box lies between it and the save block.

A redstone signal that arrives presses the button of the block's mode once: a save block keeps the structure in memory until the instance stops and writes no file, a load block places it at once whatever size it shows, and a corner block drops what a save kept in memory.

A side is at most 48 blocks. With **Include entities** on, a save takes every entity whose hit box meets the box, with its riders, and a load places new copies of them, mirrored and turned with the blocks. Players are not saved. A copy of a plugin's entity keeps its components under a new number from 2147483648 up; if its plugin does not run, it is kept in the chunk until it does. A minecart of a file loses its riders ([ADR-0446](../adr/ADR-0446-structure-blocks.md)).

### Jigsaw blocks

An operator in creative mode sets a jigsaw block on its screen. **Generate** grows pieces from its pool, as vanilla does: the first piece has a jigsaw named as the block's target, in front of the block and one block lower, so under a block that faces up it takes the block's place. The slider sets how many pieces deep it grows, at most 128 blocks from the first piece. With **Keep jigsaws** off, the jigsaws of the pieces turn into their final states.

**Data packs**: a pool of `data/<namespace>/worldgen/template_pool/` of a [data pack](#data-packs) grows as a vanilla one does, and one with the name of a vanilla pool wins over it. So do processor lists in `worldgen/processor_list/` and structures in `structure/`. A structure that a structure block saved, in `<world>/generated` or by redstone only until the next restart, wins over a pack's. A change to these files counts from the next press. A structure of a pack is at most 48 blocks a side, with 256 jigsaws and 16 palettes, and a pool at most 4096 entries, counted by weight.

Unlike vanilla ([ADR-0461](../adr/ADR-0461-jigsaw-blocks-read-the-data-packs.md)): the placed features of data packs are not read, so a feature element can name a vanilla one only; a structure of an older game version is not upgraded; world generation reads no pools of data packs; a piece that follows the terrain follows the world as it is; and only chunks that are loaded are written.

**Functions**: the `function` and `tags/function` folders of the default world's data packs [run as commands](commands.md#functions).

## Data packs

The data packs of the folder of the default world, `<world>/datapacks/`, hold for the whole instance. A pack is a folder or a `.zip` file with a `pack.mcmeta` and the same contents at its root. A folder or zip without one is no pack, and the log says so.

- **Order.** The packs are read in the order of `Data.DataPacks.Enabled` of `level.dat`, where vanilla names `datapacks/<name>` `file/<name>`. A later pack wins over an earlier one, and every pack wins over the vanilla data. Tags add up unless they say `replace`. A pack of `Data.DataPacks.Disabled` is not read. A pack in neither list comes last, by name. If `level.dat` cannot be read, no pack is read.
- **`pack.mcmeta`.** `filter` and `overlays` apply as in vanilla. A filter pattern that Orewyn cannot read, such as one with a lookahead or one of more than 256 bytes, switches the whole filter of that pack off, with a warning. A pack that needs a feature flag is left out with a warning.
- **Tags.** The `tags` of every registry add up with those of vanilla and of other packs. `"replace": true` drops what lies below. Every reader gets the same tags: block behaviour, loot, advancements, commands, plugins and the clients that join, also through a [proxy](clusters.md).
- **Recipes.** A recipe of a pack is new, or wins over the one with its ID. Players see it in the recipe book when a data pack's advancement, a plugin or `recipe give` unlocks it. A plugin's recipe edit wins over a pack.
- **Loot.** The `loot_table`, `predicate` and `item_modifier` files of a pack are new, or win over the one with their ID. Broken blocks, mobs and the plugins that fill containers or run fishing roll them, and plugins see and edit them.
- **Advancements.** An `advancement` of a pack is new, or wins over the one with its name, vanilla's too. Under `minecraft:`, it also wins over a [plugin's](sdk/events.md#advancements), and so does a filter. Its rewards are vanilla's: experience, loot, recipes and a [function](commands.md#functions). Progress of a pack's own advancement stays in the player's file while the pack is away, and counts again when it is back. As in vanilla, progress on a criterion that a replacement renames or drops is lost.
- **Broken advancements.** An advancement is left out, with its name in the log, if a condition of it cannot be checked, its icon is no item or does not fit in a stack, or its title or description is more than `text` or `translate` with a colour, styles, `with` and `extra`. A vanilla advancement that it replaces does not come back, and what hangs below a missing one is left out too. An icon shows without its item components.
- **Broken loot files.** A loot file that cannot be read, or uses a condition, function or key that Orewyn does not know, is named in the log with that word and left out. Nothing is under its name: a table gives no items, a predicate is never true and an item modifier changes nothing, also in the vanilla tables that name it. See [loot](../design/loot.md#conditions) for what Orewyn knows.
- **Registry entries.** A pack can add entries to `banner_pattern`, `damage_type`, `enchantment`, `instrument`, `jukebox_song`, `painting_variant`, `trim_material`, `trim_pattern` and `worldgen/biome`, at the paths and in the form of vanilla. Clients get them after vanilla's, with their data, and tags can name them. See [added entries](#added-entries).
- **Broken files.** A tag or recipe file that cannot be read is named in the log and left out, and the rest loads. A broken recipe file does not bring back the recipe that it replaces. A tag file that names a block, item or other entry that does not exist is left out too, unless the entry says `"required": false`.
- **Kinds.** The core reads `advancement`, `recipe`, `tags`, `loot_table`, `predicate`, `item_modifier`, `function`, `structure`, `test_instance`, `test_environment`, `worldgen/template_pool`, `worldgen/processor_list` and the registries of [added entries](#added-entries). The start warns once for each pack that holds other kinds, and names them.
- **Not yet.** A few rules of Orewyn name their blocks and items themselves, such as which blocks can be climbed, and do not follow a tag of a pack.
- **Changes.** The packs are read at the start. A plugin [reads them again or switches them](sdk/data.md#switch-and-reload-packs) while the instance runs; without one, a change needs a restart.
- **Limits.** A tag, recipe, loot or advancement file of a pack is at most 1 MiB. A `pack.mcmeta` is at most 64 KiB, with 64 overlays and 64 filter entries. A pack has at most 100,000 files. The files that are read at the start, or by one reload, are at most 64 MiB in all.

### Added entries

For example, `<world>/datapacks/mine/data/mine/enchantment/zap.json` adds the enchantment `mine:zap`:

```json
{
  "description": {"translate": "enchantment.mine.zap"},
  "supported_items": "#minecraft:swords",
  "weight": 1,
  "max_level": 3,
  "min_cost": {"base": 1, "per_level_above_first": 8},
  "max_cost": {"base": 20, "per_level_above_first": 8},
  "anvil_cost": 2,
  "slots": ["mainhand"]
}
```

`give <player> diamond_sword[enchantments={"mine:zap":1}]` gives an item with it.

Plugins add entries to the same registries [from their package](sdk/data.md#add-registry-entries). A pack entry wins over a plugin entry of the same ID.

- **Checks.** A client disconnects on an entry that it cannot read, so Orewyn checks each entry and what it names. It knows the keys and variants that vanilla's own entries use, and some more. An entry with another is named in the log and left out, also when vanilla would read it.
- **Left out.** An entry that has the ID of a vanilla one, or is of another registry, such as `wolf_variant`, is named in the log and left out. So is an entry that names a left out one.
- **What works.** The client shows the entry, and items, worlds and player files store its name. An added enchantment or damage type [counts in a fight](#added-entries-in-a-fight). Of a biome, the client gets the climate, colours and ambience; its features, carvers and spawns are not run.
- **Proxies.** A game instance behind a [proxy](clusters.md) sends it the added entries.
- **Removing a pack.** A chunk with its biome does not load, and the log names the biome, so nothing overwrites it. An item keeps its enchantment in the saved form, and clients do not show it.
- **Limits.** 1024 added entries in all, and 1 MiB of one registry as sent.

#### Added entries in a fight

- **Damage types.** Damage of an added type has its exhaustion, scaling, death message and tags, such as `bypasses_armor`.
- **Enchantments.** An effect runs when it has the form and the requirements of an effect of one of vanilla's enchantments, with numbers of its own. For example, a `minecraft:damage` effect as Sharpness has it, or as Smite has it, adds damage, and a `minecraft:damage_protection` against one damage type tag takes damage off. It works in the `slots` of the enchantment.
- **Effects that do not run.** The start names each of them in the log, and the rest of the enchantment works. A component holds one effect where the core reads one, such as `damage`: a second one is named. `tick`, `equipment_drops`, `mob_experience` and `apply_mob_effect` do not run. A plugin gives them their behaviour through events.

## Links inside a world

Orewyn does not write through a symbolic link that is inside a world folder. A region file (`.mca`) or `session.lock` that is a link is not opened for writing: put the file itself there ([ADR-0529](../adr/ADR-0529-no-write-through-a-link-in-a-world.md)).

A linked folder inside a world, such as `region/` on another disk, works only when you allow its target ([ADR-0654](../adr/ADR-0654-linked-folders-of-a-world-need-approval.md)):

```toml
[worlds]
allowed-links = ["/mnt/disk/region"]
```

A world with a link to any other folder outside itself is refused: a configured world stops the start, and `orewyn upgrade` and `orewyn convert` refuse it too. The message names the link and its target. Remove a link that you did not make: a world that you downloaded can hold one. A read-only world is not checked. A backup still cannot hold a link.

## File size limits

A world from somewhere else can hold a file of any size, so Orewyn refuses a file over its limit ([ADR-0530](../adr/ADR-0530-size-limits-for-whole-files.md)):

| File | Limit |
|---|---|
| `level.dat`, player data (`.dat`), `data/*.dat`, structures | 64 MiB |
| Advancements, statistics, the old clock file, a backup manifest (JSON or TOML) | 16 MiB |
| A `slime:storage` or `polar:storage` world | 1 GiB |

A Slime or Polar world that grows over 1 GiB is not saved: the old file stays. Move such a world to a region format with [`orewyn convert`](#convert-a-world).

## Entity and point of interest files

A vanilla world keeps entities in `entities/` and points of interest (beds, workstations, bells, hives, portals) in `poi/`, beside `region/`. Armour stands, item frames, glow item frames and paintings are shown to players, and those that players place are saved in `entities/` with their chunk. Players can put items on stands and frames and take them off, and can break frames and paintings. A stand cannot be broken or fall yet, a frame or painting stays when its support goes, and plugins only learn of one when a player hits or uses it, and can then [store values on it](sdk/data.md#values-on-items-worlds-chunks-blocks-players-and-entities) ([design](../design/worlds.md#entity-and-point-of-interest-files-adr-0221)). Falling blocks run too. Mobs, dropped items, experience orbs and the entities of plugins are saved with their chunk too, and are there again after it loads or after a restart. So are the mobs, items and orbs of a vanilla world, and a mob without `PersistenceRequired` despawns as in vanilla. Animals keep their age and love. A mob of a vanilla world shows its colour, variant and name, such as a shorn red sheep or a tamed wolf, but not what it wears or holds. An entity that a command or a plugin put where no chunk is loaded makes that chunk load, or generate, so that it is saved too ([ADR-0465](../adr/ADR-0465-entities-load-the-chunk-they-are-in.md)). Arrows, tridents and thrown things are saved as vanilla saves them, in flight or stuck in a block, and those of a vanilla world fly on and can be picked up; a trident still returns only to its thrower. Firework rockets in flight and the clouds of lingering potions are saved as vanilla saves them too ([ADR-2866](../adr/ADR-2866-clouds-and-rockets-are-saved.md)). Lightning is not saved. An arrow of Orewyn that vanilla opens has lost its Punch. The block, item and text displays of a vanilla world are shown with their saved looks, and its interaction entities can be hit and used: they keep who did it last, as in vanilla, and plugins hear the click. Orewyn keeps every other entity as it is and does not run it. It brings the points of interest of a chunk up to its blocks when it saves the chunk, and keeps the claims of those that stay, so vanilla finds the same beds, job sites and portals. Nothing claims a point yet. The library that reads and writes these files is described in the [crate README](../../crates/orewyn/src/storage/README.md).

## Open a world of an older version

Set `storage = "vanilla:anvil"` and `path` to the world folder, and start the instance. A world saved by 1.18 or newer is upgraded as the vanilla server upgrades it: `level.dat` and the folder layout when the world opens, each chunk when it loads. How new terrain meets the old chunks is up to the generator of the world. A world older than 1.18 is refused; upgrade it with the vanilla server (`--forceUpgrade`) first. The world then opens with every block that vanilla kept, and no chunk has to be loaded in vanilla in between. Below y 0 it stays as stored: vanilla's deeper terrain is not made yet, and the old bedrock at the bottom stays.

To upgrade every chunk ahead of time, stop the instance and run:

```sh
orewyn upgrade --config orewyn.toml --world orewyn:world
```

The log shows the progress. A second run changes nothing.

The originals of every changed file are in `<world>/upgrade-backup/<DataVersion>/`, with the `.mcc` files of the chunks of 1 MiB or more beside their region file. Copy them back to undo the upgrade. With `keep-upgrade-backup = false` in `[worlds]`, the command removes the backup when the whole world is done. Entity files are upgraded too, each chunk when it loads or all at once with the command. POI and player data move to their new places but are not upgraded yet.

## Move players

A plugin moves a player with `host:worlds/manage`: `move-player` to the spawn point of a world, `move-player-to` to a position in it, which may be the world the player is in. The client gets `respawn` with the new dimension name, its position at the new spawn point, the spawn point, and level chunks load start, so it leaves the loading screen at once ([ADR-0032](../adr/ADR-0032-respawn-sequence-for-a-world-change.md)). A move never disconnects a player. A move raises `orewyn:world/player-left` in the old world and `orewyn:world/player-entered` in the new one.

### Move with no loading screen

`move-player-seamlessly` (`ctx.move_player_seamlessly(player, world, position)` in the SDK) moves a player as `move-player-to` does, but sends no `respawn`, so the client shows no loading screen ([ADR-3253](../adr/ADR-3253-plugins-change-worlds-with-no-loading-screen.md)). The client gets the chunks and entities of the new world in place of the old ones. It works best where both worlds look alike around the position that you give.

To a world of another dimension type, such as the Nether, the screen shows as on any move. The client keeps the dimension name of the world that it last loaded, so what names a world by it, such as a lodestone compass or the debug screen, means that name until the next `respawn`.

A world change shows in the client after the tick in which the plugin asked for it. A temporary world and its copies start at the end of the tick that created it.

## Settings of a world

A plugin with `host:worlds/read` reads, and one with `host:worlds/manage` sets, what `/time`, `/weather`, `/difficulty`, `/gamerule`, `/worldborder` and `/setworldspawn` set ([ADR-0367](../adr/ADR-0367-plugins-set-the-settings-of-a-world.md)). With the SDK:

```rust,ignore
let arena = ctx.create_world("example:match-1", "0.5 65 0.5")?;
ctx.set_world_time(arena, 6000)?;
ctx.set_game_rule(arena, "advance_time", false)?;    // noon stays
ctx.set_difficulty(arena, Difficulty::Normal)?;
ctx.set_border_size(arena, 100.0, 0)?;
ctx.set_border_size(arena, 20.0, 20 * 300)?;         // shrinks over 5 minutes
```

- Orewyn moves no sun by itself. A plugin that runs the day calls `ctx.run_world_time(world)` in each tick that it runs. The day counts on at the rate of the world's clock, players hear the time once a second and count it between, and no event is raised ([ADR-3764](../adr/ADR-3764-a-plugin-runs-the-day-at-the-rate-of-the-clock.md)). Use `set_world_time` for a jump, such as a skipped night.
- The settings are the time, weather, difficulty, game rules, spawn point, and the border's centre, width and harm (damage, safe zone and warnings).
- `ctx.weather_timers(world)` reads how long the weather lasts, such as the 2000 ticks of `/weather rain 100s`, and `ctx.set_world_weather_timers` writes it ([weather timers](#weather-timers)).
- `ctx.set_world_spawn(world, "0.5 65 0.5", Rotation::new(90.0, 0.0))` also sets the yaw and pitch of a player who appears there. The world keeps the spawn point over a restart: in `level.dat` for the overworld of a save, and in `data/orewyn/spawn.dat` of its folder for another dimension. A `spawn` in the config wins at the next start, and a Slime or Polar world keeps none ([ADR-2854](../adr/ADR-2854-the-world-spawn-point-and-its-angle-are-saved.md)).
- A change applies at the end of the tick. A read gives what the world had at the start of the tick, and fails for a world that this tick creates.
- Set a new world's settings in the event that creates it: they apply before any player sees it.
- Each change raises `orewyn:world/settings-changed` in that world, also a change by a command. `WorldEvent::setting` names what changed, and a read of the settings in the handler gives the new value, except for the day time and clock. Passing time and weather that turns by itself raise nothing.
- A temporary world that unloads loses its settings. A void world has no sky, so its weather is kept but not shown.

### Weather timers

A world keeps the five values that vanilla saves in `weather.dat`. `WeatherTimers` of `orewyn::world_settings` is the `Weather` of `orewyn::chunks::weather`:

| Field | Meaning |
|---|---|
| `clear_weather_time` | Ticks for which the sky is held clear |
| `rain_time` | Ticks until rain starts or stops; 0 means that no time is drawn yet |
| `thunder_time` | Ticks until thunder starts or stops; 0 means that no time is drawn yet |
| `raining`, `thundering` | Whether it is meant to rain and to thunder |

A plugin that runs the weather counts the timers down and writes them back. They are saved with the world, so the plugin keeps the remaining time over a restart without storage of its own:

```rust,ignore
let mut timers = ctx.weather_timers(world)?;   // also what `/weather rain 100s` set
timers.advance(&mut random);                   // one tick, as vanilla counts
ctx.set_world_weather_timers(world, timers)?;
```

Writing the timers raises `orewyn:world/settings-changed` only when the rain or the thunder starts or stops.

## Templates and copies

A template is a world that temporary worlds are made from, for example a minigame arena. It is an Anvil world folder, made in vanilla or in Orewyn, or one [Polar](#polar-worlds) or [Slime](#slime-worlds) file. Orewyn never writes to it.

```toml
[templates]
max-chunks = 4096            # the size limit of each template

[templates."example:arena"]
storage = "vanilla:anvil"
path    = "templates/arena"
preload = true               # load every chunk at start; default false: load on first use
```

A Polar template is smaller and is one file, which suits arenas. Make it from an Anvil world with [`orewyn convert`](#convert-a-world), then name the file:

```toml
[templates."example:arena"]
storage = "polar:storage"
path    = "templates/arena.polar"
```

A Polar template differs from an Anvil one in two ways. It keeps no spawn point, so give `spawn` when you create a copy; without it a copy has the spawn point of the default world. A Polar or Slime template is read into memory whole when the instance starts, also with `preload = false`.

- A template over `max-chunks` stops the start, with its size and the limit. The count is of stored chunks. A chunk that vanilla did not finish (below status `full`) is not part of the template.
- A storage that cannot open a world read-only cannot hold a template.
- Armour stands, item frames, glow item frames and paintings of an Anvil or Slime template are in its copies; a Polar file holds none. Its copies also have its mobs, items, orbs and plugin entities, each with a new UUID where another copy has the same one.

A plugin with `host:worlds/manage` creates a copy. With the SDK:

```rust,ignore
let arena = ctx.create_world_from("example:match-1", &orewyn::WorldOptions::template("example:arena"))?;
```

| Option | Meaning |
|---|---|
| `spawn` | `x y z`. Empty: the spawn point of the template, if its format keeps one, or else of the default world. |
| `template` | A template ID. Without it the world starts empty. |
| `generator` | A generator for the chunks outside the template. Without it they are empty. It is a generator linked into the instance, such as `orewyn:flat`, or a plugin generator that a configured world names. |
| `seed` | The seed for the generator, read as the config `seed` is. |

A copy starts at the end of the tick. Its changes live in memory and are gone when it unloads.

A temporary world has no `mobs` provider, and neither its options nor its template can name one. Its mobs stand still, also those that it copied from the template.

- `ctx.fetch_chunks(world, &chunks)` (permission `host:blocks/read`) reads chunks that are not loaded: the reads see them during the next tick, at `#[orewyn::fetched]`. It reads the template or storage, never generates and changes nothing ([ADR-0231](../adr/ADR-0231-plugins-fetch-unloaded-chunks.md)).
- `ctx.set_blocks(world, &blocks, updates)` (permission `host:blocks/write`) sets block states at the end of the tick. A temporary world, and any world without `storage`, loads the chunks that it writes, also where no player is, so a plugin can build in a void world or a copy before anyone goes there. Where the generator has still to finish a chunk, the write waits for it (at most 256 chunks of a world wait), so a read does not see it at once. In a world with `storage`, a write to a chunk that is not loaded is left out: use `set_stored_blocks` there. These worlds keep the written chunks in memory until they unload. It works in the tick that creates the world. `ctx.build`, `ctx.fill` and `ctx.place` write any number of blocks over several ticks, with block entities and structure files ([ADR-0216](../adr/ADR-0216-large-builds-by-plugins.md)).
- `ctx.reset_world(world)` puts the template's blocks back and raises `orewyn:world/reset`. The event's `player` field carries the world handle.
- `ctx.save_template(world, "example:arena-2", "exports/arena-2")` (permission `host:templates/write`) writes a copy as a new template in the format of the template that the copy came from: a folder for Anvil, one file for Polar and Slime, such as `exports/arena-2.polar`. The path is under `exports/` in the folder of the instance, with no `..`, and does not exist yet or is an empty folder (a Polar or Slime file must not exist). Add the template to the config to keep it after a restart. The template holds every block that the plugin wrote before this call. A write that still waits for the generator makes the call wait for it.

## Saved worlds

A plugin with `host:saved-worlds/manage` creates worlds that are there after a restart, such as one island for each player, with no edit of the config.

```rust,ignore
let island = ctx.create_saved_world("acme:island-1", &orewyn::SavedWorldOptions::default())?;
```

| Call | What it does |
|---|---|
| `create_saved_world(name, options)` | Makes a saved world and loads it. `options` has `spawn` (`x y z`; empty takes the default world's), `generator` and `seed`. With no generator it is empty. |
| `load_world(name)` | Loads a saved world. Nothing loads one by itself after a restart. |
| `copy_world(source, target)` | Copies a saved world, loaded or not. The copy is not loaded. |
| `saved_worlds()` | The names of all saved worlds. |
| `unload_world(world)` | Writes its changes, moves its players to the default world and unloads it (`host:worlds/manage`). It stays loaded if it cannot be written. |
| `delete_saved_world(name)` | Unloads it and deletes its files. This cannot be undone, and needs `host:saved-worlds/delete`. |

- A change applies at the end of the tick. One that fails then, for a full disk for example, is logged.
- A name is `namespace:name` without `/`. The config's worlds, the default world among them, and temporary worlds are not saved worlds, so these calls cannot delete them.
- Each is an Anvil folder `<saved-folder>/<namespace>/<name>` with `orewyn-world.toml` beside it. `[worlds] saved-folder` (`worlds/saved`) and `max-saved` (64; 0 turns them off) limit them. The folder is read at the start.
- As in every world with storage, a write of blocks reaches only loaded chunks: write when a player is near, or after `keep_chunk`.
- A saved world is an overworld. It keeps the [values plugins store](sdk/data.md#values-on-items-worlds-chunks-and-blocks) on it, its chunks and its blocks, and a copy takes them along. Its time, weather, game rules and border are not kept.
- A world whose generator is gone does not load ([ADR-0384](../adr/ADR-0384-saved-worlds-record-themselves.md)).

## Save and export a world from a plugin

A plugin with the permission `host:storage/write` can write worlds. With the SDK:

```rust,ignore
let lobby = ctx.world("orewyn:lobby")?;
let gold = ctx.block_state("minecraft:gold_block")?;
ctx.set_stored_blocks(lobby, &[([4000, 64, 0], gold)], false)?; // the chunk need not be loaded
ctx.save_world(lobby)?; // now, not at the next `worlds.save-interval`
ctx.export_world(lobby, ExportFormat::Schem, "exports/spawn.schem", Some(([0, 60, 0], [31, 90, 31])))?;
```

- `save_world` and `set_stored_blocks` need a persistent world with `storage` that is not `read-only`. A block in a chunk that storage does not hold is left out. A plugin reaches at most 64 chunks with stored writes in one tick, within the 32768 blocks of `set_blocks`.
- `export_world` writes any world, temporary and read-only ones too. The export holds the blocks that you set before you asked for it, also those that waited for storage or the generator. The path is under `exports/` in the folder of the instance, has no `..`, and holds nothing yet ([ADR-0613](../adr/ADR-0613-plugins-write-files-only-under-exports.md)).

| Format | Written as | Without a region |
|---|---|---|
| `Anvil` | a world folder | the whole world |
| `Polar` | one file | the whole world |
| `Slime` | one file | the whole world |
| `Schem` | one `.schem` file of exactly the region, at most 4194304 blocks | refused |

A `Schem` file also holds the entities that are saved with their chunks and are in a block of the region, with their riders; a hanging one is in the block that it occupies. With a region, the world formats write the chunks that it touches. An export runs beside the tick and a plugin runs one at a time. `ctx.export_status(path)` is `false` while it runs, `true` when it is written, and an error with the reason when it failed. Chunks that the generator has not finished are left out of a Polar file. An Anvil or Slime export holds the entities that are saved with their chunks; a Polar file holds none.

## Plugins and worlds

Every plugin that is on gets all worlds. No config key limits a plugin to some of them ([plugins](plugins.md#worlds)).

## Add a Nether world

A world with `type = "minecraft:the_nether"` is 256 blocks high from y 0, has no sky light, and the client shows it as the Nether. Its generator must support the type: `fallow:world-gen` and `orewyn:flat` do.

```toml
[worlds]
default = "orewyn:world"

[worlds."orewyn:world"]
generator = "fallow:world-gen"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"

[worlds."orewyn:world_nether"]
type      = "minecraft:the_nether"
generator = "fallow:world-gen"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"        # the same save: the Nether is in dimensions/minecraft/the_nether
seed      = "orewyn"
```

Worlds with different types can share one `path`, as in a vanilla save. Two worlds with the same `path` and the same type stop the start. Portals link the worlds that share a `path`: see [Portals](#portals). A plugin can also move a player between any worlds with `host:worlds/manage`.

## Add an End world

A world with `type = "minecraft:the_end"` is 256 blocks high from y 0 and the client shows it as the End. With `fallow:world-gen` it is the vanilla End for the seed. There is no dragon fight yet, so there is no exit portal.

```toml
[worlds."orewyn:world_the_end"]
type      = "minecraft:the_end"
generator = "fallow:world-gen"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"        # the same save: the End is in dimensions/minecraft/the_end
spawn     = [0.5, 128.0, 0.5]
```

## Portals

Portals work between the worlds that have the same `storage` and `path`, one for each type, as the dimensions of a vanilla save do. There is nothing else to configure for that. To link worlds in different folders, or with no storage, name them on the overworld:

```toml
[worlds."orewyn:world"]
nether = "orewyn:hell"   # a world with type = "minecraft:the_nether"
end    = "orewyn:void"   # a world with type = "minecraft:the_end"
```

A plugin runs the travel ([portal travel](sdk/events.md#portal-travel)): Orewyn tells it where each portal would lead. [Fallow](https://github.com/orewyn/fallow)'s `fallow:portals` does it as vanilla does.

The chunks around where a player comes out stay loaded for 15 seconds, also if the player leaves at once, as in vanilla.

A named world wins over the shared folder, and its portals lead back to the overworld that names it. Only an overworld can have these keys, and two overworlds cannot name the same world. A world without a linked world has portals that lead nowhere.

- A Nether portal links the overworld and the Nether. A fire in an obsidian frame lights it. Orewyn has no flint and steel yet, so for now a plugin sets the fire block.
- An end portal links the overworld and the End: put eyes of ender in all twelve frames. To get back from the End, an end portal there is needed, which only a plugin can place until the dragon fight exists.

## End gateways

A player, an entity or a thrown ender pearl that enters an end gateway with an exit comes out there, in the same world. A command makes one:

```
setblock 0 64 0 end_gateway{exit_portal:[100,70,100],ExactTeleport:1b}
```

With `ExactTeleport` the player comes out at that block. Without it, the player comes out on the highest block within 5 blocks of it. A gateway without `exit_portal` leads nowhere, unless a [plugin gives it an exit](sdk/events.md#end-gateways) ([how gateways work](../design/worlds.md#end-gateways-adr-0677)).

## Keeping chunks loaded

[`/forceload`](commands.md#force-loading) keeps chunks loaded and ticking without a player, for farms and chunk loaders. Each dimension of a save keeps them in its `chunk_tickets.dat`, which vanilla reads too. A world without storage keeps them until the instance stops.

A plugin with `host:worlds/manage` keeps a chunk the same way with `ctx.keep_chunk(world, [x, z])`, in chunk coordinates, and lets it go with `ctx.release_chunk`. A plugin holds at most 256 chunks. They are not saved, and go when the plugin is disabled or removed or the world unloads ([events of worlds and chunks](sdk/events.md#worlds-and-chunks)).

With `ctx.add_forced_chunk` and `ctx.remove_forced_chunk` a plugin changes the list of `/forceload` itself. These chunks have no limit, are saved, and stay when the plugin is removed. `ctx.forced_chunks(world)` reads the list.

## World border

Each dimension of a save has its own border, in its `world_border.dat`, set with [`worldborder`](commands.md#world-border). A world without storage keeps its border until the instance stops.

What plugins [store on a world](sdk/data.md#values-on-items-worlds-chunks-blocks-players-and-entities) is in each dimension's `data/orewyn/plugin_data.dat`; keep it when you move or copy a world.

## A generator that is a plugin

`generator` can also name a plugin that provides `orewyn:world-gen/api`. Copy its package into the plugin folder, and set `generator` to its plugin ID and a `spawn` on the world. A world that names a generator that no plugin provides stops the start. To write one, see the [generators guide](sdk/generators.md); `test/plugins/flat` is the smallest.

## Slime worlds

`slime:storage` keeps a whole world in one file, for minigame maps from Paper servers. `path` is the file; a file that does not exist is created at the first save.

```toml
[worlds."orewyn:arena"]
storage  = "slime:storage"
lighting = "vanilla:lighting"
path     = "maps/arena.slime"
spawn    = [0.5, 64.0, 0.5]
```

- Orewyn reads Slime versions 9 to 13 and writes 13. Worlds from before 1.18 are refused. A world of an older Minecraft version than Orewyn's (26.4.1), back to 1.18, is upgraded as it is read. This includes maps of SlimeWorldManager and AdvancedSlimePaper from 1.18 to 1.21 and of builds for 26.3 ([ADR-0682](../adr/ADR-0682-slime-versions-9-to-11.md)). A version 9 map does not record its exact release: one from 1.19 is upgraded as 1.18.2, except one from 1.19.1. The next save writes version 13, which the old server cannot read, so keep the original.
- The file does not keep the seed or spawn point, so set `spawn`.
- The whole world is in memory and the file is written whole, once for each save interval and at the stop: use it for small maps.
- Files are checked in both directions against the library of AdvancedSlimePaper ([ADR-0309](../adr/ADR-0309-the-slime-format-checked-against-the-tool.md)). That tool saves points of interest and scheduled ticks only of a world whose `savePOI`, `saveBlockTicks` and `saveFluidTicks` properties are true, so a map from it may have none; Orewyn always writes them.
- Convert with `orewyn convert --from vanilla:anvil world --to slime:storage arena.slime`, or the other way round. Entities, block entities, POI and scheduled ticks come along.

## Polar worlds

`polar:storage` keeps a whole world in one [Polar](https://github.com/hollow-cube/polar) file. It suits small worlds such as lobbies and arenas: the world is in memory while it runs, and the file is written whole, once for each save interval and at the stop.

```toml
[worlds."orewyn:lobby"]
storage = "polar:storage"
path    = "worlds/lobby.polar"
spawn   = [0.5, 64.0, 0.5]
```

- A file that does not exist is an empty world. The first save creates it.
- A Polar file has no seed and no spawn point. Set `spawn`, or name a generator that finds one.
- A chunk that the file does not hold comes from the `generator`, as with Anvil.
- Files of Polar versions 1 to 8 are read. Data written by an older Minecraft, back to 1.18, is upgraded as it is read. Files of Polar 1.0.x, from May 2023, numbered their version another way and are refused as version 256, as Polar itself now refuses them.
- The dimension type must have the same height as the file.
- Entities and scheduled ticks have no place in the format. User data of the world and of each chunk is kept.
- A Polar file can be a template.

## Linear worlds

`linear:storage` keeps the terrain of a world in [Linear](https://github.com/xymb-endcrystalme/LinearRegionFileFormatTools) region files. Use it for large survival worlds: in one world of 50020 generated chunks the region files were 24 MB, against 215 MB as Anvil. The rest of the folder (`level.dat`, entities, points of interest, players) is as with `vanilla:anvil`, and upgrades work the same way.

```toml
[worlds."orewyn:world"]
storage = "linear:storage"
path    = "worlds/world"
```

- To move an Anvil world, convert it into a new folder; `orewyn` refuses to open a folder whose region files are of the other format.

  ```sh
  orewyn convert --from vanilla:anvil world --to linear:storage world-linear
  ```

  Convert each dimension with `--dimension`. The converter copies chunks with their entities and points of interest; copy the `players` and `data` folders yourself.
- A save rewrites each region file that has a changed chunk, a few megabytes for a full region. Disks with little write endurance and very frequent `save-interval`s suit Anvil better.
- The chunks of one region are at most 512 MiB together before compression. A file over that is refused, and so is a save that would pass it.
- Orewyn reads both layouts of the format and writes the grid layout (`linearv2` tools). Tools that only read version 1 cannot open its files.
- Vanilla and most map tools cannot read Linear. Convert back with `--to vanilla:anvil`.

## Convert a world

`orewyn convert` copies the chunks of one world from one storage provider to another. Stop the cluster first, or the copy misses what it saves later.

```sh
orewyn convert --from vanilla:anvil world --to vanilla:anvil world-copy
```

`--from` and `--to` each take a storage ID and the `path` of the world. `--dimension` picks the dimension type (default `minecraft:overworld`), and `--config` names the config file that says where the extracted data is. The command reports the chunks that it wrote and anything the target format cannot hold. If it stops, also because it was killed, run it again: chunks that the target has already are skipped. To or from Linear, the result then holds the same files and chunks as a run that never stopped.

To and from Polar:

```sh
orewyn convert --from vanilla:anvil world --to polar:storage lobby.polar
orewyn convert --from polar:storage lobby.polar --to vanilla:anvil world
```

A conversion into a whole-world format that stops starts again from the first chunk. Entities, which Anvil keeps in separate files that Orewyn does not read yet, and the seed and spawn point do not go into a Polar file.
