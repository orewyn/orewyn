# Run Orewyn

This guide takes a fresh clone to a running instance that a Minecraft client can join. What you get is an **early preview**, not the stable release: a client walks around a flat world, or a vanilla overworld, with other players, breaks and places blocks, uses an inventory, chests, crafting and furnaces, chats and runs commands, and plugins run. Mobs spawn, and only a few animals act yet.

## What you need

- A Minecraft Java Edition **26.4.1** client. No other version can join.
- [rustup](https://rustup.rs).
- A [JDK 25](https://adoptium.net) or newer, once, for the vanilla data. A Java runtime alone is not enough.
- Network access for the build and the data, and to Mojang's session service while the instance runs in online mode.

## Build, fetch the data, run

```sh
git clone https://github.com/orewyn/orewyn.git
cd orewyn
cargo build --release
cargo xtask extract-data          # add --java <path> if `java` is older than 25
./target/release/orewyn
```

## Run a release

A [release](https://github.com/orewyn/orewyn/releases) has `orewyn` and `cargo-orewyn` for Linux, Windows and macOS, on x86-64 and ARM64 ([platforms](../design/technology.md#platforms)). You need no checkout and no rustup. It does not hold Mojang's data: `orewyn` makes it once.

Unpack the archive, check it against `SHA256SUMS`, and in the folder that the instance runs in:

```sh
orewyn extract-data     # add --java <path> if `java` is older than 25
orewyn
```

`extract-data` asks you to accept the [Minecraft EULA](https://aka.ms/MinecraftEULA), downloads the server jar from Mojang and writes `data/vanilla/<version>/` ([vanilla data](vanilla-data.md)). Run it again after you update to a release that says the data is old.

The programs are not signed. On macOS, remove the mark of the download: `xattr -d com.apple.quarantine orewyn`. On Windows, let only the user that runs the instance read its folder: the instance does not check that there.

## Build time

Almost all of Orewyn is one crate, so the build is mostly that crate and the link of the binary. On a 4-core cloud machine (Xeon 2.1 GHz), with the crates downloaded:

| Build | Time |
|---|---|
| `cargo build --release` from clean | about 8 minutes |
| `cargo build --release` after a change in the `orewyn` crate | about 3.5 minutes |
| `cargo build` from clean | about 4 minutes |
| `cargo build` after a change in the `orewyn` crate | about 35 seconds |

The release profile compiles in 16 codegen units and keeps an incremental cache in `target/release/incremental` (a few GB; `cargo clean` removes it) ([ADR-0549](../adr/ADR-0549-release-builds-are-parallel-and-incremental.md)). To see where a build spends its time, add `--timings`.

The first start writes `orewyn.toml` with every key at its default and a comment on each ([reference](../reference/config.md)). In a folder with a vanilla `server.properties`, the keys are comments, and the properties apply ([configure](configure.md#start-from-a-vanilla-server)). Run it from the repository root, or set `data-dir` to the `data/vanilla` folder.

Add `localhost:25565`, or the machine's address, in the client's multiplayer screen. Stop with Ctrl+C: the world saves, and connected players see "Server closed".

## Settings that matter first

The [configure guide](configure.md) covers the rest.

| Key | Default | Note |
|---|---|---|
| `online-mode` | `true` | Mojang checks each player. `false` lets anyone join under any name: use it only on a machine that nobody else can reach. |
| `motd`, `max-players`, `favicon` | | The server list entry. |
| `port`, `bind` | `25565`, `0.0.0.0` | |
| `worlds.view-distance` | `10` | Lower it on a small machine: new terrain loads faster. |

The default world is flat, in `worlds/world` ([the flat world](worlds.md#the-flat-world)). For a vanilla world install the plugin `fallow:world-gen` and write `generator = "fallow:world-gen"` in a [world table](worlds.md). To open a world that vanilla 26.4.1 saved, copy it first and point `path` at the copy. Orewyn writes to the folder that it opens.

## Memory

An instance with one overworld that `fallow:world-gen` generates uses about 125 MB before a player joins and about 160 MB at view distance 8 once the chunks are made. While chunks generate it uses more, and more with more `tick.workers`: each thread runs a copy of the generator. All but one of the spare copies are dropped after 30 seconds with nothing to generate ([measurements](../design/performance.md#what-generator-copies-keep)).

On Linux with glibc the `orewyn` binary caps glibc's arenas at one for each core and one more, unless `MALLOC_ARENA_MAX` or `GLIBC_TUNABLES` sets them ([ADR-4017](../adr/ADR-4017-one-arena-for-each-core-and-one-more.md), [measurements](../design/performance.md#allocator-arenas)).

## Plugins

A plugin is a `.wasm` package in the `plugins` folder next to `orewyn.toml`. [Getting started](sdk/getting-started.md) shows how to make one. See the [plugin guide](plugins.md).

## What works

- The server list entry, and login with compression and encryption.
- Joining a vanilla overworld that `fallow:world-gen` generates.
- Nether and End worlds (`type = "minecraft:the_nether"` or `"minecraft:the_end"`, see [worlds](worlds.md)). The End matches vanilla for the same seed; Nether features do not yet.
- Saving the world, and loading it again after a restart.
- Opening a vanilla world saved by 26.4.1. A world from 1.18 or newer is upgraded as it opens ([worlds](worlds.md#open-a-world-of-an-older-version)).
- Temporary worlds made from templates, and worlds in the Polar or Slime format.
- Walking in survival mode (the default world), with other players visible, with what they hold and wear, their arm swings and the cracks in the blocks that they mine; impossible moves and moves into blocks are set back. Position, rotation and game mode survive a restart.
- Water and lava that flow, ladders and other climbing, blocks that slow, lift or bounce a player, and gliding on an elytra.
- Bows, crossbows, tridents, snowballs, ice balls, eggs, ender pearls, thrown potions, wind charges, firework rockets, the small fireballs that a dispenser shoots from fire charges, and the large fireballs, dragon fireballs, wither skulls, breeze wind charges and shulker bullets that a plugin's mobs shoot. A blue egg hatches cold chicks and a brown egg warm ones. A snowball does 3 damage to a blaze, and an ice ball hurts whatever it hits, more the faster it flies.
- Fishing with a rod: the bobber floats, a fish bites after vanilla's wait, which rain, a covered sky and Lure change, and reeling in gives an item from vanilla's fishing table with experience. Treasure needs open water, and Luck of the Sea makes it likelier. The bobber also hooks and pulls players, mobs, items, minecarts, boats, falling blocks and primed TNT, and hangs on end crystals, armour stands (which do not move), item frames, paintings, cushions and leash knots. Of the things in the air, it hooks fireballs, wind charges and shulker bullets, and flies past arrows and small fireballs, as in vanilla.
- A bucket lets its mob out with the name and looks that it kept. A plugin such as `fallow:mobs` takes a mob into one. Shears take the block out of a sulfur cube, and the poppy off a copper golem.
- Placing armour stands, item frames, paintings and minecarts. Armour stands fall, break and swap their pieces as in vanilla.
- Name tags: a tag that an anvil renamed names a mob, which then never despawns. The name is kept over a restart, on what the mob turns into, and in the death message of a player that it kills. Survival mode uses the tag up. Armour stands take names too.
- A hit on a wind charge or a large fireball in flight sends it the way you look, and it then counts as yours.
- Boats and rafts, in a world with `physics`: place one, get in, row, and get out with the sneak key. A chest boat keeps what it holds, which hoppers reach. A named boat keeps its name when a player or dispenser places it, on its screen and on the item that it breaks into. Hits, arrows, explosions, fire, lava and cactus break a boat into its item, players, mobs and bubble columns move it, mobs that fit get in, and a lead ties it ([riding and boats](../design/riding.md), with what is not built).
- Breaking and placing blocks in creative and survival mode, with neighbour rules and light updates.
- The pick key (middle click) on a block, which selects its item, fetches it from the inventory, or in creative mode adds it, with the block entity's data when the client asks for it. A block placed from an item keeps what the item holds; only a player with [`orewyn:game-master-blocks`](commands.md#the-rights-of-operators) gives signs, lecterns, command blocks and spawners their data. On an entity it does nothing yet.
- Beds, sleeping through the night and respawn anchors, as in vanilla ([what differs](../design/world-rules.md#respawn-points)). Glowstone charges an anchor only with a plugin that does it, such as `fallow:daylight`. Phantoms come to those who do not sleep only with a plugin that spawns them, such as `fallow:mobs`.
- Food and drink, eaten from either hand. A drunk potion gives its effects and leaves a glass bottle. What a food does to [status effects](commands.md#status-effects) is a plugin's, and nothing costs food, feeds, heals or starves without a plugin that does it, such as `fallow:hunger`. `difficulty = "peaceful"`, `"easy"`, `"normal"` or `"hard"` on a world, or `/difficulty`, sets the difficulty; without it the world has that of its save, else `easy`.
- Others see a player eat, drink, draw a bow, crossbow or trident, block with a shield, empty a bundle, blow a goat horn and look through a spyglass, as in vanilla.
- Melee between players, as in vanilla: health, armour, the attack cooldown, critical hits, sweeping, shields and knockback, with Sharpness, Smite, Bane of Arthropods, Knockback, Sweeping Edge, Breach, Fire Aspect, Thorns and the protections read off the items. An attack reaches as far as vanilla's server allows, 3 blocks beyond the range of the client, so a hit on a target that moved away meanwhile counts; the range is the held item's `attack_range`, or else `entity_interaction_range` with what items add to it. A use of an entity reaches just as far, except that `attack_range` does not count for it, and the screen of a chest or hopper cart, a chest boat or a villager stays open one block farther. With the `pvp` game rule off no player hurts another: not in melee, by projectile, blast or thorns, and arrows and tridents fly past them. A hit that counts wears the weapon or tool that it was dealt with (by 1 for swords, spears, the mace and the trident, by 2 for axes, pickaxes, shovels and hoes; a sweep costs no more, a spear stab costs 1 for each player that it hurts), the armour that it lands on and the shield that blocks it, and a player who leaves and joins again has the health it left with. A player who dies drops what it carried and some experience (unless `keep_inventory` is on), everyone reads vanilla's death message (`show_death_messages`), and the client's death screen respawns it (`immediate_respawn` skips the screen) at its bed or charged respawn anchor, and without one at the spawn point of the world ([spread](../design/world-rules.md#spread-around-the-spawn-point) by `respawn_radius`, unless the config sets `spawn`), or from a Nether or an End at that of the world its portals lead back to. A totem of undying saves a player only with a plugin that runs it. Only players, explosions and the surroundings can kill.
- Damage from the surroundings, as in vanilla: falls (harder onto a stalagmite of dripstone or sulfur), fire and soul fire, lava, drowning, suffocation, cactus, falling anvils (mobs too), the void and powder snow, with the flames, air bubbles and frost. Magma blocks burn who stands on them without sneaking, lit campfires and soul campfires burn, a grown sweet berry bush scratches who moves in it and a falling stalactite, icicle or sulfur spike hurts players and mobs with its tip. Frost Walker keeps the heat of magma and campfires away, and water breathing keeps a player from drowning. A player who rejoins still has its fire, air and cold. Creative and spectator players only fall out of the world.
- End crystals: a player places one on obsidian or bedrock, and a hit by hand, by arrow or by another thing that flies sets it off. The spikes of a new End carry them ([what differs](../design/worlds.md#end-crystals)).
- TNT, primed by redstone, flint and steel, fire charges, fire and other explosions, which water and lava carry and which breaks blocks, hurts and pushes players and minecarts (`tnt_explodes`, `tnt_explosion_drop_decay`; [limits](../design/worlds.md#explosions-and-tnt)), and [TNT minecarts](../design/redstone.md#minecarts).
- Hoppers and droppers that move items as in vanilla, and dispensers that throw items, use buckets, flint and steel and glowstone, harvest full beehives with shears and glass bottles, shear sheep, snow golems, bogged and mooshrooms, cut leashes, brush armadillos, fill bottles with water, turn dirt into mud with water bottles, place powder snow, shulker boxes and armour stands, spawn the mobs of spawn eggs (stands and mobs take the name and looks that the item gives), empty buckets of fish, axolotls, tadpoles and sulfur cubes as a player's use does (the mob never despawns), prime TNT and shoot arrows, snowballs, eggs, splash and lingering potions, bottles o' enchanting, wind charges, fire charges (as small fireballs) and firework rockets, and crafters. A player throws a bottle o' enchanting too: it breaks where it lands into 3 to 11 points of experience. Brewing stands brew the recipes of data packs and plugins with blaze powder as fuel, also fed and emptied by hoppers, and a glass bottle fills at a water source or a water cauldron. A survival inventory, chests, barrels, hoppers, dispensers, shulker boxes (which keep their contents when broken), the screens of the crafting grid, the stonecutter and the smithing table, which make what data packs and plugins give them, a cartography table that copies, scales and locks maps (Orewyn draws no land on maps), an anvil, a grindstone, a loom, furnaces, campfires and the enchanting table, whose work [a plugin gives](sdk/blocks.md#station-blocks) (Orewyn holds no rules of vanilla for them), and the enchantments Efficiency, Aqua Affinity, Unbreaking (on tools), Mending, Fortune, Silk Touch, the two curses, Depth Strider, Frost Walker, Soul Speed (which does not wear the boots yet), Swift Sneak, Respiration, Power, Punch, Flame, Infinity, Multishot, Piercing, Quick Charge, Loyalty, Riptide (in water or rain), Impaling and Channeling, as do those of a fight (see melee below) and Density, Wind Burst and Lunge (a mace that falls more than 1.5 blocks onto its target smashes it, throws those around and lets the one who smashes land softly; Wind Burst needs a world with `physics`; a spear stabs everyone along the look from 2 to 4.5 blocks away, and holding it up to charge does nothing yet)) and tools.
- Filled maps. You see the colours of a map that you hold or that hangs in an item frame, with markers for the players who carry it, its frames and its banners. A map that vanilla drew shows as in vanilla, and maps are saved as vanilla's `maps/<id>.dat`. Using an empty map does nothing without a plugin that makes the new map. Orewyn draws no land: a new map stays blank until a plugin draws on it ([drawing](sdk/data.md#draw-on-maps)). You cannot yet mark a banner on a map.
- Beacons and conduits: the pyramid, the beam, the frame, the screen and the payment. [A plugin gives](sdk/blocks.md#beacons-and-conduits) the effects ([worlds](../design/worlds.md#beacons-and-conduits)).
- Structure blocks: an operator in creative mode saves, loads and measures structures on their screens or with a redstone signal ([structures](worlds.md#structures)). Structures keep the entities of their box except players.
- Jigsaw blocks: a creative player with `orewyn:game-master-blocks` sets one on its screen and generates from a template pool of the vanilla data or of a data pack of the default world, with the structures that packs hold and that structure blocks saved. [Jigsaw blocks](worlds.md#jigsaw-blocks) says what differs from vanilla.
- Test blocks and test instance blocks: an operator in creative mode edits them on their screens and runs a test from a test instance block: `minecraft:always_pass`, or a block based test (`"type": "minecraft:block_based"`) of a data pack in `<world>/datapacks/<pack>/data/<namespace>/test_instance/` of the default world ([which packs are read](worlds.md#data-packs)). A run or a reset takes away every entity but the players from the box, then places the structure (`data/<namespace>/structure/*.nbt`) with its entities, unless the block ignores them, one block up and one south, turned by the test's `rotation` and then by the block's, closes it in barriers unless the test has `sky_access`, and powers its start block. While it runs, its environment (`data/<namespace>/test_environment/*.json`, or written out in the test) sets game rules, the overworld clock, the weather and the difficulty; the values from before are set again when the run ends or is stopped. A `function` environment runs its `setup` [function](commands.md) before the structure is placed and its `teardown` function when the run ends or is stopped, and a `timeline_attributes` environment adds vanilla's timelines that it lists: `day` gives a dimension without it its behaviour, and darkens the overworld's sky twice over at night ([ADR-0679](../adr/ADR-0679-test-environments-run-functions-and-add-timelines.md)). A powered accept block passes it, a powered fail block fails it with its message, a powered log block writes its message to the log, and it times out after `max_ticks`. **Save** writes the blocks of that box and, unless the block ignores them, its entities to `<world>/generated/<namespace>/structure/`, which wins over a pack's structure; a read-only world saves nothing. **Export** saves as **Save** does and then says that exporting is disabled, as a vanilla server does ([ADR-0462](../adr/ADR-0462-export-of-a-test-structure-is-disabled.md)). An operator also runs tests with [`/test`](commands.md#game-tests).
- Composters: hoppers and droppers put items in, which compost into bone meal. Filling and emptying one by hand, eating a slice of a cake and putting a candle on one are [Fallow](https://github.com/orewyn/fallow)'s `fallow:block-uses`.
- Cauldrons: a lava cauldron burns, and rain, snow and dripstone stalactites under water or lava fill them. A click with an item, such as a bucket or a bottle, is a plugin's ([Fallow](https://github.com/orewyn/fallow) provides it).
- Pointed dripstone, icicles and sulfur spikes take their shapes, grow, fall and break, and icicles melt in the warm. Potent sulfur under water gives off its gas, and on magma or lava it is a geyser.
- Bamboo, dripleaves, chorus, huge mushrooms, lily pads, petals, leaf litter, the hanging mosses, the pale moss carpet and coral are placed, grow, die and break as in vanilla. A big dripleaf tilts under a player, a mob, an item or a minecart that stands on it, and when a projectile hits it; a redstone signal holds it level.
- Signs: a placed sign opens its editor, and a click opens it again on the side that the player stands on. A dye colours the text, a glow ink sac makes it glow and an ink sac ends that, and honeycomb waxes the sign, which then cannot be edited. The text survives a restart. A click on a face whose lines have a `run_command`, `show_dialog` or `custom` click event does what they say instead of opening the editor, as vanilla does. Commands run from the middle of the sign, as the player with operator level 2, and nothing is said. A command of a plugin runs too, as such an operator; its plugin is told the sign, and what the command returns is not shown. `show_dialog` shows a dialog of the registry or one written in the sign, and `custom` raises `orewyn:player/custom-click` for plugins. Only a sign with `allow_op_features` in its data does any of this, such as one placed by `setblock` with that key or one from a world saved before vanilla had the key; another says above the hotbar that its click actions are disabled.
- Books: players write in a book and quill and sign it with a title, which makes it a written book with their name on it. Using a written book opens it; the first time, its [selectors, scores and `nbt` parts are filled in](commands.md#written-books). On a crafting grid, a written book and books and quills make copies, each one generation further from the original; a copy of a copy cannot be copied. A book of more than 100 pages or 1024 characters on a page, or a title of more than 32 characters, is refused and drops the connection.
- Lecterns: using a book and quill or a written book on an empty one puts it there, and using a full one opens it for reading. Turning a page gives a short redstone signal, a comparator reads how far the book is read, and the button on the screen takes the book back, except in adventure mode. A broken lectern drops its book, and keeps its page over a restart.
- Jukeboxes: using a disc on an empty one puts it in, and using a full one pops the disc out; a hopper or dropper fills them too. They play the disc, give a signal of 15 while it plays and tell comparators which disc it is; a hopper takes the disc out when the song ends. A broken jukebox drops its disc.
- Trading: the instance shows the trade screen that a plugin opens, and moves the items of a click. A villager has no offers without such a plugin, such as `fallow:mobs`.
- Decorated pots, chiseled bookshelves and shelves hold what a player or a hopper puts in, keep it over a restart and drop it when broken; a decorated pot wobbles when a player uses it; powered shelves join and swap the hotbar.
- Eyeblossoms, in the ground and in flower pots, open at night and close by day on random ticks, with their sound and particle, and one that turns takes those near it along.
- Shears used on a sheep, snow golem, bogged or mooshroom take what it gives, and cut leashes; and a brush takes a scute from a grown armadillo. Milking and mushroom stew are a plugin's, such as `fallow:mobs`. A shorn sheep that eats a grass block or short grass grows its wool back.
- Campfires, creaking hearts, dried ghasts and scaffolding answer clicks, water and time as in vanilla, and cooked food drops off a campfire.
- Orewyn does nothing when a tool or an empty hand changes a block. Stripping, tilling, paths, putting out a campfire with a shovel, carving a pumpkin with shears, filling a flower pot and the jump of a punched or clicked dragon egg are `fallow:block-uses`, and waxing and scraping copper, by hand and from a dispenser, its cleaning by lightning, and posing or waking a copper golem statue are `fallow:copper`. The click on a light block and the debug stick are `fallow:operator-tools`.
- A wither skeleton skull that completes the wither builds it, set by a player or a dispenser ([what differs from vanilla](../design/redstone.md#the-wither)). Golems are built by `fallow:mobs`. A beehive or bee nest keeps its bees, which go in and out only when a plugin says ([AI](../design/ai.md#vanilla-mobs)). There is no creaking ([#811](https://github.com/orewyn/orewyn/issues/811)) yet.
- Goat horns play the call of their instrument to the players within its range, 256 blocks for vanilla's eight, and cannot be blown again until the call is over. Others hear a spyglass, and looking through it at a parrot, a ghast or the ender dragon earns their advancements. As in vanilla, a client plays the horn of a player only when it knows that player, so a small view distance limits how far a horn carries.
- Dropped items: the drop key and throwing from a screen (over a result, such as that of an anvil or a crafting grid, it takes the result, pays for it and throws it, and with control as often as the station makes the item; plugins hear the craft, then the drop, each with the count of one craft), containers spill what they held, water currents carry them and experience orbs, bundles fill by weight and empty by clicks or by use and leave what they held when they are destroyed ([ADR-0676](../adr/ADR-0676-the-instance-keeps-what-a-player-picked-in-a-bundle.md)), items merge, are picked up and despawn after 5 minutes by their `Age`, which is saved, so that one with a negative `Age` lasts longer and one at -32768 stays. Furnaces pay their experience as orbs, also when they are broken. A block broken in survival drops its vanilla loot, also when water washes it away or a water bucket pours over it, it loses its support or it is a leaf that decays, and ores and the other blocks that vanilla pays for give experience. A banner keeps its patterns, a player head its profile and a named chest or other container its name.
- The sounds and block effects of what other players do: placing and breaking, doors, chest lids, fire, lava, portals, buckets, bone meal and plants that break by themselves ([worlds](../design/worlds.md#sounds-and-block-effects)).
- Chat, vanilla [commands](commands.md) (type `op YourName` in the terminal to use `/gamemode` and F3+F4), operator levels, bans and the whitelist, and the day cycle.
- [Spectating](#spectating): a spectator views through an entity or a player, and goes to players with the spectator menu.
- A world border for each dimension, which players see and cannot cross or build beyond (`worldborder`, [commands](commands.md#world-border)). It hurts a survival or adventure player who is past its safe zone.
- Plugins: they load from the plugin folder, change what players see, and reload while the instance runs.

## Spectating

A player in spectator mode:

- Clicks an entity within 6 blocks to view through it. Items, experience orbs, displays and markers cannot be clicked.
- Follows it wherever it goes in its world. Others, spectators included, do not see them meanwhile.
- Gets their own view back with the sneak key, or when the target is gone or leaves the world, when they are teleported, or when they stop being a spectator. They stay where the target was.
- Picks a player in the spectator menu (number keys) to go there, in any world, and stays a spectator even where the world's `game-mode` is another one.

Operators use [`/spectate`](commands.md#built-in-commands) to do this for any spectator, at any distance. Plugins use [`ctx.spectate`](sdk/events.md#camera), and hear when a view begins and ends.

## Compasses

In survival and creative mode, a compass used on a lodestone binds one compass of the stack to it. It loses the target when the lodestone is gone, as soon as its holder is in that world with that chunk loaded. A recovery compass points at where its holder last died, which is kept with the player data.

## What does not work

- Mobs and players push each other apart, and too many in one place are hurt (`max_entity_cramming`, [rules](../design/world-rules.md#pushing-and-cramming)).
- Mobs despawn as in vanilla, and `/summon` adds one. A [mannequin](../design/ai.md#mannequins) from `/summon` or a vanilla world shows its skin, name, pose and description, and can be hurt. A dying slime or magma cube splits ([AI](../design/ai.md#slimes-and-magma-cubes)). New animals have vanilla's variants and colours, and herds have babies among them ([what differs](../design/ai.md#looks-of-new-mobs)). A mob wears and holds what the data of `/summon`, of its spawn egg or of a vanilla world says (`equipment`, `drop_chances` and `CanPickUpLoot`), and it is saved with it: armour protects it, its gear drops on death by vanilla's chances, and one that may pick up items takes better gear from the ground while `mob_griefing` is on ([AI](../design/ai.md#gear)). A player's spawn egg puts its mob beside the block that it is used on, or into the water or lava that the player looks at, with the name and looks that the item carries; survival takes the egg. Used on a mob of its own type, an egg makes a baby of that mob where it stands, as in vanilla: an animal's or villager's baby grows up and takes after it (a wolf or cat of a tamed one is tamed too), and a zombie's or piglin's stays a baby. An egg of another type, or used on a mob that has no babies, such as a creeper, does nothing. A spawn egg used on a monster spawner changes its mob. The spawner spawns only where a [plugin runs it](sdk/blocks.md#spawners), such as Fallow's. What mobs do, which appear by themselves and which can be hurt is a plugin's, such as `fallow:mobs`, which a world names in `mobs` ([AI](../design/ai.md#vanilla-mobs)). Without one mobs stand still and none appear by themselves. When a tamed animal dies, its owner alone reads vanilla's death message, wherever they are (not while `show_death_messages` is off). Fire, lava, water over its head, cactus, magma, campfires, powder snow, a block around its eyes, the void and long falls hurt an animal as they hurt a player, though bees and chickens take nothing from a fall; a burning one shows flames and leaves cooked meat. Splash and lingering potions, tipped arrows and [`effect`](commands.md#status-effects) give an animal their effects ([potions and effects](../design/ai.md#potions-and-effects)). A grown sweet berry bush scratches one that moves in it, but no fox or bee. A [plugin can make its own mobs](sdk/mobs.md).
- Players ride a mount only where the plugin that [provides the mobs](sdk/mob-providers.md#mounts) says how it is ridden, and cannot get on a minecart by themselves ([fallow#299](https://github.com/orewyn/fallow/issues/299)). A plugin can [seat them](sdk/data.md#riders).
- Every vanilla structure places its blocks, and the mobs of its templates, such as villagers, iron golems and the animals of a village, appear with their new chunk; they stand still unless a [plugin runs them](../design/ai.md#vanilla-mobs). The mobs that vanilla spawns from code, such as evokers, witches and elder guardians, do not appear, and there is no dragon fight.
- Block entities are sent with their data, but nothing runs a trial spawner yet, a gateway without an exit leads nowhere unless a plugin gives it one, a structure's chest, barrel or dispenser is filled from its loot table when it is first opened or broken (a treasure map points to its structure, without the biome preview of vanilla).
- A thunderstorm strikes lightning and lets monsters spawn by day ([weather](../design/world-rules.md#weather)). A strike harms players, and changes or removes mobs and things as vanilla does.
- Generating new terrain is slower than vanilla. While many players enter new terrain at once, chunks arrive late and ticks can pass 50 ms ([measurements](../design/performance.md#worlds)). Loading saved chunks costs far less. [`pregenerate`](worlds.md#generate-a-world-ahead-of-its-players) makes the terrain before players arrive.
- A save runs inside a tick, so a tick with many changed chunks to save is long ([measurements](../design/performance.md#saving)).

It runs in offline mode with one player and a software renderer. Check these by hand before you show the instance to anyone:

1. The server list shows the entry and a ping.
2. You join with a real account in online mode.
3. Lighting looks right on the surface, in caves and high above the terrain.
4. With a second player: you see each other, chat arrives, and a block that one breaks or places shows for both.
5. Stay connected for 15 minutes.
6. Restart the instance and join again: the same terrain is there.
