# World storage and sharding

## The chunk model (0.1.0)

The chunk model is the crate `orewyn_shared::world` ([ADR 0105](../adr/0105-the-chunk-model-and-its-crate.md)). It has no I/O and no threads and knows no Java packet types. Generation, storage and lighting depend on it, not on each other.

- A chunk is a column of chunk sections between the lowest and the highest block of a dimension (the overworld: -64 and 320). A chunk section has 4096 block states and 4096 biomes (one for each block, as vanilla 26.4.1 stores and sends them) in paletted containers with vanilla's palette rules, so the edge copies them to the wire without repacking.
- A block state ID is the ID in the vanilla block report, which the Java client also uses ([ADR 0106](../adr/0106-the-neutral-block-state-id.md)). A biome ID is the position in the biome registry that the edge sends.
- A chunk also has the six heightmaps, sky and block light (with "not lit yet" kept apart from "all zero"), block entities as data, scheduled ticks, and an opaque part that orewyn writes back unchanged.
- A chunk has a status: `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light`, `full`. Anvil saves them by vanilla's names ([ADR 0138](../adr/0138-vanilla-chunk-status-names-in-anvil.md)). A generator gives a plan of steps, each with the neighbours it reads; the kernel loads those neighbours.

## Dimension types (0.1.1, [ADR 0135](../adr/0135-dimension-types-in-the-world-config.md))

A world's `type` names a vanilla dimension type: `minecraft:overworld`, `minecraft:the_nether` or `minecraft:the_end`. The server reads it from `data/vanilla/<version>/data/minecraft/dimension_type/`: the lowest block, the height, "has sky light", the logical height, the ceiling and the ambient light. The chunk model carries the first three (`orewyn_shared::world::Dimension`), so light, storage and the edge need no other lookup: in a dimension without sky light the light engine computes only block light (the sky layer is zero, which counts as lit), Anvil saves no sky light, and the edge sends no sky masks. The client gets the type's registry ID in the join and `respawn` packets. A generator says which types it fills (`dimension-types`). Worlds of different types share an Anvil save ([ADR 0136](../adr/0136-worlds-share-a-vanilla-save-folder.md)).

## The End (0.1.2)

`vanilla:end` fills `minecraft:the_end` with the noise settings `end`. Its biomes come from the distance to the middle and the island density, not from climate ([ADR 0209](../adr/0209-the-end-biome-source-and-the-dragon-fight.md)). The terrain, biomes, features (spikes, chorus plants, small islands, gateways) and light match vanilla. Each spike carries its [end crystal](#end-crystals). The dragon fight is 0.3.6.

## Engine contracts for worlds (0.1.0)

One exclusive engine contract, routed by world ([ADR 0107](../adr/0107-the-world-engine-contracts.md)):

| Contract | What it does | First-party provider |
|---|---|---|
| `orewyn:world-gen/api` | `statuses`, `generate`, `spawn`, `dimension-types` | `orewyn:flat`, `vanilla:overworld`, `test:flat` |

A world names its generator, storage and lighting in its config ([guide](../guides/worlds.md)). Only a generator can be a plugin. Storage and lighting are built in ([ADR i1169](../adr/i1169-storage-is-not-a-plugin-contract.md), [ADR i1175](../adr/i1175-only-generation-is-a-plugin-engine-contract.md)): the storages implement the trait `orewyn::model::world_storage::WorldStorage` ([ADR i1174](../adr/i1174-world-storage-lives-in-the-instance.md)), and `vanilla:lighting` implements `orewyn::model::lighting::Lighting` ([ADR i1178](../adr/i1178-lighting-and-upgrade-traits-live-in-the-instance.md)). The chunks of a WebAssembly generator travel as bytes in the formats of `orewyn_shared::world::codec`; a native generator implements the trait in `orewyn_shared::world::provider` and skips the bytes.

## Lighting (0.1.0)

`vanilla:lighting` is the module `orewyn::vanilla::light` ([ADR 0112](../adr/0112-the-vanilla-light-engine-and-its-oracle.md)). It lights a chunk once, from the chunk and its eight neighbours at `features` or higher, beside the ticks after `features`. Chunks that come from storage with light keep it; chunks without light are lit. Vanilla leaves sky light out of a save where it can derive it, so in a dimension with sky light `vanilla:anvil` reads a missing layer above the highest stored one as full sky light, and one below it in an empty chunk section as a copy of the lowest layer of the section above (the void under the islands of the End). A block that emits light is a source of block light. Each step into a block takes away `max(1, dampening)`, and two block faces that together cover the whole square stop light. Sky light is 15 in each column from its lowest source upwards and spreads from there. The engine finds the fixed point of these rules, so it gives vanilla's levels without vanilla's queue, and a Java oracle that lights random worlds with the vanilla engine checks it, as does the light parity check on recorded chunks of all three dimensions ([ADR 0380](../adr/0380-light-reference-and-spawn-on-finished-chunks.md)). A block change updates the stored light ([below](#light-after-a-block-change-021)).

## Light after a block change (0.2.1)

At the end of a tick the kernel gives the lighting provider the tick's changed positions and the chunks around them, and sends each client the light sections that differ ([ADR 0550](../adr/0550-block-changes-update-light-with-queues.md)). `vanilla:lighting` takes away the light that may have come through a changed cell and spreads the light around it again, with vanilla's decrease and increase queues, so an edit costs as much as the light it changes. At the edge of the loaded chunks, and for a chunk with more than 512 changes in a tick, whole chunks are lit again instead, at most nine a tick.

## Block entities

A generator gives each block that has a block entity vanilla's data for a new one, which `extract-data` records from the server's own classes, and features fill it: the loot table and seed of a chest, the mob of a spawner, the bees of a nest, the exit of an end gateway ([ADR 0340](../adr/0340-block-entity-data-is-a-typed-value-until-storage-encodes-it.md)). The chunk saves it. The chunk packet names its type and carries what vanilla's `getUpdateTag` sends, so a loot table never reaches a client ([ADR 0341](../adr/0341-what-a-client-sees-of-a-block-entity.md)).

## Block changes (0.2.1)

A client digs and places in creative and survival mode (the `game-mode` key of its world, else the `gamemode` key for a new player, `survival` by default). The kernel checks the mode, the reach and, in survival, the break time of the empty hand, and writes through one path that players and neighbour updates share ([ADR 0195](../adr/0195-block-changes-apply-in-the-kernel.md)). A write queues a neighbour update for the six neighbours and then a shape update for each, in vanilla's orders, depth first, at most 1,000,000 in one chain. A changed chunk is saved by the schedule of the chunk loader, and each client that has it gets the changed blocks, batched for each chunk section.

Command, structure, jigsaw and test blocks are placed and broken only by a creative player of operator level 2 or more, as in vanilla; plugins write them freely.

The screens of test blocks and test instance blocks write their block entities under vanilla's keys, and a test instance block places its structure one block up and one south and runs it there as vanilla's game test framework does, with the entities of the structure, after it has taken every entity but the players out of the box. It knows vanilla's `minecraft:always_pass` and the block based tests of the data packs in the default world's folder, whose test blocks give and take redstone signals ([ADR i0895](../adr/i0895-block-based-tests-are-read-from-the-world-folder.md)). `/test` sets and runs the same blocks, one at a time ([ADR i1023](../adr/i1023-the-test-command-runs-one-test-at-a-time.md)).

What a block does is the job of its behaviour provider ([ADR 0208](../adr/0208-the-block-behaviour-contract.md)); a provider whose blocks change the world from inside a hook, such as redstone, also gives the kernel live hooks ([ADR i0234](../adr/i0234-redstone-runs-inside-the-kernel-writer.md)); `vanilla:blocks` is the module `orewyn::vanilla::blocks`, and its `coverage.txt` names, for every class of block, its family and the milestone that adds missing behaviour.

Block cases that vanilla recorded check these rules: each is played on an instance by a test client, which must see vanilla's blocks after every step ([ADR 0520](../adr/0520-block-cases-are-recorded-from-vanilla.md), [the cases](../../crates/orewyn/src/vanilla/README.md#block-cases)). A click opens and closes doors, trapdoors and fence gates, but not iron ones. A click places a command block for a player who is not an operator.

Plugins set blocks with `host:blocks/write`, at most 32768 for each plugin and tick ([ADR 0197](../adr/0197-plugin-block-writes-are-bounded-batches.md)).

Not built: block entities of placed or written blocks, drops, tools, the off hand, splitting a large batch over ticks in the SDK.

A click that changes the held item's components, such as washing in a cauldron, gives the block provider only the facts it asks about (`ItemFacts`) and gets the change back by name (`ItemEdit`); the storage format applies it ([ADR i0711](../adr/i0711-blocks-edit-items-by-name.md)). A click can also feed the player and drop items from the block, which a cake and a full composter do ([ADR i0712](../adr/i0712-a-click-can-feed-and-drop-items.md)).

A geyser of potent sulfur waits by scheduled block ticks, and the kernel looks for its gas around the players who stand in water ([ADR i0713](../adr/i0713-geysers-wait-by-block-ticks.md)). The client lifts its own player, so the instance sends it only the state and the block event.

### Redstone ore

Redstone ore and deepslate redstone ore light when a player hits them at the start of a survival dig, clicks them, or walks on them without sneaking, and a random tick puts them out. The touch is a live hook of `vanilla:redstone`, so with that plugin off they stay dark; the random tick is `vanilla:blocks` ([ADR i0684](../adr/i0684-redstone-ore-lights-through-the-live-hooks.md)).

Not built: other entities that step on the ore, and a click with a held item that is no block also uses the item.

## Sounds and block effects

Players hear and see what others do to blocks ([ADR 0696](../adr/0696-sounds-and-block-effects-are-cues.md)). The kernel sends `sound`, `level_event` and `block_event` packets at the end of the tick, after the changed blocks. A sound of volume 1 or less carries 16 blocks and a louder one 16 times its volume; level and block events carry 64 blocks, a particle 32, and an end portal that opens is heard everywhere, unless the game rule `global_sound_events` of its world is off. The client that placed, broke or used a block has played its own sound, so it gets none back; level and block events go to it too. Where vanilla picks a random pitch (doors, trapdoors, fence gates, container lids, flint and steel, fire charges, water that boils away), the kernel rolls it once for all who hear it.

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
| An eye goes into an end portal frame, or the portal opens | Level events 1503 and 1038 |
| A player goes through a portal | Level event 1032, to that player alone |

Plugins play and stop sounds of their own through `host:display` ([ADR i0439](../adr/i0439-plugin-sounds.md)). These go to the one player the plugin names, whatever the distance, and the client fades a sound from a place as vanilla does.

A piston plays its sound when it extends or retracts, and the clients move its arm from the block event.

Not built: note blocks and dispensers, steps and hits, and the smoke of water that boils away.

## Ticks (0.2.3, [ADR 0281](../adr/0281-scheduled-and-random-ticks.md))

Each tick, in the chunks within the simulation distance of a player, the kernel runs the scheduled block ticks that are due, then random ticks. A test can freeze both and run one tick at a time.

- Scheduled ticks run in vanilla's order: due tick, priority, order added. One tick waits for each position and block, and a tick whose block is gone is dropped. They are saved in chunk data, and those of a vanilla save run in orewyn.
- Fluid ticks run after block ticks, from their own queue. A tick or a use of an item can set blocks, ask for more ticks, let blocks fall and offer changes that plugins cancel ([ADR 0510](../adr/0510-block-events-and-fluid-ticks.md)).
- Random ticks pick `random_tick_speed` positions ([game rules](world-rules.md#game-rules)) in each chunk section that has a block that ticks randomly, from a seed of the world, the chunk and the tick.
- A block behaviour provider says which of its blocks want ticks and what a tick does. In `vanilla:blocks`, water and lava flow, mix and waterlog, buckets fill and empty, sponges soak up water and bubble columns form, as in vanilla ([ADR 0511](../adr/0511-vanilla-water-and-lava.md)).
- A block behaviour provider says which of its blocks want ticks and what a tick does. In `vanilla:blocks` the blocks that fall and fire do too.
- `vanilla:blocks` grows and decays ([ADR 0530](../adr/0530-growth-and-decay.md)): crops, stems, saplings and propagules (with the tree features of world generation), sugar cane, cactus, bamboo, kelp and vines, berries, cocoa and nether wart, farmland moisture, grass, mycelium, nylium and mushrooms, leaf decay, ice and snow melting, copper ageing, amethyst, and the cracking of eggs. Not yet: hatching, the loot of decayed leaves, and rain on farmland.
- `vanilla:blocks` has fire and soul fire: flames age, spread, burn blocks away and die by vanilla's rules, lava sets fire by random ticks, flint and steel and fire charges light fire, campfires and candles, and an empty hand puts a candle out. A burnt block is an `orewyn:block/burn` change and a new flame an `orewyn:block/ignite` change. Fire that burns TNT primes it. There is no difficulty or rain yet, and `fire_spread_radius_around_player` only stops fire at 0 ([ADR 0611](../adr/0611-fire-follows-vanilla-rules.md)).
- Falling blocks move after the random ticks, in the same chunks. A client gets each one as an entity and moves it itself; it is saved with its chunk as vanilla's `minecraft:falling_block` ([ADR 0630](../adr/0630-falling-blocks.md)). A block that cannot be placed where it arrives is lost: it drops no item yet.

## Signs

`kernel::blocks::sign` does what vanilla's `SignBlock` and `SignBlockEntity` do. The kernel reads and changes the block entity through `SignFormat`, so it reads no NBT. It opens the editor after the blocks of the tick are sent, keeps one open editor for each player, and takes a `sign_update` only for the sign that this player's editor is on, while the player is near it ([ADR i1092](../adr/i1092-the-kernel-grants-the-sign-editor.md)). A click first acts on the face's `run_command`, `show_dialog` and `custom` click events, only if the block entity has `allow_op_features`. Commands run with a source that is silent, of level 2 and at the middle of the sign; the kernel runs the built-in ones at once and raises the others, and `custom` clicks, as events for plugins ([ADR i1129](../adr/i1129-signs-reach-plugins.md)).

## Beacons and conduits

Both are ticked by `kernel::beacons`, as vanilla's block entities tick ([ADR i0413](../adr/i0413-beacons-and-conduits-are-sources-of-a-world.md)). A world keeps their places, so a tick costs what exists of them. Every 80 ticks a beacon checks its beam (nothing above it that takes 15 light levels, but bedrock; a world without `lighting` lets every beam pass), counts its pyramid and gives its powers. Every 40 ticks a conduit checks its water and frame and gives Conduit Power within 16 blocks for each 7 frame blocks.

The beacon's screen has one payment slot, which keeps an iron, gold or netherite ingot, a diamond or an emerald until a choice of powers takes it; what is left there is dropped when the screen closes. The powers and the layers are saved in the block entity under vanilla's keys, so the world opens in vanilla. The frame, base and payment blocks are vanilla's lists and not read from data packs.

## Brewing stands

The recipes are the `minecraft:brewing` recipes of the data, read with the other recipes ([ADR i0250](../adr/i0250-brewing-stands-follow-the-furnace.md)). A stand with something to do is ticked by the kernel as a furnace is: blaze powder gives 20 brews, a brew takes 400 ticks and stops when the ingredient is swapped or no bottle takes it, and the `has_bottle` states of the block follow the three bottle slots. The block entity keeps `BrewTime` and `Fuel`, so a brew goes on after a restart. Hoppers put the ingredient in from above and bottles and fuel from the sides, and take the bottles out from below.

## Explosions and TNT

The kernel has one explosion service ([ADR i0202](../adr/i0202-explosions.md)). An explosion finds its blocks with rays as vanilla does, hurts and pushes what is near by the part of it that the center sees, then takes the blocks in a random order. A block's loot drops, decayed under the `tnt_explosion_drop_decay` rule, unless `block_drops` is off; containers spill. Each block is an `orewyn:block/explode` change that a plugin can cancel; a watched block goes one tick later. Players take the damage through `orewyn:player/damage`, so a cancelled block event does not protect them.

TNT is primed by a redstone signal, flint and steel, a fire charge, fire that burns it, and another explosion, which gives it a short fuse of 10 to 29 ticks in place of 80. The [TNT minecart](redstone.md#minecarts) explodes through the same service. With the `tnt_explodes` rule off, TNT is not primed. Primed TNT moves with the falling blocks and is saved with its chunk as vanilla's `minecraft:tnt`.

Not built: dispensers, flaming arrows, priming `unstable` TNT by breaking it, blast protection against the knockback, destroying armour stands and item frames, netherite items that survive, and pistons or water that push primed TNT. Only players and [minecarts](redstone.md#minecarts) take damage, and every other entity but a dropped item or an experience orb is pushed as if it had a player's size.

### End crystals

A player places a crystal on obsidian or bedrock that has air above and nothing in the way, and each spike of a new End carries one above its fire ([ADR i1279](../adr/i1279-end-crystals.md)). A hand, an arrow, a trident, anything thrown or a charge takes a crystal away and sets off an explosion of radius 6 where it stood. An explosion that reaches a crystal takes it away without a second one. A crystal is saved as vanilla's `minecraft:end_crystal`, with `ShowBottom` and `beam_target`; a beam shows where saved data gives it a target.

Not yet as in vanilla: loose items and orbs do not keep a crystal from being placed, a placed block may overlap one, mobs' blows and fire leave it alone, and no fire is relit under it. The dragon does not heal from it (0.3.6).

## Loading chunks (0.1.0, [ADR 0115](../adr/0115-chunk-loading-tickets-and-pool-jobs.md))

- Players hold tickets for the square of `worlds.view-distance` chunks around them. The kernel expands tickets into the chunks that generation steps read, from the generator's plan.
- Generation and lighting run beside the ticks, on `tick.generation-threads` threads of their own ([ADR i1505](../adr/i1505-chunks-are-made-beside-the-ticks.md)). A tick applies the steps that have finished, in chunk position order, and hands out the ones that are ready, nearest to a player first; it waits for neither. A step depends only on what it reads, so the number of threads and the load change when a chunk is ready and never what is in it. A chunk that changed or left while its step ran drops the result.
- Loading and saving are pool jobs that the tick waits for.
- A chunk is read from storage first and generated from the status it has. A chunk with no ticket for `worlds.unload-delay` ticks is saved if it changed and unloaded. Saves run every `worlds.save-interval` ticks and at shutdown.
- A world with `read-only = true` is opened through `open-read-only` and never saved. A chunk that changed stays in memory until the instance stops; the others unload as usual ([ADR 0450](../adr/0450-read-only-worlds.md)).
- The kernel counts the tickets of each chunk and queues the chunks that have work, so a tick costs what changed and not what is loaded. The queries and the client streams get only the chunks that became ready or unloaded ([ADR 0160](../adr/0160-ticks-cost-what-changed.md)).

### Generators that are plugins ([ADR 0131](../adr/0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md))

A world's `generator` is a native provider linked into the server, or else a plugin ID. For a plugin the server makes an `orewyn::plugin::host::WasmGenerator`, which implements `WorldGenerator` over the contract and the bytes of `orewyn_shared::world::codec`; the host binds it to the registry once the plugins have loaded and refuses to start if the plugin does not provide `orewyn:world-gen/api`. `orewyn_shared::world` is `no_std` and the SDK re-exports it as `orewyn::chunks`, so the plugin works on the same chunk model as a native generator. Each pool worker that generates at once gets its own copy of the plugin, unless the plugin has state hooks ([ADR 0400](../adr/0400-a-generator-copy-for-each-worker.md)); `test:flat` is the reference.

## Saving and exporting from plugins ([ADR 0631](../adr/0631-exporting-and-writing-worlds.md))

`host:storage/write` lets a plugin save a persistent world now, set blocks in stored chunks that are not loaded, and export a world as `anvil`, `polar`, `slime` or `schem`. An export reads the stored chunks with the loaded ones over them and runs beside the tick.

## Templates and copies (0.1.3)

A template is a named, read-only world, declared by the admin in config and opened read-only by its storage ([ADR 0223](../adr/0223-templates-in-config-and-read-only-storage.md)). A temporary world can be created from it: a copy.

- A copy shares the template's chunk objects. The first write to a chunk copies only that chunk ([ADR 0224](../adr/0224-copy-on-write-chunks.md)). Memory per copy is the written chunks plus a fixed cost for each loaded chunk.
- A chunk of a copy comes from its own changes, then the template, then the generator. Without a generator, a chunk outside the template is empty.
- A copy never saves. `reset` drops its changes; `save-template` writes it as a new template ([ADR 0225](../adr/0225-saving-a-copy-as-a-template.md)), in the format of the template that it came from ([ADR 0662](../adr/0662-templates-in-every-storage-format.md)).
- The format of a template is the storage that it names: Anvil, or a whole-world format such as Polar. The kernel knows no format.
- Blocks of a copy change as in every world: by players and by `host:blocks/write` ([ADR 0197](../adr/0197-plugin-block-writes-are-bounded-batches.md)). A plugin write to a temporary world also loads the chunks that it needs, and waits for the generator where a chunk is not finished ([ADR 0693](../adr/0693-writes-to-unloaded-chunks-of-temporary-worlds.md)).
- The edge builds the packet of a shared chunk once for all its viewers ([ADR 0150](../adr/0150-libdeflate-and-batched-writes.md)).

## Chunk tickets ([ADR i0415](../adr/i0415-chunk-tickets.md))

A ticket keeps chunks loaded and ticking with no player near them. `/forceload` holds one until it is removed, a player who comes out of a portal leaves one for 300 ticks, and a thrown ender pearl renews one of 40 ticks in the chunk it is in on every tick of its flight, so that it lands also where no player is near. A plugin holds its own with `keep-chunk`, at most 256, until it releases it or is disabled; it is not saved ([ADR i0521](../adr/i0521-world-and-chunk-events.md)).

| Ticket | Loaded around its chunk | Scheduled ticks | Random ticks |
|---|---|---|---|
| Forced | 2 | 1 | The chunk itself |
| Portal | 3 | 2 | 1 |
| Ender pearl | 2 | 1 | The chunk itself |
| Plugin | 2 | 1 | The chunk itself |

Distances are in chunks, as vanilla's ticket levels give them. The ticking chunks also count for [regions](../glossary.md), so dropped items and region plugins run there. Each dimension of a save keeps its tickets in `data/minecraft/chunk_tickets.dat`, as vanilla does: written when `/forceload` or a portal changes them, at shutdown, and every 6000 ticks while a portal ticket counts down. The ticket of an ender pearl is not saved, as in vanilla.

## Pre-generation ([ADR i0431](../adr/i0431-pregeneration.md))

`pregenerate` asks for the chunks of a rectangle in bands of 16 rows, 64 at a time, with the same pins as a held write, queued behind the views of players. A chunk that reached `full` is let go and leaves memory 40 ticks later. The count of the chunks done, in that order, is recorded in `pregenerate-file` right after a save of the world, so a restart goes on from chunks that storage holds.

## Portals (0.2.3, [ADR 0622](../adr/0622-portals-travel-in-the-kernel.md))

Worlds with the same `storage` and `path` are the dimensions of one save, and their portals link them: overworld with Nether, overworld with End. An overworld can name other worlds with `nether` and `end`, and the way back is the same link reversed. A fire in an obsidian frame of 2 by 3 to 21 by 21 fills it with portal blocks. A player in survival travels after 80 ticks in the portal, in creative at once. The destination is loaded first; then the nearest portal within 16 blocks of the scaled position in the Nether, or 128 in the overworld, is used, and without one a portal is built as vanilla builds it. Loaded chunks are searched as they are, the others through the storage's [points of interest](#entity-and-point-of-interest-files-adr-0221). Twelve eyes of ender in a ring of frames open an end portal. It leads to the obsidian platform at 100, 49, 0 of the End, and an end portal there leads back to the spawn point.

Not as vanilla: a player that joins inside a portal has no cooldown, an End arrival shows no credits and there are no beds to return to, only players travel. A plugin can cancel a travel or change its target with `orewyn:player/portal` ([ADR 0674](../adr/0674-plugins-decide-portal-travel.md)); a travel that a plugin watches starts one tick later than in vanilla.

## Entity and point of interest files ([ADR 0221](../adr/0221-entity-and-poi-files-and-the-coverage-table.md))

Each dimension has, beside `region/`, the region files `entities/` and `poi/` in the same container format. `orewyn::storage::anvil` reads and writes both. An entity keeps every field that orewyn does not type, so saving never drops data, and a save writes an entry only if it differs from the stored one. Entity data from 1.18 on is upgraded as its chunk loads ([ADR i0191](../adr/i0191-entity-data-is-upgraded-as-it-loads.md)). Falling blocks, primed TNT, minecarts and the placed entities are chunk data. Mobs, dropped items, experience orbs, arrows, tridents, thrown things ([ADR i1124](../adr/i1124-shots-are-saved-with-their-chunk.md)) and the entities of plugins are entities of the store that are saved with their chunk ([ADR i1036](../adr/i1036-entities-are-saved-with-their-chunk.md)): the kernel writes them into the chunk before a save or an unload, and takes them up when the chunk loads. A chunk that is not loaded and has an entity in it loads for that, so that it can be saved ([ADR i1125](../adr/i1125-entities-load-the-chunk-they-are-in.md)). A mob of a vanilla world shows the colour, variant and name of its NBT, which `vanilla:anvil` reads ([ADR i1123](../adr/i1123-loaded-mobs-show-their-looks.md)). Its display and interaction entities are run too, and show their saved looks ([ADR i1126](../adr/i1126-loaded-displays-are-shown.md)). Every other entity is kept as it is.

Armour stands, item frames, glow item frames, paintings and [end crystals](#end-crystals) are chunk data in `Chunk::placed`, as block entities are ([ADR i0190](../adr/i0190-placed-entities-live-in-their-chunk.md)). They load from the entity files with their chunk, are saved with it and are copied with it. Each keeps its original NBT, which is written back verbatim. While the chunk is loaded, tracking gives each a client-visible ID.

A player places them as in vanilla: on the same faces, with the same need for support and room. A painting gets a variant picked at random among the largest placeable ones that fit, from the facts in `data/vanilla`. Not yet as in vanilla:

- Support is judged by whole cubes, not by collision shapes.
- An armour stand does not fall, and does not rest on slabs.
- A hanging entity is not popped off when its support goes.
- A stand is not broken, gives up its pieces from the head down and not by the height of the click, and does not swap one piece for another. A player can put an item in a frame, turn and take it, dress an empty slot of a stand and empty it, and break frames and paintings ([ADR i1601](../adr/i1601-acts-on-entities-and-projectiles-are-held-back.md)).
- The `entity_data` and `custom_name` components of the item are not applied.
- A plugin lists them, with the minecarts and boats, by place (`host:entities/read.placed`), turns and dresses a stand and changes the item of a frame, each named by its UUID ([ADR i1367](../adr/i1367-plugins-name-placed-entities-by-uuid.md)). It cannot change a painting, an end crystal, a cart or a boat. It can store values on one of the placed entities by its UUID ([ADR i1140](../adr/i1140-entities-are-named-by-uuid-for-stored-data.md)).
- Leash knots come with leashing ([ADR i0625](../adr/i0625-leash-knots-come-with-leashing.md)).

A point of interest is a block that is looked up by type, with a number of tickets to claim ([ADR i0228](../adr/i0228-one-index-of-points-of-interest.md)). The kernel has one index of them. For the chunks in memory, `WorldChunks::points_within` finds the points of some types in a square around a block, by whether their tickets are free or taken, and `claim_point` and `release_point` change a claim at once. A search of the whole world, as for a portal or `locate poi`, also reads the `poi/` files of the other chunks. The points follow the blocks: a point whose block goes loses its claims. Claims are saved as vanilla's `free_tickets`. Plugins cannot query the index yet.

## World storage

Each world has one storage, built into the instance. The default is `vanilla:anvil`.

| Format | Description | Use | Milestone |
|---|---|---|---|
| Anvil | Standard Java region files (.mca) | Default. Standard Java worlds. | 0.1.0 |
| Polar | Compact format, loaded into memory | Minigame templates | 0.8.0 |
| Slime | Compact format, loaded into memory | Minigame templates | 0.8.1 |
| Linear | Compressed region files | Large survival worlds | 0.8.2 |
| Bedrock LevelDB | Bedrock world format | Bedrock worlds | After v1 |
| Database | Chunks in a database | Sharding | After v1 |

- The core chunk model is independent of format. Storages convert to and from it.
- A separate world-upgrade foundation upgrades old Anvil data (by DataVersion) before load. Anvil support does not include upgrades.

## The upgrade foundation (0.1.4)

The storages call the upgrade through the typed trait `WorldUpgrader` ([ADR 0142](../adr/0142-the-world-upgrade-contract.md)). A plugin cannot replace it: it is not a contract ([ADR i1175](../adr/i1175-only-generation-is-a-plugin-engine-contract.md)). `vanilla:upgrade` is the module `orewyn::storage::upgrade`: one fixer for each DataVersion step from 1.18 ([ADR 0143](../adr/0143-1-18-is-the-oldest-version-that-is-upgraded.md)), with rename tables that orewyn writes ([ADR 0144](../adr/0144-rename-tables-are-written-by-orewyn.md)). Unknown keys pass through, and a failing step names the DataVersion and the key.

`vanilla:anvil` calls it when it opens an older world (`level.dat` and the folder layout) and when it loads an older chunk or entity chunk. As vanilla does on load, it then makes the biomes of each block from the 4x4x4 biomes and the world seed, builds missing heightmaps, and has the chunk lit again. Originals are kept in a backup ([ADR 0145](../adr/0145-the-upgrade-backup-and-the-old-folder-layout.md)). The known differences from vanilla are in [ADR 0146](../adr/0146-where-an-upgraded-world-differs-from-vanillas.md).

## Blending with old chunks ([ADR i0422](../adr/i0422-blending-with-old-chunks.md))

The upgrade marks each chunk that an older version generated with vanilla's `blending_data`. `vanilla:overworld` reads those chunks through `OldChunks::old_chunk` and blends the new terrain within 7 chunks of them, as vanilla does: the surface and the density follow the old terrain, old biomes reach a little into new chunks, and carvers keep away from old blocks. Old chunks are never generated again. A chunk that the old version left half made keeps its terrain, gets the features it never had, and its fluids and leaves next to new terrain are ticked. The surface heights of old chunks are saved in their `blending_data`, so digging the edge of an old chunk does not change how later chunks meet it.

Planned build order: the chunk model, generation contract, storage and lighting, the vanilla overworld and Anvil in [0.1.0](../milestones/0.1.0.md); the Nether in [0.1.1](../milestones/0.1.1.md); the End in [0.1.2](../milestones/0.1.2.md); templates and copy-on-write temporary worlds in [0.1.3](../milestones/0.1.3.md); the upgrade foundation, from 1.18 on, in [0.1.4](../milestones/0.1.4.md); structures in [0.1.5](../milestones/0.1.5.md).

## Linear region files ([ADR 0695](../adr/0695-linear-region-files.md))

`linear:storage` is `vanilla:anvil` with `r.<x>.<z>.linear` in place of `region/r.<x>.<z>.mca`. Everything else of the world folder is as Anvil has it. Behind both is the trait `orewyn::storage::anvil::RegionContainer`. A Linear file is rewritten whole, to a temporary file that is renamed, so a kill leaves the old one. An open region keeps its chunks compressed in buckets of 16, and only changed buckets are compressed again.

## Whole-world formats

`orewyn::storage` holds the formats that keep a world in one file ([ADR 0190](../adr/0190-the-storage-crate-and-the-converter.md)): the file is read into memory when the world opens and written whole, atomically, on each save.

`slime:storage` is Slime ([ADR 0192](../adr/0192-the-slime-format.md)): versions 12 and 13 are read and 13 is written, and data of an older Minecraft, back to 1.18, is upgraded as it is read ([ADR i0306](../adr/i0306-slime-maps-of-older-minecraft.md)). Chunks go through `orewyn::storage::anvil`'s chunk NBT converter. Entities, POI, scheduled ticks, custom data and parts behind unknown flags travel in the chunk's opaque part; `vanilla:anvil` keeps entities and POI in their own region files. Both directions are tested against the tool's own library ([ADR i0305](../adr/i0305-the-slime-format-checked-against-the-tool.md)).

### Polar (0.8.0, [ADR 0191](../adr/0191-the-polar-storage.md))

`polar:storage` is in the crate `orewyn::storage`. It reads Polar versions 1 to 8 and writes version 8, as the reference implementation of Hollow Cube does at commit `12568e87`. The whole world is one file: it is decoded into memory when the world opens and written whole, to a temporary file that is renamed, when chunks are saved. Chunks that are not finished are not written. Unknown block states and biomes, a newer version, data from before 1.18 and a file with another height than the world's dimension type are refused. Lengths are limited (64 Ki chunks, 512 MiB of world data).

#### Numbers

441 finished chunks of `vanilla:overworld` (seed 1, lit), the same chunks in both formats, release build, on a 4 core virtual machine that was busy with other work, three runs:

| | `vanilla:anvil` | `polar:storage` |
|---|---|---|
| Size | 2.35 MB | 1.21 MB |
| Open and load all chunks | 534 to 565 ms | 225 to 234 ms |
| Save all chunks | 1.03 s | 84 to 109 ms |
| Resident memory with all chunks loaded | 9.6 MiB | 9.9 to 10.1 MiB |

The Anvil save compresses each chunk with zlib and syncs the region file after each one; the Polar save is one zstd pass and one file sync. To measure a world of your own, convert it to each format and run `cargo run --release -p orewyn --example storage_bench -- <storage> <path> [copy-to]`.

## World rules

Game rules, weather, sleeping and the world border: [world-rules.md](world-rules.md).
## Structures (0.1.5, in progress)

`vanilla:overworld`, `vanilla:nether` and `vanilla:end` place vanilla's structures for the seed. Every vanilla structure type builds its blocks. What a world with structures does today:

1. **Starts.** `orewyn::vanilla::worldgen::structure::WorldStructures` answers which structures start in a chunk: the placements of all structure sets (random spread, concentric rings, exclusion zones, frequency reducers), the weighted choice within a set, the generation point of each type and the biome test there. A dimension tries only the sets that have a biome it can give ([ADR 0350](../adr/0350-structure-starts-in-the-nether-and-the-end.md)). Jigsaw structures, bastion remnants among them, are assembled into pieces; mineshafts have piece boxes ([ADR 0167](../adr/0167-structure-starts-and-templates.md)).
2. **Terrain adaptation.** The starts up to 8 chunks away that reach a chunk shape its noise step (`beard_thin`, `beard_box`, `bury`, `encapsulate`).
3. **Chunk data.** `structures.starts` and `structures.References` are written for jigsaw structures, fortresses, nether fossils, woodland mansions, end cities, temples, swamp huts, igloos and ruined portals ([ADR 0420](../adr/0420-what-a-saved-fortress-piece-says.md), [ADR 0168](../adr/0168-structure-data-in-chunks-and-the-lookup.md)).
4. **Lookup.** `WorldStructures::nearest` is vanilla's `/locate` search. It asks each candidate chunk only whether the structure can start there, and rules most chunks out by their climate without a terrain height ([ADR 0215](../adr/0215-a-structure-search-asks-for-a-start-point.md)). Plugins call it through `host:structures/query`: the search runs on a thread of its own and the answer arrives in a later tick ([ADR 0390](../adr/0390-structure-searches-run-beside-the-tick.md)). `host:images/render` draws a picture of the loaded chunks on a thread of its own in the same way ([ADR 0660](../adr/0660-plugins-render-pictures-beside-the-tick.md)).

Decoration calls each start's pieces at their generation step, before that step's features, through one piece interface ([ADR 0330](../adr/0330-one-piece-interface-for-all-structures.md)). Jigsaw pieces place their templates with the same placement as the template features ([ADR 0331](../adr/0331-one-template-placement-for-features-and-structures.md)). Woodland mansions and end cities are one template piece for each room, wall or tower, with vanilla's shape updates ([ADR 0430](../adr/0430-template-pieces-and-their-shape-updates.md)). Igloos and ruined portals are such pieces too, moved, weathered and overgrown by their type ([ADR 0451](../adr/0451-template-types-move-weather-and-grow-their-piece.md)). The height that a temple, a hut or an igloo settles on is kept in the chunks it meets ([ADR 0452](../adr/0452-a-piece-keeps-its-settled-height-in-the-chunks.md)). The witch and the cat of a swamp hut are dropped, as milestone 0.1.5 decides.

The `structures` world key turns all of it off ([worlds guide](../guides/worlds.md#configure-worlds)). Strongholds and mineshafts place their blocks, loot chests and spawners and save their pieces ([ADR 0410](../adr/0410-strongholds-and-mineshafts.md)); a mineshaft's chest minecarts are spawned with their loot table and seed ([ADR i0762](../adr/i0762-mineshaft-chest-minecarts.md)). Woodland mansions and end cities do the same; an end city ship hangs the item frame with its elytra ([ADR i0193](../adr/i0193-one-list-of-structure-entities.md)). The armour stands of structure templates, which only a taiga village armoury has, are placed with their pose and equipment ([ADR i0882](../adr/i0882-template-armour-stands.md)); the mobs of templates and the mobs they spawn (evokers, vindicators, allays, shulkers) are not spawned. Ocean monuments, ocean ruins, shipwrecks and buried treasure place their blocks too, without their elder guardians and drowned ([ADR 0440](../adr/0440-the-ocean-structures.md)).

## Sharding

Sharding is an optional foundation. It is not in v1 and it is off by default. The core API includes its rules from v1, so plugins at world or region scope need no change when sharding arrives.

Rules in the core API from v1:

- Instance-scope state stays on one instance. A sharded world needs its plugins at world or region scope, or their state in components and cluster services.
- An effect across a region border is a message. It arrives at the next tick.
- All component data is serialisable.

The sharding foundation adds:

- A region owner on another game instance, and a network transport.
- Fixed shard borders.
- Border handover: the proxy changes the game instance for the player. The client does not see the change, because the proxy holds the client view.
- Entity copies near borders, so players see across the border.
- Database storage for worlds, and cluster services for shared state.

Without sharding, one owner holds all regions. Messages stay in memory. There is no network hop.
