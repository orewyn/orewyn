# World storage and sharding

## The chunk model

The chunk model is the crate `orewyn_shared::world` ([ADR-0084](../adr/ADR-0084-the-chunk-model-and-its-crate.md)). It has no I/O and no threads and knows no Java packet types. Generation, storage and lighting depend on it, not on each other.

- A chunk is a column of chunk sections between the lowest and the highest block of a dimension (the overworld: -64 and 320). A chunk section has 4096 block states and 4096 biomes (one for each block, as vanilla 26.4.1 stores and sends them) in paletted containers with vanilla's palette rules, so the edge copies them to the wire without repacking.
- A block state ID is the ID in the vanilla block report, which the Java client also uses ([ADR-0085](../adr/ADR-0085-the-neutral-block-state-id.md)). A biome ID is the position in the biome registry that the edge sends.
- A chunk also has the six heightmaps, sky and block light (with "not lit yet" kept apart from "all zero"), block entities as data, scheduled ticks, and an opaque part that Orewyn writes back unchanged. A chunk at `full` always has the four heightmaps that the client reads: the kernel makes the ones that a generator or storage did not give, from its blocks, so a void world answers heights too.
- A chunk has a status: `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light`, `full`. Anvil saves them by vanilla's names ([ADR-0108](../adr/ADR-0108-vanilla-chunk-status-names-in-anvil.md)). A generator gives a plan of steps, each with the neighbours it reads; the kernel loads those neighbours.

## Dimension types ([ADR-0106](../adr/ADR-0106-dimension-types-in-the-world-config.md))

A world's `type` names a vanilla dimension type: `minecraft:overworld`, `minecraft:the_nether` or `minecraft:the_end`. The server reads it from `data/vanilla/<version>/data/minecraft/dimension_type/`: the lowest block, the height, "has sky light", the logical height, the ceiling and the ambient light. The chunk model carries the first three (`orewyn_shared::world::Dimension`), so light, storage and the edge need no other lookup: in a dimension without sky light the light engine computes only block light (the sky layer is zero, which counts as lit), Anvil saves no sky light, and the edge sends no sky masks. The client gets the type's registry ID in the join and `respawn` packets. A generator says which types it fills (`dimension-types`). Worlds of different types share an Anvil save ([ADR-0107](../adr/ADR-0107-worlds-share-a-vanilla-save-folder.md)).

## The End

The core generates no End terrain: a generator plugin such as `fallow:world-gen` does ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). Each obsidian spike carries its [end crystal](#end-crystals). The dragon fight is in the [end mobs milestone](../milestones/end-mobs.md).

## Engine contracts for worlds

One exclusive engine contract, routed by world ([ADR-0086](../adr/ADR-0086-the-world-engine-contracts.md)):

| Contract | What it does | First-party provider |
|---|---|---|
| `orewyn:world-gen/api` | `statuses`, `generate`, `spawn`, `dimension-types` | `orewyn:flat`, `fallow:world-gen`, `test:flat` |

A world names its generator, storage and lighting in its config ([guide](../guides/worlds.md)). Only a generator can be a plugin. Storage and lighting are built in ([ADR-0476](../adr/ADR-0476-storage-is-not-a-plugin-contract.md), [ADR-0479](../adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)): the storages implement the trait `orewyn::model::world_storage::WorldStorage` ([ADR-0478](../adr/ADR-0478-world-storage-lives-in-the-instance.md)), and `vanilla:lighting` implements `orewyn::model::lighting::Lighting` ([ADR-0480](../adr/ADR-0480-lighting-and-upgrade-traits-live-in-the-instance.md)). The chunks of a WebAssembly generator travel as bytes in the formats of `orewyn_shared::world::codec`; a native generator implements the trait in `orewyn_shared::world::provider` and skips the bytes.

## Lighting

`vanilla:lighting` is the module `orewyn::vanilla::light` ([ADR-0090](../adr/ADR-0090-the-vanilla-light-engine-and-its-oracle.md)). It lights a chunk once, from the chunk and its eight neighbours at `features` or higher, beside the ticks after `features`. Chunks that come from storage with light keep it; chunks without light are lit. Vanilla leaves sky light out of a save where it can derive it, so in a dimension with sky light `vanilla:anvil` reads a missing layer above the highest stored one as full sky light, and one below it in an empty chunk section as a copy of the lowest layer of the section above (the void under the islands of the End). A block that emits light is a source of block light. Each step into a block takes away `max(1, dampening)`, and two block faces that together cover the whole square stop light. Sky light is 15 in each column from its lowest source upwards and spreads from there. The engine finds the fixed point of these rules, so it gives vanilla's levels without vanilla's queue, and a Java oracle that lights random worlds with the vanilla engine checks it, as does a test client on recorded chunks of all three dimensions ([ADR-0199](../adr/ADR-0199-light-reference-and-spawn-on-finished-chunks.md)). A block change updates the stored light ([below](#light-after-a-block-change)).

## Light after a block change

At the end of a tick the kernel gives the lighting provider the tick's changed positions and the chunks around them, and sends each client the light sections that differ ([ADR-0215](../adr/ADR-0215-block-changes-update-light-with-queues.md)). `vanilla:lighting` takes away the light that may have come through a changed cell and spreads the light around it again, with vanilla's decrease and increase queues, so an edit costs as much as the light it changes. At the edge of the loaded chunks, and for a chunk with more than 512 changes in a tick, whole chunks are lit again instead, at most nine a tick, at the end of the tick and not between two ticks. The one that has waited longest is lit first. A change that only takes from the sky light falling straight down, as water does, is no change where a block above already takes from it. What a generation step writes beside its own chunk makes only those lit chunks wait that light from the changed blocks can reach ([ADR-3340](../adr/ADR-3340-the-longest-waiting-chunk-is-lit-first.md)).

## Block entities

A generator gives each block that has a block entity vanilla's data for a new one, which `extract-data` records from the server's own classes, and features fill it: the loot table and seed of a chest, the mob of a spawner, the bees of a nest, the exit of an end gateway ([ADR-0195](../adr/ADR-0195-block-entity-data-is-a-typed-value-until-storage-encodes-it.md)). The chunk saves it. The chunk packet names its type and carries what vanilla's `getUpdateTag` sends, so a loot table never reaches a client ([ADR-0196](../adr/ADR-0196-what-a-client-sees-of-a-block-entity.md)).

A container that hoppers, hopper minecarts or comparators read is decoded once and kept until its saved bytes change ([ADR-1518](../adr/ADR-1518-containers-are-decoded-once.md)). The bytes stay what is saved, sent and given to plugins. The contents of container minecarts and chest boats are not kept: they are decoded each time they are read.

## Block changes

A client digs and places in creative and survival mode (the `game-mode` key of its world, else the `gamemode` key for a new player, `survival` by default). The kernel checks the mode, the reach and, in survival, the break time of the empty hand, and writes through one path that players and neighbour updates share ([ADR-0147](../adr/ADR-0147-block-changes-apply-in-the-kernel.md)). A write queues a neighbour update for the six neighbours and then a shape update for each, in vanilla's orders, depth first, at most 1,000,000 in one chain. A changed chunk is saved by the schedule of the chunk loader, on a writer thread beside the ticks, and leaves memory only when storage has confirmed it ([ADR-2953](../adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)). A save that a command or a plugin asks for, and the one at the stop, wait for every write. The files of players are read and written beside the ticks too ([ADR-3940](../adr/ADR-3940-players-are-saved-beside-the-ticks.md)). A storage that keeps a world in one file (Polar, Slime) takes the changed chunks into memory in the tick and writes the file once for each save interval, beside the ticks ([ADR-3229](../adr/ADR-3229-a-whole-file-world-is-written-from-a-snapshot.md)). Each client that has the chunk gets the changed blocks, batched for each chunk section.

A break that vanilla harvests leaves water in place of ice and frosted ice, unless the tool has Silk Touch, the world is the Nether or the block below holds no water. It takes one egg of a stack of turtle eggs; a break in creative takes the whole block.

Command, structure, jigsaw and test blocks are placed and broken only by a creative player of operator level 2 or more, as in vanilla; plugins write them freely.

The screens of test blocks and test instance blocks write their block entities under vanilla's keys, and a test instance block places its structure one block up and one south and runs it there as vanilla's game test framework does, with the entities of the structure, after it has taken every entity but the players out of the box. It knows vanilla's `minecraft:always_pass` and the block based tests of the data packs in the default world's folder, whose test blocks give and take redstone signals ([ADR-0431](../adr/ADR-0431-block-based-tests-are-read-from-the-world-folder.md)). `/test` sets and runs the same blocks, one at a time ([ADR-0445](../adr/ADR-0445-the-test-command-runs-one-test-at-a-time.md)). As in vanilla, the tests run after every world has ticked and stand still while the game is frozen. Their time is the step `game_tests`.

What a block does is the job of its behaviour provider ([ADR-0158](../adr/ADR-0158-the-block-behaviour-contract.md)); a provider whose blocks change the world from inside a hook, such as redstone, also gives the kernel live hooks ([ADR-0279](../adr/ADR-0279-redstone-runs-inside-the-kernel-writer.md)); `vanilla:blocks` is the module `orewyn::vanilla::blocks`, and its `coverage.txt` names, for every class of block, its family. What is missing of a class is on the [audit page](../reference/vanilla-audit.md).

Block cases that vanilla recorded check these rules: each is played on an instance by a test client, which must see vanilla's blocks after every step ([ADR-0211](../adr/ADR-0211-block-cases-are-recorded-from-vanilla.md), [the cases](../../crates/orewyn/src/vanilla/README.md#block-cases)). A click opens and closes doors, trapdoors and fence gates, but not iron ones. A click places a command block for a player who is not an operator. A click of an operator in creative mode opens the screen of a command block, and a plugin runs what they set there ([ADR-1363](../adr/ADR-1363-plugins-run-command-blocks.md)).

Plugins set blocks with `host:blocks/write`, at most 32768 for each plugin and tick ([ADR-0148](../adr/ADR-0148-plugin-block-writes-are-bounded-batches.md)).

A block that a player, a command or a plugin sets has its block entity from that moment, as in vanilla: the containers with no items, a sign with two blank faces, and the others with their type alone. A chunk that was saved without one gets none until something writes to the block.

Not built: drops, tools, the off hand, splitting a large batch over ticks in the SDK.

A click that changes the held item's components, such as a lodestone compass, gives the block provider only the facts it asks about (`ItemFacts`) and gets the change back by name (`ItemEdit`); the storage format applies it ([ADR-0412](../adr/ADR-0412-blocks-edit-items-by-name.md)). A click can also drop items from the block, which a full composter does ([ADR-0413](../adr/ADR-0413-a-click-can-feed-and-drop-items.md)).

A geyser of potent sulfur waits by scheduled block ticks, and the kernel looks for its gas around the players who stand in water ([ADR-0414](../adr/ADR-0414-geysers-wait-by-block-ticks.md)). The client lifts its own player, so the instance sends it only the state and the block event.

### Redstone ore

Redstone ore and deepslate redstone ore light when a player hits them at the start of a survival dig, clicks them, or walks on them without sneaking, and a random tick puts them out. The touch is a live hook of `vanilla:redstone`, so with that plugin off they stay dark; the random tick is `vanilla:blocks` ([ADR-0410](../adr/ADR-0410-redstone-ore-lights-through-the-live-hooks.md)).

Not built: other entities that step on the ore, and a click with a held item that is no block also uses the item.

Plugins read blocks from the published view, not from the chunks that the tick changes ([ADR-0578](../adr/ADR-0578-plugins-read-a-published-view.md)). A chunk that a view still holds is copied before its next change; the copy shares its parts, and only the part that changes is copied ([performance](performance.md#the-view-that-plugins-read)).

## Sounds and block effects

Players hear and see what others do to blocks ([ADR-0252](../adr/ADR-0252-sounds-and-block-effects-are-cues.md)). The kernel sends `sound`, `level_event` and `block_event` packets at the end of the tick, after the changed blocks. A sound of volume 1 or less carries 16 blocks and a louder one 16 times its volume; level and block events carry 64 blocks, a particle 32, and an end portal that opens is heard everywhere, unless the game rule `global_sound_events` of its world is off. The client that placed, broke or used a block has played its own sound, so it gets none back; level and block events go to it too. Where vanilla picks a random pitch (doors, trapdoors, fence gates, container lids, flint and steel, fire charges, water that boils away), the kernel rolls it once for all who hear it.

| What happens | What others get |
|---|---|
| A block is placed | Its place sound; powder snow sounds as its bucket that empties |
| A player breaks a block, or it loses its support | Level event 2001 with its state (none for fire that loses its support) |
| A door, trapdoor, fence gate, button or lever switches | Its sound |
| A pressure plate goes down or up, or a tripwire line attaches, detaches or switches | Its sound, from the plate or the hooks |
| A chest, ender chest or shulker box gets or loses a viewer | A block event with the number of viewers, and a sound for the first and the last |
| A barrel gets its first or loses its last viewer | Its sound, and its `open` state |
| Flint and steel or a fire charge lights something | Its sound |
| A note block plays | A block event, and its instrument's sound in the records category, volume 3 |
| A bell rings | A block event with the side that it swings to, and its sound, volume 2 |
| A copper bulb lights or goes out | Its sound |
| A big dripleaf tilts further or comes back up | Its sound, at a random pitch |
| TNT is primed by redstone, fire or a player | Its primed sound |
| Something explodes within 64 blocks | An `explode` packet with the sound and particles, and the push of the player who gets it |
| A bucket is emptied | Its sound; level event 2001 for a block that the fluid washes away |
| A bucket is filled | Its sound, from where the player stands, in the players category; powder snow also sends level event 2001 |
| Water is poured in the Nether | The fire extinguish sound |
| Bone meal is used | Level event 1505, to the user too |
| A tick breaks a cactus, sugar cane, bamboo, kelp or a vine | Level event 2001 with its state |
| Lava turns to stone or washes a block away | Level event 1501 |
| An eyeblossom opens or closes | A `trail` particle and its sound |
| An end portal opens | Level event 1038 |

Plugins play and stop sounds of their own through `host:display` ([ADR-0338](../adr/ADR-0338-plugin-sounds.md)). These go to the one player the plugin names, whatever the distance, and the client fades a sound from a place as vanilla does. With `world-sound` the plugin names a place of a world instead, and every player who is near enough hears it, as above ([ADR-2547](../adr/ADR-2547-plugins-play-sounds-at-places.md)). `world-sound-except`, and `level-event-except` of `host:blocks/write`, leave out one player whose client has played the effect already, and those who do not see that player ([ADR-3576](../adr/ADR-3576-a-plugin-leaves-a-player-out-of-sounds.md)).

A piston plays its sound when it extends or retracts, and the clients move its arm from the block event.

Not built: steps and hits, and the smoke of water that boils away.

## Vibrations

What happens near a listener of a plugin reaches it through `host:vibrations/listen`, one tick later for each block, unless sneaking or wool keeps it quiet. The kernel holds the listeners of each world and names no block that listens ([ADR-0694](../adr/ADR-0694-a-kernel-service-for-vibrations.md), [guide](../guides/sdk/data.md#hear-vibrations)).

## Ticks ([ADR-0188](../adr/ADR-0188-scheduled-and-random-ticks.md))

Each tick, in the chunks within the simulation distance of a player, the kernel runs the scheduled block ticks that are due, then random ticks. A test can freeze both and run one tick at a time.

- Scheduled ticks run in vanilla's order: due tick, priority, order added. One tick waits for each position and block, and a tick whose block is gone is dropped. They are saved in chunk data, and those of a vanilla save run in Orewyn. A waiting tick is a few numbers, and a tick of the world looks only at the chunks whose first tick is due ([ADR-3388](../adr/ADR-3388-a-waiting-tick-is-a-few-numbers.md)).
- Fluid ticks run after block ticks, from their own queue. A tick or a use of an item can set blocks, ask for more ticks, let blocks fall and offer changes that plugins cancel ([ADR-0209](../adr/ADR-0209-block-events-and-fluid-ticks.md)).
- Random ticks pick `random_tick_speed` positions ([game rules](world-rules.md#game-rules)) in each chunk section that has a block that ticks randomly, from a seed of the world, the chunk and the tick. A chunk keeps a bit for each block of such a section that says whether random ticks reach it, and a pick reads its block only where the bit is set ([ADR-3284](../adr/ADR-3284-random-picks-test-a-bit-before-they-read-a-block.md)).
- Each chunk counts those blocks in each of its sections, and each block change keeps the count, so that a tick reads no palette. The chunks that tick are kept as a set, with a count for each chunk of the players and tickets that keep it ticking. A player who goes to another chunk changes only the counts of the chunks that enter and leave; a change of the simulation distance builds the set again ([ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md)).
- A block behaviour provider says which of its blocks want ticks and what a tick does. In `vanilla:blocks`, water and lava flow, mix and waterlog, buckets fill and empty, sponges soak up water and bubble columns form, as in vanilla ([ADR-0210](../adr/ADR-0210-vanilla-water-and-lava.md)).
- A bucket, a glass bottle and an item that goes on water act on the block that the player looks at. `vanilla:blocks` finds it with vanilla's outline shapes, not the collision shapes, so the look passes beside and above a torch, a crop or short grass, and a bucket that meets one pours into its block. A plant's outline is taken in the middle of its block, without vanilla's random offset.
- A block behaviour provider says which of its blocks want ticks and what a tick does. In `vanilla:blocks` the blocks that fall and fire do too.
- `vanilla:blocks` grows and decays nothing ([ADR-1537](../adr/ADR-1537-orewyn-grows-and-decays-nothing.md)): a random tick only puts lit redstone ore out. Crops, leaves, copper and the rest are [Fallow](https://github.com/orewyn/fallow)'s. What loses what held it still breaks.
- `vanilla:blocks` has fire and soul fire: a flame goes out when what holds it is gone, flint and steel and fire charges light fire, campfires and candles, and an empty hand puts a candle out. A burnt block is an `orewyn:block/burn` change and a new flame an `orewyn:block/ignite` change. Fire that burns TNT primes it. A burning arrow or a small fireball lights the candle or candle cake that it hits. Any projectile makes amethyst blocks, buds and clusters chime. A chorus flower that one hits breaks, and so does pointed dripstone or a sulfur spike under a trident that is faster than 0.6 blocks a tick, while `projectiles_can_break_blocks` holds and, for a mob's shot, `mob_griefing`. Spawn protection and adventure mode do not hold a projectile back yet. Flames that age, spread, burn blocks away and burn out, and lava that sets things alight, are the plugin `fallow:fire` ([orewyn#3374](https://github.com/orewyn/orewyn/issues/3374)). Without it a fire stays where it was lit and still hurts, and a config that names `vanilla:fire` stops the start.
- Falling blocks move after the random ticks, in the same chunks. A client gets each one as an entity and moves it itself; it is saved with its chunk as vanilla's `minecraft:falling_block` ([ADR-0229](../adr/ADR-0229-falling-blocks.md)). A block that cannot be placed where it arrives, or that is still in the air after its time, drops as an item unless `entity_drops` is off; a suspicious block and an anvil that the fall destroys drop nothing. An anvil and the tip of a falling stalactite hurt the players and mobs that they land on.

## Signs

`kernel::blocks::sign` does what vanilla's `SignBlock` and `SignBlockEntity` do. The kernel reads and changes the block entity through `SignFormat`, so it reads no NBT. It opens the editor after the blocks of the tick are sent, keeps one open editor for each player, and takes a `sign_update` only for the sign that this player's editor is on, while the player is near it ([ADR-0456](../adr/ADR-0456-the-kernel-grants-the-sign-editor.md)). A click first acts on the face's `run_command`, `show_dialog` and `custom` click events, only if the block entity has `allow_op_features`. Commands run with a source that is silent, of level 2 and at the middle of the sign; the kernel runs the built-in ones at once and raises the others, and `custom` clicks, as events for plugins ([ADR-0469](../adr/ADR-0469-signs-reach-plugins.md)).

## Beacons and conduits

Both are ticked by `kernel::beacons`, as vanilla's block entities tick ([ADR-0320](../adr/ADR-0320-beacons-and-conduits-are-sources-of-a-world.md)). A world keeps their places, so a tick costs what exists of them. Every 80 ticks a beacon checks its beam (nothing above it that takes 15 light levels, but bedrock; a world without `lighting` lets every beam pass), and counts its pyramid. Every 40 ticks a conduit checks its water and frame. The plugin that claims the beacon or the conduit says what it gives to whom; one that no plugin claims gives nothing ([ADR-1539](../adr/ADR-1539-the-instance-holds-no-station-rules.md)). The core keeps everything else ([ADR-0669](../adr/ADR-0669-plugins-give-the-effects-of-beacons-and-conduits.md)).

The beacon's screen has one payment slot, which keeps an iron, gold or netherite ingot, a diamond or an emerald until a choice of powers takes it; what is left there is dropped when the screen closes. The powers and the layers are saved in the block entity under vanilla's keys, so the world opens in vanilla. The frame, base and payment blocks are vanilla's lists and not read from data packs.

## Brewing stands

The recipes are the `minecraft:brewing` recipes of the data, read with the other recipes ([ADR-0284](../adr/ADR-0284-brewing-stands-follow-the-furnace.md)). A stand with something to do is ticked by the kernel as a furnace is: blaze powder gives 20 brews, a brew takes 400 ticks and stops when the ingredient is swapped or no bottle takes it, and the `has_bottle` states of the block follow the three bottle slots. The block entity keeps `BrewTime` and `Fuel`, so a brew goes on after a restart. Hoppers put the ingredient in from above and bottles and fuel from the sides, and take the bottles out from below.

## Explosions and TNT

The kernel has one explosion service ([ADR-0271](../adr/ADR-0271-explosions.md)). Explosions that are due wait in a queue for each world, and at most 128 of one world run in one tick ([ADR-1645](../adr/ADR-1645-each-world-numbers-what-it-spawns.md)). Each world also numbers its own drops, projectiles and bolts, so that their UUIDs and draws do not depend on another world. An explosion finds its blocks with rays as vanilla does, hurts and pushes what is near by the part of it that the center sees (a player or mob is pushed less by its `explosion_knockback_resistance`, which Blast Protection raises), then takes the blocks in a random order. A block's loot drops, decayed under the `tnt_explosion_drop_decay` rule, unless `block_drops` is off; containers spill. Each block is an `orewyn:block/explode` change that a plugin can cancel; a watched block goes one tick later. Players take the damage through `orewyn:player/damage`, so a cancelled block event does not protect them.

TNT is primed by a redstone signal, flint and steel, a fire charge, fire that burns it, and another explosion, which gives it a short fuse of 10 to 29 ticks in place of 80. The [TNT minecart](redstone.md#minecarts) explodes through the same service. A player who breaks TNT with `unstable=true` outside creative primes it, and it drops nothing. With the `tnt_explodes` rule off, TNT is not primed. Water and lava currents carry it as vanilla's do, and, also as in vanilla, no falling block. Primed TNT moves with the falling blocks and is saved with its chunk as vanilla's `minecraft:tnt`.

Dropped items and experience orbs have 5 health, as in vanilla. An explosion takes its damage from it, lava 4 each tick (a filled lava cauldron too), fire 1, soul fire 2 and a cactus 1. An item is spared what its `damage_resistant` component names: netherite and ancient debris survive fire and lava but not an explosion or a cactus, and a nether star survives explosions. What survives lava floats in it. The component of a stack itself counts over that of its item; a data pack's own damage type tags do not, an item that leaves a fire does not stay alight, and a saved item loads with full health.

An arrow that burns, or a small fireball, primes the TNT that it hits, and it belongs to who shot. Not built: armour stands that burn, and pistons that push primed TNT. Only players and [minecarts](redstone.md#minecarts) take damage, and every other entity but a dropped item or an experience orb is pushed as if it had a player's size.

### End crystals

A player places a crystal on obsidian or bedrock that has air above and nothing in the way, and each spike of a new End carries one above its fire ([ADR-0506](../adr/ADR-0506-end-crystals.md)). A hand, an arrow, a trident, anything thrown or a charge takes a crystal away and sets off an explosion of radius 6 where it stood. An explosion that reaches a crystal takes it away without a second one. A crystal is saved as vanilla's `minecraft:end_crystal`, with `ShowBottom` and `beam_target`; a beam shows where saved data gives it a target.

Not yet as in vanilla: loose items and orbs do not keep a crystal from being placed, a placed block may overlap one, mobs' blows and fire leave it alone, and no fire is relit under it. The dragon does not heal from it (end mobs milestone).

## Loading chunks ([ADR-0092](../adr/ADR-0092-chunk-loading-tickets-and-pool-jobs.md))

- Players hold tickets for the square of `worlds.view-distance` chunks around them. The kernel expands tickets into the chunks that generation steps read, from the generator's plan.
- A player who crossed a chunk border is expected to cross the next one the same way. The chunks that the view needs there are wanted already, as far as generation takes a chunk before it is finished and lit, for 200 ticks. Their steps come after every other step and take only idle threads, unless a wanted step waits for them ([ADR-3713](../adr/ADR-3713-chunks-ahead-of-moving-players-are-margins.md)).
- Generation and lighting run beside the ticks, on `tick.generation-threads` threads of their own ([ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md)). A tick applies the steps that have finished, in chunk position order, and hands out the ones that are ready, nearest to a player first; it waits for neither. While ticks are late, fewer generation and lighting steps run at once, down to half of those threads ([ADR-3309](../adr/ADR-3309-late-ticks-run-fewer-chunk-steps-at-once.md)) and up again after 5 ticks on time ([ADR-3310](../adr/ADR-3310-five-ticks-on-time-let-one-more-chunk-step-run.md)). A step depends only on what it reads, so the number of threads and the load change when a chunk is ready and never what is in it. A chunk that changed or left while its step ran drops the result. The plugin test harness waits for the steps inside the tick, so that a run does not depend on the load ([ADR-0723](../adr/ADR-0723-the-harness-runs-in-lockstep.md)).
- Loading runs beside the ticks too ([ADR-3231](../adr/ADR-3231-stored-chunks-load-beside-the-ticks.md)). A tick asks for the chunks that entered memory, nearest to a player first, and the end of a later one applies what is read, in chunk position order. A write of a plugin to a chunk that is being read waits for it, and a save that cannot wait reads those chunks first. A recording notes what each tick applied. Saves run on a writer thread ([ADR-2953](../adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)). Where a world does nothing beside its ticks, as in the plugin test harness, the tick reads and saves and waits.
- A chunk is read from storage first and generated from the status it has. A chunk with no ticket for `worlds.unload-delay` ticks is saved if it changed and unloaded. Saves run every `worlds.save-interval` ticks and at shutdown.
- A world without storage drops such a chunk if nothing changed it, and the generator makes it again when it is wanted. It keeps a chunk with a changed block, block entity, biome or light, with a changed or placed entity, or with entities that live in it, and every chunk that came with animals. The inhabited time of a dropped chunk starts again.
- A chunk that a step that writes its neighbours (the vanilla generator has one) ran for or wrote into is not dropped, because the chunks that stayed would not write into a returning one again. Where no storage takes it (a world without storage, a read-only world, a copy of a template), the world holds it packed: its chunk sections, heightmaps and light as zstd bytes, and the rest as it is. It is not loaded: nothing ticks it or counts it, and it comes back with the same blocks at the same status. Exports, saved templates, plugin fetches and point searches read it too. So the memory of such a world still grows with the area that its players have seen, by the packed size of each chunk ([ADR-3367](../adr/ADR-3367-decorated-chunks-are-held-packed-when-they-leave.md)).
- A world with `read-only = true` is opened through `open-read-only` and never saved. A chunk that changed stays in memory until the instance stops; the others unload as usual, and those that a writing step touched are held packed ([ADR-0204](../adr/ADR-0204-read-only-worlds.md)).
- The kernel counts the tickets of each chunk and queues the chunks that have work, so a tick costs what changed and not what is loaded. The queries and the client streams get only the chunks that became ready or unloaded ([ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md)).

### Generators that are plugins ([ADR-0102](../adr/ADR-0102-webassembly-generators-and-the-chunk-model-in-the-sdk.md))

A world's `generator` is a native provider linked into the server, or else a plugin ID. For a plugin the server makes an `orewyn::plugin::host::WasmGenerator`, which implements `WorldGenerator` over the contract and the bytes of `orewyn_shared::world::codec`; the host binds it to the registry once the plugins have loaded and refuses to start if the plugin does not provide `orewyn:world-gen/api`. `orewyn_shared::world` is `no_std` and the SDK re-exports it as `orewyn::chunks`, so the plugin works on the same chunk model as a native generator. Each pool worker that generates at once gets its own copy of the plugin, unless the plugin has state hooks ([ADR-0201](../adr/ADR-0201-a-generator-copy-for-each-worker.md)). All but one of the copies that rest for 30 seconds are dropped ([ADR-3895](../adr/ADR-3895-idle-spare-copies-are-dropped.md)); `test:flat` is the reference.

## Saving and exporting from plugins ([ADR-0230](../adr/ADR-0230-exporting-and-writing-worlds.md))

`host:storage/write` lets a plugin save a persistent world now, set blocks in stored chunks that are not loaded, and export a world as `anvil`, `polar`, `slime` or `schem`. An export reads the stored chunks with the loaded ones over them and runs beside the tick. It holds the writes that were asked for before it: the tick first reads the chunks that writes wait for ([ADR-3303](../adr/ADR-3303-an-export-reads-the-chunks-that-writes-wait-for.md)) and has the generator finish those that wait for it, as `save-template` does ([ADR-3311](../adr/ADR-3311-a-saved-template-holds-the-writes-that-wait.md)). The crate [`orewyn-schematic`](../../crates/orewyn-schematic/README.md) makes a `schem` export.

## Templates and copies

A template is a named, read-only world, declared by the admin in config and opened read-only by its storage ([ADR-0168](../adr/ADR-0168-templates-in-config-and-read-only-storage.md)). A temporary world can be created from it: a copy.

- A copy shares the template's chunk objects. The first write to a chunk copies only that chunk ([ADR-0169](../adr/ADR-0169-copy-on-write-chunks.md)). Memory per copy is the written chunks plus a fixed cost for each loaded chunk.
- A chunk of a copy comes from its own changes, then the template, then the generator. Without a generator, a chunk outside the template is empty.
- A copy never saves. `reset` drops its changes; `save-template` writes it as a new template ([ADR-0170](../adr/ADR-0170-saving-a-copy-as-a-template.md)), in the format of the template that it came from ([ADR-0236](../adr/ADR-0236-templates-in-every-storage-format.md)).
- The format of a template is the storage that it names: Anvil, or a whole-world format such as Polar. The kernel knows no format.
- Blocks of a copy change as in every world: by players and by `host:blocks/write` ([ADR-0148](../adr/ADR-0148-plugin-block-writes-are-bounded-batches.md)). A plugin write to a temporary world also loads the chunks that it needs, and waits for the generator where a chunk is not finished ([ADR-0249](../adr/ADR-0249-writes-to-unloaded-chunks-of-temporary-worlds.md)).
- The edge builds the packet of a shared chunk once for all its viewers ([ADR-0115](../adr/ADR-0115-libdeflate-and-batched-writes.md)).

## Chunk tickets ([ADR-0321](../adr/ADR-0321-chunk-tickets.md))

A ticket keeps chunks loaded and ticking with no player near them. `/forceload` holds one until it is removed, a player who comes out of an end gateway leaves one for 300 ticks, and a thrown ender pearl renews one of 40 ticks in the chunk it is in on every tick of its flight, so that it lands also where no player is near. A plugin holds its own with `keep-chunk`, at most 256, until it releases it or is disabled; it is not saved ([ADR-0368](../adr/ADR-0368-world-and-chunk-events.md)). `add-forced-chunk` and `remove-forced-chunk` change the forced tickets of the world, those of `/forceload` ([ADR-0812](../adr/ADR-0812-plugins-force-load-chunks.md)).

| Ticket | Loaded around its chunk | Scheduled ticks | Random ticks |
|---|---|---|---|
| Forced | 2 | 1 | The chunk itself |
| Portal | 3 | 2 | 1 |
| Ender pearl | 2 | 1 | The chunk itself |
| Plugin | 2 | 1 | The chunk itself |

Distances are in chunks, as vanilla's ticket levels give them. The sections of the ticking chunks are [active](../glossary.md), so dropped items run there. Each dimension of a save keeps its tickets in `data/minecraft/chunk_tickets.dat`, as vanilla does: written when `/forceload` or a portal changes them, at shutdown, and every 6000 ticks while a portal ticket counts down. The ticket of an ender pearl is not saved, as in vanilla.

## Pre-generation ([ADR-0334](../adr/ADR-0334-pregeneration.md))

`pregenerate` asks for the chunks of a rectangle in bands of 16 rows, 64 at a time, with the same pins as a held write, queued behind the views of players. A chunk that reached `full` is let go and leaves memory 40 ticks later. The count of the chunks done, in that order, is recorded in `pregenerate-file` right after a save of the world, so a restart goes on from chunks that storage holds.

## Portals ([ADR-3139](../adr/ADR-3139-portals-off-keeps-the-destination.md))

Worlds with the same `storage` and `path` are the dimensions of one save, and their portals link them: overworld with Nether, overworld with End. An overworld can name other worlds with `nether` and `end`, and the way back is the same link reversed. A portal block stands only in a whole frame of 2 by 3 to 21 by 21. The core lights no portal and moves no traveller: after 80 ticks in a Nether portal in survival, at once in creative or in an end portal, it raises `orewyn:player/portal` with the linked world, and a plugin runs the travel ([ADR-0244](../adr/ADR-0244-plugins-decide-portal-travel.md)).

## End gateways ([ADR-0677](../adr/ADR-0677-the-core-carries-through-end-gateways.md))

A player that touches an end gateway with an `exit_portal` comes out there, in the same world, after the chunks around the exit are loaded. With `ExactTeleport` it comes out at that block. Without it, it comes out on the highest full block within 5 blocks, bedrock and the column of the exit itself aside. An ender pearl goes through too: it comes out with no speed, falls, and takes its thrower to where it lands.

A gateway that something entered rests for 40 ticks and shows its beam (block event 1), and it shows the beam again every 2400 ticks of its age. The block entity holds `Age`, which is written when the gateway shows its beam and at 200 ticks, the end of the beam of a new gateway.

An entity goes through too, at rest, and then rests for 300 ticks outside a gateway.

Finding or making the exit of a new gateway is a plugin's ([ADR-0702](../adr/ADR-0702-a-plugin-gives-a-gateway-its-exit.md)). What enters a gateway with no exit raises `orewyn:world/gateway` and waits for 60 seconds; an ender pearl is held in the gateway. When the block entity gets an `exit_portal`, what waits goes through.

Not as vanilla: with no plugin a gateway with no exit leads nowhere. Entities that ride or carry a rider stay, a traveller loses its speed on the way, and after a chunk loads again, an entity goes through a gateway with no block entity only after a player or an ender pearl entered it.

## Entity and point of interest files ([ADR-0167](../adr/ADR-0167-entity-and-poi-files-and-the-coverage-table.md))

Threads load and save one world at the same time. Each region file has a lock of its own, held for its reads, writes and syncs; chunks are decompressed, parsed and compressed outside it ([ADR-2849](../adr/ADR-2849-anvil-locks-each-region-file.md)). A save hands storage the chunks of one region at a time and syncs each of its files, terrain, entities and points of interest, twice for each call ([ADR-3933](../adr/ADR-3933-a-save-syncs-each-region-file-once.md)).

Chunks are written with the compression of `worlds.region-file-compression` and read with the one that each chunk header names ([ADR-2844](../adr/ADR-2844-region-file-compression.md)). libdeflate inflates zlib and gzip chunks into a buffer of each thread ([ADR-3932](../adr/ADR-3932-stored-chunks-are-read-with-libdeflate.md)).

Each dimension has, beside `region/`, the region files `entities/` and `poi/` in the same container format. `orewyn::storage::anvil` reads and writes both. An entity keeps every field that Orewyn does not type, so saving never drops data, and a save writes an entry only if it differs from the stored one. Entity data from 1.18 on is upgraded as its chunk loads ([ADR-0263](../adr/ADR-0263-entity-data-is-upgraded-as-it-loads.md)). Falling blocks, primed TNT, minecarts and the placed entities are chunk data. Mobs, dropped items, experience orbs, arrows, tridents, thrown things ([ADR-0464](../adr/ADR-0464-shots-are-saved-with-their-chunk.md)), firework rockets, the clouds of lingering potions ([ADR-2866](../adr/ADR-2866-clouds-and-rockets-are-saved.md)) and the entities of plugins are entities of the store that are saved with their chunk ([ADR-0448](../adr/ADR-0448-entities-are-saved-with-their-chunk.md)): the kernel writes them into the chunk before a save or an unload, and takes them up when the chunk loads. A chunk that is not loaded and has an entity in it loads for that, so that it can be saved ([ADR-0465](../adr/ADR-0465-entities-load-the-chunk-they-are-in.md)). A mob of a vanilla world shows the colour, variant and name of its NBT, which `vanilla:anvil` reads ([ADR-0463](../adr/ADR-0463-loaded-mobs-show-their-looks.md)). Its display and interaction entities are run too, and show their saved looks ([ADR-0466](../adr/ADR-0466-loaded-displays-are-shown.md)). Every other entity is kept as it is. Which entity types are run, and whose they are, is on the [audit page](../reference/vanilla-audit.md).

Armour stands, item frames, glow item frames, paintings and [end crystals](#end-crystals) are chunk data in `Chunk::placed`, as block entities are ([ADR-0262](../adr/ADR-0262-placed-entities-live-in-their-chunk.md)). They load from the entity files with their chunk, are saved with it and are copied with it. Each keeps its original NBT, which is written back verbatim. While the chunk is loaded, tracking gives each a client-visible ID.

A player places them as in vanilla: on the same faces, with the same need for support and room. A painting gets a variant picked at random among the largest placeable ones that fit, from the facts in `data/vanilla`.

A frame or a painting breaks as in vanilla ([ADR-2869](../adr/ADR-2869-hanging-entities-break-as-in-vanilla.md)). Every 100 ticks it drops if a block is in its box or what is behind it no longer holds it. An arrow, a trident, a small fireball, a wind charge, llama spit or a thrown snowball, egg or ender pearl that meets it knocks the item out of a filled frame, and breaks an empty one or a painting. An explosion breaks it with all that it holds. It drops its own item under its custom name, and a frame the item in it, unless a creative player caused it or `entity_drops` is off. A frame with `Fixed` stays, and `mob_griefing` off keeps a mob from all of them. What a player caused asks `break-hanging` or `edit-stand` first, as their hand does. Everything else asks `orewyn:world/break-entity` ([ADR-3136](../adr/ADR-3136-plugins-keep-hanging-entities-that-no-player-breaks.md)). An explosion asks it about each boat, minecart and end crystal that it would harm too, whoever caused it, and pushes the vehicles at once ([ADR-3137](../adr/ADR-3137-plugins-keep-vehicles-and-crystals-from-explosions.md)).

An armour stand falls onto what is below it, onto a slab as onto a block, sinks slowly in water and is gone far below the world ([ADR-2868](../adr/ADR-2868-armour-stands-break-and-fall.md)). Currents carry it, moving pistons push it, slime on a piston throws it, honey carries it, and it and an empty minecart that meet part ([ADR-3628](../adr/ADR-3628-armour-stands-move-as-living-entities.md)). A marker stays where it is, and one with `NoGravity` only a moving piston moves. Two hits by hand within five ticks break it into its item, under its custom name, and what it wears; an arrow, a trident, a fireball or a wind charge breaks it at once, and an explosion leaves only what it wore. A creative player breaks it at once and leaves nothing, an adventure player not at all, and an invisible stand and a marker are not broken. What it leaves depends on `block_drops`. A use swaps what the hand holds with the slot that the item is worn in, an empty hand takes the piece that the click points at, and a name tag names it. A placed stand takes the `entity_data` and the custom name of its item. A player who breaks one asks `break-hanging` first, and who swaps or names asks `edit-stand`; a shot or blast with no online player behind it asks `break-entity`.

Not yet as in vanilla:

- A new hanging entity needs whole cubes in front of it to be empty, where vanilla looks at the collision shapes.
- Fire, cactus and `/kill` do not harm a stand.
- Two hanging entities that overlap, which placement refuses, both stay.
- A player can put an item in a frame, turn and take it, dress and undress a stand, and break what is placed but crystals and cushions, which have their own rules ([ADR-0581](../adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).
- Frames and paintings do not take the `entity_data` component of their item.
- A plugin lists them, with the minecarts and boats, by place (`host:entities/read.placed`), turns and dresses a stand and changes the item of a frame, each named by its UUID ([ADR-0518](../adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)). It cannot change a painting, an end crystal, a cart or a boat. It can store values on one of the placed entities by its UUID ([ADR-0471](../adr/ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).
- Leash knots come with leashing ([ADR-0394](../adr/ADR-0394-leash-knots-come-with-leashing.md)).

A point of interest is a block that is looked up by type, with a number of tickets to claim ([ADR-0278](../adr/ADR-0278-one-index-of-points-of-interest.md)). The kernel has one index of them. For the chunks in memory, `WorldChunks::points_within` finds the points of some types in a square around a block, by whether their tickets are free or taken, and `claim_point` and `release_point` change a claim at once. A search of the whole world, as for a portal or `locate poi`, also reads the `poi/` files of the other chunks. The points follow the blocks: a point whose block goes loses its claims. Claims are saved as vanilla's `free_tickets`. Plugins cannot query the index yet.

## World storage

Each world has one storage, built into the instance. The default is `vanilla:anvil`.

| Format | Description | Use | Milestone |
|---|---|---|---|
| Anvil | Standard Java region files (.mca) | Default. Standard Java worlds. | Overworld |
| Polar | Compact format, loaded into memory | Minigame templates | Polar |
| Slime | Compact format, loaded into memory | Minigame templates | Slime |
| Linear | Compressed region files | Large survival worlds | Linear |
| Bedrock LevelDB | Bedrock world format | Bedrock worlds | After the stable release |
| Database | Chunks in a database | Sharding | After the stable release |

- The core chunk model is independent of format. Storages convert to and from it.
- A separate world-upgrade step, `vanilla:upgrade`, upgrades old Anvil data (by DataVersion) before load. Anvil support does not include upgrades.

Every storage passes one conformance suite, the crate [`orewyn-storage-conformance`](../../crates/orewyn-storage-conformance/README.md) ([ADR-2860](../adr/ADR-2860-a-conformance-suite-for-world-storages.md)). Each states what its format cannot hold:

| Storage | Cannot hold |
|---|---|
| `vanilla:anvil`, `linear:storage` | Nothing that the suite puts in a chunk |
| `slime:storage` | Light below and above the build height, the seed and spawn point |
| `polar:storage` | Light below and above the build height, the seed and spawn point, scheduled ticks, partly generated chunks, entities, plugin data, unknown data of a chunk |

## World upgrades

The storages call the upgrade through the typed trait `WorldUpgrader` ([ADR-0109](../adr/ADR-0109-the-world-upgrade-contract.md)). A plugin cannot replace it: it is not a contract ([ADR-0479](../adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)). `vanilla:upgrade` is the module `orewyn::storage::upgrade`: one fixer for each DataVersion step from 1.18 ([ADR-0110](../adr/ADR-0110-1-18-is-the-oldest-version-that-is-upgraded.md)), with rename tables that Orewyn writes ([ADR-0111](../adr/ADR-0111-rename-tables-are-written-by-orewyn.md)). Unknown keys pass through, and a failing step names the DataVersion and the key.

`vanilla:anvil` calls it when it opens an older world (`level.dat` and the folder layout) and when it loads an older chunk or entity chunk. As vanilla does on load, it then makes the biomes of each block from the 4x4x4 biomes and the world seed, builds missing heightmaps, and has the chunk lit again. Originals are kept in a backup ([ADR-0112](../adr/ADR-0112-the-upgrade-backup-and-the-old-folder-layout.md)). The known differences from vanilla are in [ADR-0113](../adr/ADR-0113-where-an-upgraded-world-differs-from-vanillas.md).

## Blending with old chunks ([ADR-0328](../adr/ADR-0328-blending-with-old-chunks.md))

The upgrade marks each chunk that an older version generated with vanilla's `blending_data`. A generator plugin reads those chunks through `OldChunks::old_chunk` to blend new terrain with them. Old chunks are never generated again, and the surface heights of old chunks are saved in their `blending_data` ([ADR-0328](../adr/ADR-0328-blending-with-old-chunks.md)). A read of an old chunk reads no file in a region that can hold none: one that had no region file when the world was opened, and that no old chunk was saved into since ([ADR-0703](../adr/ADR-0703-old-chunk-reads-skip-new-regions.md)).

Planned build order: the chunk model, generation contract, storage and lighting, the vanilla overworld and Anvil in [overworld](../milestones/overworld.md); the Nether in [nether](../milestones/nether.md); the End in [the end](../milestones/the-end.md); templates and copy-on-write temporary worlds in [temporary worlds](../milestones/temporary-worlds.md); world upgrades, from 1.18 on, in [world upgrades](../milestones/world-upgrades.md); structures in [structures](../milestones/structures.md).

## Linear region files ([ADR-0251](../adr/ADR-0251-linear-region-files.md))

The files of a world folder that are written whole (player files, `level.dat`, the other NBT files, the statistics, the advancements and the `.mcc` file of a very large chunk) and the access lists (operators, whitelist and bans) are written to a temporary file, which is synced before it takes the old name, and then the folder is synced. After a crash or a power loss each of them has its old content or its new content. The copies that an upgrade keeps in `upgrade-backup/` are made the same way, and they and their folders are on disk before the upgrade changes the file that they are a copy of.

`linear:storage` is `vanilla:anvil` with `r.<x>.<z>.linear` in place of `region/r.<x>.<z>.mca`. Everything else of the world folder is as Anvil has it. Behind both is the trait `orewyn::storage::anvil::RegionContainer`. A Linear file is rewritten whole, to a temporary file that is renamed, so a kill leaves the old one. An open region keeps its chunks compressed in buckets of 16, and only changed buckets are compressed again. A bucket is unpacked once, when it is first needed. The chunks of a region are at most 512 MiB together ([ADR-0528](../adr/ADR-0528-bound-a-linear-region-as-a-whole.md)).

## Whole-world formats

`orewyn::storage` holds the formats that keep a world in one file ([ADR-0142](../adr/ADR-0142-the-storage-crate-and-the-converter.md)): the file is read into memory when the world opens and written whole, atomically, on each save.

`slime:storage` is Slime ([ADR-0144](../adr/ADR-0144-the-slime-format.md)): versions 9 to 13 are read and 13 is written, and data of an older Minecraft, back to 1.18, is upgraded as it is read ([ADR-0682](../adr/ADR-0682-slime-versions-9-to-11.md)). The format is the crate [`orewyn-slime`](../../crates/orewyn-slime/README.md). Chunks go through `orewyn::storage::anvil`'s chunk NBT converter. Entities, POI, scheduled ticks, custom data and parts behind unknown flags travel in the chunk's opaque part; `vanilla:anvil` keeps entities and POI in their own region files. Both directions are tested against the tool's own library ([ADR-0309](../adr/ADR-0309-the-slime-format-checked-against-the-tool.md)).

### Polar ([ADR-0143](../adr/ADR-0143-the-polar-storage.md))

`polar:storage` is in the crate `orewyn::storage`. It reads Polar versions 1 to 8 and writes version 8, as the reference implementation of Hollow Cube does at commit `12568e87`. The whole world is one file: it is decoded into memory when the world opens and written whole, to a temporary file that is renamed, when chunks are saved. Chunks that are not finished are not written. Unknown block states and biomes, a newer version, data from before 1.18 and a file with another height than the world's dimension type are refused. Lengths are limited (64 Ki chunks, 512 MiB of world data).

#### Numbers

441 finished chunks of the vanilla overworld (seed 1, lit), the same chunks in both formats, release build, on a 4 core virtual machine that was busy with other work, three runs:

| | `vanilla:anvil` | `polar:storage` |
|---|---|---|
| Size | 2.35 MB | 1.21 MB |
| Open and load all chunks | 534 to 565 ms | 225 to 234 ms |
| Save all chunks | 1.03 s | 84 to 109 ms |
| Resident memory with all chunks loaded | 9.6 MiB | 9.9 to 10.1 MiB |

The Anvil save of this run compressed each chunk with zlib and synced the region file after each one, where it now syncs each region file twice; the Polar save is one zstd pass and one file sync. To measure a world of your own, convert it to each format and run `cargo run --release -p orewyn --example storage_bench -- <storage> <path> [copy-to]`.

## World rules

Game rules, weather, sleeping and the world border: [world-rules.md](world-rules.md).
## Structures

The core places no structures in terrain: the generator plugin does, and answers `/locate structure` and `host:structures/query` through `orewyn:world-gen/api` ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). The core keeps jigsaw assembly and template placement for `/place jigsaw`, `/place template` and jigsaw blocks ([ADR-0194](../adr/ADR-0194-one-template-placement-for-features-and-structures.md)).

## Sharding

Sharding is an optional plugin. It is not in the stable release and it is off by default. The core API includes its rules from the stable release on, so a plugin that follows them needs no change when sharding arrives.

Rules in the core API from the stable release on:

- A plugin's memory stays on one instance. State that a sharded world shares between instances goes in components or cluster services.
- An effect across a shard border is a message. It arrives at the next tick.
- All component data is serialisable.

The sharding plugin adds:

- A shard owner on another game instance, and a network transport.
- Fixed shard borders.
- Border handover: the proxy changes the game instance for the player. The client does not see the change, because the proxy holds the client view.
- Entity copies near borders, so players see across the border.
- Database storage for worlds, and cluster services for shared state.

Without sharding, one owner holds the whole world. Messages stay in memory. There is no network hop.
