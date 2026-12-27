# Run orewyn

This guide takes a fresh clone to a running instance that a Minecraft client can join. What you get is an **early preview**, not the stable release: a client walks around a flat world, or a vanilla overworld, with other players, breaks and places blocks, uses an inventory, chests, crafting and furnaces, chats and runs commands, and plugins run. Mobs spawn, and only a few animals act yet.

## What you need

- A Minecraft Java Edition **26.4.1** client. No other version can join.
- [rustup](https://rustup.rs).
- [Java 25](https://adoptium.net) or newer, once, for the vanilla data.
- Network access for the build and the data, and to Mojang's session service while the instance runs in online mode.

## Build, fetch the data, run

```sh
git clone https://github.com/orewyn/orewyn.git
cd orewyn
cargo build --release
cargo xtask extract-data          # add --java <path> if `java` is older than 25
./target/release/orewyn
```

## Build time

Almost all of orewyn is one crate, so the build is mostly that crate and the link of the binary. On a 4-core cloud machine (Xeon 2.1 GHz), with the crates downloaded:

| Build | Time |
|---|---|
| `cargo build --release` from clean | about 8 minutes |
| `cargo build --release` after a change in the `orewyn` crate | about 3.5 minutes |
| `cargo build` from clean | about 4 minutes |
| `cargo build` after a change in the `orewyn` crate | about 35 seconds |

The release profile compiles in 16 codegen units and keeps an incremental cache in `target/release/incremental` (a few GB; `cargo clean` removes it) ([ADR-0549](../adr/ADR-0549-release-builds-are-parallel-and-incremental.md)). To see where a build spends its time, add `--timings`.

The first start writes `orewyn.toml` with every key at its default and a comment on each ([reference](../reference/config.md)). Run it from the repository root, or set `data-dir` to the `data/vanilla` folder.

Add `localhost:25565`, or the machine's address, in the client's multiplayer screen. Stop with Ctrl+C: the world saves, and connected players see "Server closed".

## Settings that matter first

The [configure guide](configure.md) covers the rest.

| Key | Default | Note |
|---|---|---|
| `online-mode` | `true` | Mojang checks each player. `false` lets anyone join under any name: use it only on a machine that nobody else can reach. |
| `motd`, `max-players`, `favicon` | | The server list entry. |
| `port`, `bind` | `25565`, `0.0.0.0` | |
| `worlds.view-distance` | `10` | Lower it on a small machine: new terrain loads faster. |

The default world is flat, in `worlds/world` ([the flat world](worlds.md#the-flat-world)). For a vanilla world install the plugin `fallow:world-gen` and write `generator = "fallow:world-gen"` in a [world table](worlds.md). To open a world that vanilla 26.4.1 saved, copy it first and point `path` at the copy. orewyn writes to the folder that it opens.

## Memory

An instance with one vanilla overworld uses about 30 MB before a player joins, and about 90 MB with a few players at view distance 8. Most of the difference is not the chunks (30 KB each) but memory that chunk generation frees and the system allocator keeps. On Linux with glibc, start the instance with

```sh
MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072 ./target/release/orewyn
```

to give that memory back: about half the resident size, for about a tenth more CPU while new terrain generates ([measurements](../design/performance.md#memory)).

## Plugins

A plugin is a `.wasm` package in the `plugins` folder next to `orewyn.toml`. Make one with [`cargo orewyn new`](sdk/getting-started.md). See the [plugin guide](plugins.md).

## What works

- The server list entry, and login with compression and encryption.
- Joining a vanilla overworld that `fallow:world-gen` generates.
- Nether and End worlds (`type = "minecraft:the_nether"` or `"minecraft:the_end"`, see [worlds](worlds.md)). The End matches vanilla for the same seed; Nether features do not yet.
- Saving the world, and loading it again after a restart.
- Opening a vanilla world saved by 26.4.1. A world from 1.18 or newer is upgraded as it opens ([worlds](worlds.md#open-a-world-of-an-older-version)).
- Temporary worlds made from templates, and worlds in the Polar or Slime format.
- Walking in survival mode (the default world), with other players visible, with what they hold and wear, their arm swings and the cracks in the blocks that they mine; impossible moves and moves into blocks are set back. Position, rotation and game mode survive a restart.
- Water and lava that flow, ladders and other climbing, blocks that slow, lift or bounce a player, and gliding on an elytra.
- Bows, crossbows, tridents, snowballs, eggs, ender pearls, thrown potions, wind charges, firework rockets and the small fireballs that a dispenser shoots from fire charges. A blue egg hatches cold chicks and a brown egg warm ones.
- Fishing with a rod: the bobber floats, a fish bites after vanilla's wait, which rain, a covered sky and Lure change, and reeling in gives an item from vanilla's fishing table with experience. Treasure needs open water, and Luck of the Sea makes it likelier. The bobber also hooks and pulls players, mobs and items.
- A water bucket takes a cod, salmon, pufferfish, tropical fish, axolotl or tadpole up, and the bucket keeps its name and looks for when it is let out again. A sulfur cube cannot be taken up yet.
- Placing armour stands, item frames, paintings and minecarts.
- Name tags: a tag that an anvil renamed names a mob, which then never despawns. The name is kept over a restart, on what the mob turns into, and in the death message of a player that it kills. Survival mode uses the tag up. Armour stands that are placed take no name yet.
- Boats and rafts, in a world with `physics`: place one, get in, row, and get out with the sneak key. A chest boat keeps what it holds, which hoppers reach. Hits, arrows, explosions, fire, lava and cactus break a boat into its item, players, mobs and bubble columns move it, mobs that fit get in, and a lead ties it ([riding and boats](../design/riding.md), with what is not built).
- Breaking and placing blocks in creative and survival mode, with neighbour rules and light updates.
- The pick key (middle click) on a block, which selects its item, fetches it from the inventory, or in creative mode adds it, with the block entity's data when the client asks for it. A block placed from an item keeps what the item holds; only an operator gives signs, lecterns, command blocks and spawners their data. On an entity it does nothing yet.
- Beds, sleeping through the night, respawn anchors and the phantoms that come to those who do not sleep, as in vanilla ([what differs](../design/world-rules.md#phantoms)).
- Hunger as in vanilla: sprinting, swimming, jumping, fighting and mining cost food, a fed player heals, a starving one is hurt, and food and drink are eaten from either hand. A drunk potion gives its effects and leaves a glass bottle. They give and remove their [status effects](commands.md#status-effects) as in vanilla. `difficulty = "peaceful"`, `"easy"`, `"normal"` or `"hard"` on a world, or `/difficulty`, sets how far starving goes and what peaceful gives back; without it the world has the difficulty of its save, else `easy`. The game rule `natural_health_regeneration` turns healing off.
- Melee between players, as in vanilla: health, armour, the attack cooldown, critical hits, sweeping, shields and knockback, with Sharpness, Smite, Bane of Arthropods, Knockback, Sweeping Edge, Breach, Fire Aspect, Thorns and the protections read off the items. With the `pvp` game rule off no player hurts another: not in melee, by projectile, blast or thorns, and arrows and tridents fly past them. A hit that counts wears the weapon or tool that it was dealt with (by 1 for swords, spears, the mace and the trident, by 2 for axes, pickaxes, shovels and hoes; a sweep costs no more, a spear stab costs 1 for each player that it hurts), the armour that it lands on and the shield that blocks it, and a player who leaves and joins again has the health it left with. A player who dies drops what it carried and some experience (unless `keep_inventory` is on), everyone reads vanilla's death message (`show_death_messages`), and the client's death screen respawns it (`immediate_respawn` skips the screen) at its bed or charged respawn anchor, and without one at the spawn point of the world ([spread](../design/world-rules.md#spread-around-the-spawn-point) by `respawn_radius`, unless the config sets `spawn`), or from a Nether or an End at that of the world its portals lead back to. A player who holds a totem of undying in either hand does not die of a blow: the totem is used up, and the player keeps 1 health, loses its status effects and gets Regeneration II, Absorption II and Fire Resistance; the void still kills. Only players, explosions and the surroundings can kill.
- Damage from the surroundings, as in vanilla: falls (harder onto a stalagmite of dripstone or sulfur), fire and soul fire, lava, drowning, suffocation, cactus, falling anvils, the void and powder snow, with the flames, air bubbles and frost. Magma blocks burn who stands on them without sneaking, lit campfires and soul campfires burn, a grown sweet berry bush scratches who moves in it and a falling stalactite hurts with its tip. Frost Walker keeps the heat of magma and campfires away, and water breathing keeps a player from drowning. A player who rejoins still has its fire, air and cold. Creative and spectator players only fall out of the world.
- End crystals: a player places one on obsidian or bedrock, and a hit by hand, by arrow or by another thing that flies sets it off. The spikes of a new End carry them ([what differs](../design/worlds.md#end-crystals)).
- TNT, primed by redstone, flint and steel, fire charges, fire and other explosions, which breaks blocks, hurts and pushes players and minecarts (`tnt_explodes`, `tnt_explosion_drop_decay`; [limits](../design/worlds.md#explosions-and-tnt)), and [TNT minecarts](../design/redstone.md#minecarts).
- Hoppers and droppers that move items as in vanilla, and dispensers that throw items, use buckets, flint and steel, bone meal, honeycomb and glowstone, harvest full beehives with shears and glass bottles, shear sheep, snow golems, bogged and mooshrooms, cut leashes, brush armadillos, fill bottles with water, turn dirt into mud with water bottles, place powder snow, shulker boxes and armour stands, spawn the mobs of spawn eggs (stands and mobs take the name and looks that the item gives), empty buckets of fish, axolotls, tadpoles and sulfur cubes as a player's use does (the mob never despawns), prime TNT and shoot arrows, snowballs, eggs, splash and lingering potions, bottles o' enchanting, wind charges, fire charges (as small fireballs) and firework rockets, and crafters. A player throws a bottle o' enchanting too: it breaks where it lands into 3 to 11 points of experience. Brewing stands brew every vanilla recipe with blaze powder as fuel, also fed and emptied by hoppers, and a glass bottle fills at a water source or a water cauldron. A survival inventory, chests, barrels, hoppers, dispensers, shulker boxes (which keep their contents when broken), crafting (also dyeing and other special recipes), stonecutter, smithing table (netherite upgrades and armour trims), a cartography table that copies, scales and locks maps (maps are not drawn yet), an anvil that repairs, combines, enchants and renames for vanilla's level costs and chips as it is used, a grindstone that strips every enchantment but the curses for experience and makes two worn items of one kind into one, a loom that puts up to six patterns on a banner, furnaces, campfires, the enchanting table (its offers and results are vanilla's for the player's seed; Efficiency, Aqua Affinity, Unbreaking (on tools), Mending, Fortune, Silk Touch, the two curses, Depth Strider, Frost Walker, Soul Speed (which does not wear the boots yet), Swift Sneak, Respiration, Power, Punch, Flame, Infinity, Multishot, Piercing, Quick Charge, Loyalty, Riptide (in water or rain), Impaling and Channeling work, as do those of a fight (see melee below) and Density, Wind Burst and Lunge (a mace that falls more than 1.5 blocks onto its target smashes it, throws those around and lets the one who smashes land softly; Wind Burst needs a world with `physics`; a spear stabs everyone along the look from 2 to 4.5 blocks away, and holding it up to charge does nothing yet)) and tools.
- Beacons and conduits, as in vanilla: a beacon on a pyramid of one to four layers, with a clear view of the sky, gives the powers that a player pays for on its screen to everyone in range, and a conduit in water with a frame of 16 or more prismarine or sea lantern blocks gives Conduit Power to players in water or rain. A conduit does not attack mobs yet ([#781](https://github.com/orewyn/orewyn/issues/781)) ([worlds](../design/worlds.md#beacons-and-conduits)).
- Structure blocks: an operator in creative mode saves, loads and measures structures on their screens or with a redstone signal ([structures](worlds.md#structures)). Structures keep the entities of their box except players and firework rockets.
- Jigsaw blocks: an operator in creative mode sets one on its screen and generates from a template pool of the vanilla data or of a data pack of the default world, with the structures that packs hold and that structure blocks saved. [Jigsaw blocks](worlds.md#jigsaw-blocks) says what differs from vanilla.
- Test blocks and test instance blocks: an operator in creative mode edits them on their screens and runs a test from a test instance block: `minecraft:always_pass`, or a block based test (`"type": "minecraft:block_based"`) of a data pack in `<world>/datapacks/<pack>/data/<namespace>/test_instance/` of the default world. A pack is a folder or a `.zip` file with the same contents at its root. A run or a reset takes away every entity but the players from the box, then places the structure (`data/<namespace>/structure/*.nbt`) with its entities, unless the block ignores them, one block up and one south, turned by the test's `rotation` and then by the block's, closes it in barriers unless the test has `sky_access`, and powers its start block. While it runs, its environment (`data/<namespace>/test_environment/*.json`, or written out in the test) sets game rules, the overworld clock, the weather and the difficulty; the values from before are set again when the run ends or is stopped. A powered accept block passes it, a powered fail block fails it with its message, a powered log block writes its message to the log, and it times out after `max_ticks`. **Save** writes the blocks of that box and, unless the block ignores them, its entities to `<world>/generated/<namespace>/structure/`, which wins over a pack's structure; a read-only world saves nothing. **Export** saves as **Save** does and then says that exporting is disabled, as a vanilla server does ([ADR-0462](../adr/ADR-0462-export-of-a-test-structure-is-disabled.md)). Not yet as in vanilla: the `function` and `timelines` environments set nothing. An operator also runs tests with [`/test`](commands.md#game-tests).
- Composters and cakes: items compost into bone meal, also from hoppers and droppers; a hungry player eats a slice of a cake, and a candle stands on a whole one.
- Cauldrons: buckets and bottles fill and empty them, and water washes the dye off leather armour, the top pattern off a banner and the colour off a shulker box. A lava cauldron burns. Dripstone stalactites under water or lava fill them; rain does not yet.
- Pointed dripstone, icicles and sulfur spikes take their shapes, grow, fall and break, and icicles melt in the warm. Potent sulfur under water gives off its gas, and on magma or lava it is a geyser.
- Bamboo, dripleaves, chorus, huge mushrooms, lily pads, petals, leaf litter, the hanging mosses, the pale moss carpet and coral are placed, grow, die and break as in vanilla. A big dripleaf tilts under a player, a mob, an item or a minecart that stands on it, and when a projectile hits it; a redstone signal holds it level.
- Signs: a placed sign opens its editor, and a click opens it again on the side that the player stands on. A dye colours the text, a glow ink sac makes it glow and an ink sac ends that, and honeycomb waxes the sign, which then cannot be edited. The text survives a restart. A click on a face whose lines have a `run_command`, `show_dialog` or `custom` click event does what they say instead of opening the editor, as vanilla does. Commands run from the middle of the sign, as the player with operator level 2, and nothing is said. A command of a plugin runs too, as such an operator; its plugin is told the sign, and what the command returns is not shown. `show_dialog` shows a dialog of the registry or one written in the sign, and `custom` raises `orewyn:player/custom-click` for plugins. Only a sign with `allow_op_features` in its data does any of this, such as one placed by `setblock` with that key or one from a world saved before vanilla had the key; another says above the hotbar that its click actions are disabled.
- Lecterns: using a book and quill or a written book on an empty one puts it there, and using a full one opens it for reading. Turning a page gives a short redstone signal, a comparator reads how far the book is read, and the button on the screen takes the book back, except in adventure mode. A broken lectern drops its book, and keeps its page over a restart.
- Jukeboxes: using a disc on an empty one puts it in, and using a full one pops the disc out; a hopper or dropper fills them too. They play the disc, give a signal of 15 while it plays and tell comparators which disc it is; a hopper takes the disc out when the song ends. A broken jukebox drops its disc.
- Trading: a click on a villager with a job opens its screen with vanilla's offers for its level, which lock when used up; it gains experience and levels, and a save keeps it all, also the offers of a vanilla world ([what differs](../design/ai.md#villager-trade)). A villager gets its job from its data only, such as `/summon villager ~ ~ ~ {VillagerData:{profession:"minecraft:farmer"}}` or a vanilla world.
- Flower pots, decorated pots, chiseled bookshelves and shelves hold what a player or a hopper puts in, keep it over a restart and drop it when broken; powered shelves join and swap the hotbar.
- Eyeblossoms, in the ground and in flower pots, open at night and close by day on random ticks, with their sound and particle, and one that turns takes those near it along.
- Shears used on a sheep, snow golem, bogged or mooshroom take what it gives, and cut leashes; a brush takes a scute from a grown armadillo; a bucket milks a cow, goat or mooshroom; and a bowl takes mushroom stew from a mooshroom. A shorn sheep that eats a grass block or short grass grows its wool back.
- Campfires, beehives, copper golem statues, creaking hearts, dried ghasts, the dragon egg and scaffolding answer clicks, water and time as in vanilla, and cooked food drops off a campfire. An axe strips logs and wood and scrapes a stage of weathering or the wax off copper, honeycomb waxes copper, a hoe tills dirt into farmland (coarse and rooted dirt into dirt, rooted dirt dropping hanging roots) and a shovel makes dirt paths. A carved pumpkin or wither skeleton skull that completes a golem or the wither builds it, set by a player or a dispenser ([what differs from vanilla](../design/redstone.md#golems-and-the-wither)). A beehive or bee nest keeps up to three [bees](../design/ai.md#bees); smoke does nothing yet and bees do not sting ([#810](https://github.com/orewyn/orewyn/issues/810)). There is no creaking ([#811](https://github.com/orewyn/orewyn/issues/811)) yet.
- Dropped items: the drop key and throwing from a screen, containers spill what they held, items merge, are picked up and despawn after 5 minutes (not yet saved over a stop). Furnaces pay their experience as orbs, also when they are broken. A block broken in survival drops its vanilla loot, also when water washes it away, it loses its support or it is a leaf that decays, and ores and the other blocks that vanilla pays for give experience. A banner keeps its patterns, a player head its profile and a named chest or other container its name.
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

Operators use [`/spectate`](commands.md#built-in-commands) to do this for any spectator, at any distance.

## Compasses

In survival and creative mode, a compass used on a lodestone binds one compass of the stack to it. It loses the target when the lodestone is gone, as soon as its holder is in that world with that chunk loaded. A recovery compass points at where its holder last died, which is kept with the player data.

## What does not work

- Mobs spawn and despawn as in vanilla, and `/summon` adds one. Zombies and creepers go for players ([AI](../design/ai.md#creepers)). New animals have vanilla's variants and colours, and herds have babies among them ([what differs](../design/ai.md#looks-of-new-mobs)). A mob wears and holds what the data of `/summon`, of its spawn egg or of a vanilla world says (`equipment`, `drop_chances` and `CanPickUpLoot`), and it is saved with it: armour protects it, its gear drops on death by vanilla's chances, and one that may pick up items takes better gear from the ground while `mob_griefing` is on ([AI](../design/ai.md#gear)). A player's spawn egg puts its mob beside the block that it is used on, or into the water or lava that the player looks at, with the name and looks that the item carries; survival takes the egg. Used on a mob of its own type, an egg makes a baby of that mob where it stands, as in vanilla: an animal's or villager's baby grows up and takes after it (a wolf or cat of a tamed one is tamed too), and a zombie's or piglin's stays a baby. An egg of another type, or used on a mob that has no babies, such as a creeper, does nothing. Monster spawners work, those of generated structures and of vanilla worlds with their saved settings, and a spawn egg used on one changes its mob ([what differs](../design/ai.md#monster-spawners)). In a world with `physics`, armadillos, chickens, cows, goats, mooshrooms, pigs, rabbits and sheep walk about, look around and at players, follow a player who holds their food, and breed when fed, with babies that grow up, and a lead leads them or ties them to a fence. A grown chicken lays an egg every 5 to 10 minutes, brown or blue for the warm or cold kind (not while `mob_drops` is off), and a chicken flaps down slowly when it falls. Armadillos, which follow and breed on spider eyes, roll up near undead mobs, sprinting or riding players and after a hit, take less damage then, and shed a scute every 5 to 10 minutes. Some goats scream, and a goat lands a fall that would hurt others; goats do not ram or jump yet. Rabbits hop, breed when fed a carrot, golden carrot or dandelion, run from a player who is not in creative mode and holds none of these (not in a peaceful world), and have the coat of their biome or of a parent (they do not raid carrot crops, run from wolves or monsters, or turn into killer bunnies). Zombies go for a player whom they see within 35 blocks and bite, call others when hurt, burn in daylight unless they wear a helmet, and in a hard world a few break wooden doors. Wolves walk about too: a bone tames one on one try in three, and a tamed wolf follows its owner and sits or stands when the owner uses it. When a tamed animal dies, its owner alone reads vanilla's death message, wherever they are (not while `show_death_messages` is off). A wolf that a player hurts chases and bites them, and so do the wolves near it, for 20 to 39 seconds or until the player dies; a tamed wolf never turns on its owner. Squids and glow squids swim in pulses, squirt ink and flee when a player hits them (a glow squid goes dark for a while), and suffocate on land. Cod, salmon, tropical fish and pufferfish swim about, keep away from players and can be hunted; out of water they flop and suffocate (they do not school, and pufferfish do not puff up). Bees fly about, follow a player who holds a flower and breed when fed one. They gather nectar at flowers within 5 blocks, go into a hive or nest within 20 blocks, and leave a level of honey when they come out 2 minutes later; they stay in at night and in rain, and fly out of a hive that is mined without Silk Touch. They do not sting or grow crops yet ([#810](https://github.com/orewyn/orewyn/issues/810)). A player can hurt and kill the farm animals, wolves, bees, fish and zombies with a swing, an arrow, a trident, a snowball, an egg, a wind charge, a fire charge or an explosion: they are knocked back and run (wolves fight back), and a grown one drops its items (a goat has none), and experience if a player hurt it in its last 5 seconds (the game rule `mob_drops` turns that off). `"vanilla:mobs" = false` or one mob's ID in `[plugins]` turns that off ([AI](../design/ai.md#vanilla-mobs)). Other vanilla mobs do not act, no mob but the wolf and the zombie attacks, and players cannot hurt them, as only those farm animals, wolves, bees, fish and zombies have health. Fire, lava, water over its head, cactus, magma, campfires, powder snow, a block around its eyes, the void and long falls hurt an animal as they hurt a player, though bees and chickens take nothing from a fall; a burning one shows flames and leaves cooked meat. Splash and lingering potions and tipped arrows give an animal their effects ([potions and effects](../design/ai.md#potions-and-effects)). Sweet berry bushes do not scratch it yet. A [plugin can make its own mobs](sdk/mobs.md).
- Players cannot ride a mount or a minecart ([#635](https://github.com/orewyn/orewyn/issues/635), [#215](https://github.com/orewyn/orewyn/issues/215)).
- Players cannot write on signs or in books ([#259](https://github.com/orewyn/orewyn/issues/259)).
- Every vanilla structure places its blocks, and the mobs of its templates, such as villagers, iron golems and the animals of a village, appear with their new chunk; most of them stand still, as [other vanilla mobs](../design/ai.md#vanilla-mobs) do. The mobs that vanilla spawns from code, such as evokers, witches and elder guardians, do not appear, and there is no dragon fight.
- Block entities are sent with their data, but nothing runs a trial spawner or a gateway yet, a structure's chest, barrel or dispenser is filled from its loot table when it is first opened or broken (treasure maps stay blank), and a block that a player or plugin places gets no block entity until something is written to it (a hopper, beacon, conduit, spawner, beehive, bee nest, test block and test instance block do).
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
