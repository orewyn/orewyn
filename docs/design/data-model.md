# Data model and determinism

## Data model

Game state is in a custom store with an ECS shape (entity, component, system). It is not a general ECS library.

- An entity is a stable 64-bit ID. The ID does not change when the entity moves to another region, world or instance.
- Components are plain data with a fixed layout, in one array for each type. Plugins can define component types at run time. Each type defined by a plugin has a schema version (a positive integer, `version` in its manifest, default 1) and a layout (its row size). A reload that changes the layout needs a higher version and a migration; the host refuses a lower version and a layout change without a higher one ([ADR-0063](../adr/ADR-0063-component-versions-and-the-reader-rule.md)).
- Systems iterate in stable entity-ID order.
- Each region owns a partition of the store.
- Blocks are not entities. Blocks are in paletted chunk sections. Block entities (chests, signs) are entities with a block position.

## Data access

The [instance plugins milestone](../milestones/instance-plugins.md) implements this design. Where it differs from the proposal, the text says so.

WebAssembly components share no memory with the host. The canonical ABI copies a list of records one element at a time. Thus plugins do not read host data directly.

1. Each plugin declares static queries in its manifest: components to read, components to write, filter.
2. Before the plugin call, the host packs matching rows of the published view into columns of fixed-layout data. Each column is one `list<u8>`, copied with one memcpy.
3. Rows arrive in stable entity-ID order.
4. The guest SDK gives typed, zero-copy slices over the columns.
5. The plugin sends write columns and events when its handler makes them ([ADR-1989](../adr/ADR-1989-plugins-send-changes-when-made.md)).
6. The host checks write grants and applies the writes of a phase once, in plugin-ID order.

- The host copies a changed column only to plugins whose query matches it.
- Pathfinding, collision and block queries are native host services. They work on batches.
- Plugin copies use pooled instance allocation and small stacks, to limit memory.

## What plugins read

The kernel publishes a view of what plugins read: blocks and block entities, players, entities and their components, stored values and the settings of the worlds ([ADR-0578](../adr/ADR-0578-plugins-read-a-published-view.md)). The component store is part of it: the arrays, the entities and the layout version, and the progress of players once a plugin reads it ([ADR-0668](../adr/ADR-0668-the-view-holds-the-component-store.md)). All reads of one call of a plugin come from one view. Publishing costs what changed since the last view, and a reader holds no lock that the tick takes. A plugin can keep a view (`host:views`), within `plugin-limits.view-memory-mib`. The limit counts chunks only: the containers, light, heightmaps, block entities and stored values that the newest view does not share.

The view also holds the plugin folders and the facts about the instance. What a call writes to an inventory or a container is compared with what its view shows ([ADR-0674](../adr/ADR-0674-what-the-tick-changes-is-read-from-the-view.md)).

An array that did not change is the same value in two views. The first change after a publication copies that array alone.

## Spatial grid and tracking

Both are in `orewyn::kernel` and run in every tick, after the changes of the tick ([ADR-0164](../adr/ADR-0164-spatial-grid-and-tracking.md), [ADR-0239](../adr/ADR-0239-tracking-in-the-tick.md)).

- `grid::SpatialGrid`: the positions of one world's entities in cells of 16 blocks. The entity index by section holds one for each world ([ADR-1639](../adr/ADR-1639-entities-indexed-by-section.md)). Queries: `within_box`, `nearest`, and `visit_box` for a search that allocates nothing. Results are in entity-ID order.
- `entity_tracking::Tracker`: one for each world. It takes the watchers each tick, and the entities in the columns that one of them may see ([ADR-1714](../adr/ADR-1714-a-tick-reads-only-the-entities-near-someone.md)), and reports, once for each entity, who starts to see it, its update and who loses it. Ranges and update intervals are vanilla's, one table for all types.
- Players, NPCs, falling blocks and other entities all go through the tracker. An entity that is none of the first three is changed with `EntityOp` (spawn, move, push, describe, ride, remove), and a plugin spawns its own through `host:entities`, naming each by a number; a query for a component includes such an entity, and `orewyn:world/entity-spawned` and `entity-removed` tell of each ([ADR-0265](../adr/ADR-0265-plugin-entities.md)). One spawned with `spawn-mob` has a body that the kernel hurts, leads and saves as a vanilla mob ([ADR-0560](../adr/ADR-0560-mob-bodies.md)). A plugin sets what its display and interaction entities show with `describe` ([ADR-0261](../adr/ADR-0261-display-entity-data.md)).
- A plugin hides a player, an NPC or an entity from chosen viewers: the tracker treats it as out of their view ([ADR-0363](../adr/ADR-0363-plugins-hide-entities-from-viewers.md)).
- A plugin outlines a player, an NPC or an entity for chosen viewers: the kernel resolves who sees which colour each tick, and the edge adds the glow to the entity's flags ([ADR-0383](../adr/ADR-0383-plugins-outline-entities-for-viewers.md)).
- The update of an entity is one value that every watcher gets; the edge builds its packets once.
- The viewers of a player are also told what it holds and wears, its arm swings and the cracks in the block that it mines ([ADR-0256](../adr/ADR-0256-equipment-swings-and-cracks.md)). Equipment is every filled slot at first sight and then the slots that changed; cracks reach the viewers within 32 blocks of the block.

## Placed entities

Armour stands, item frames, glow item frames and paintings are not entities of the store. They are chunk data, like block entities, in `Chunk::placed`: typed fields and the original NBT, which is written back verbatim. They load, unload, are saved and are copied with their chunk, and tracking gives each a client-visible ID while the chunk is loaded ([ADR-0262](../adr/ADR-0262-placed-entities-live-in-their-chunk.md)). Plugins do not see them.

The other entities of the store that are no player or NPC are saved with their chunk: the kernel writes them into `Chunk::entities` before a save or an unload, and takes them up when the chunk loads ([ADR-0448](../adr/ADR-0448-entities-are-saved-with-their-chunk.md)).

## Determinism

The same inputs give the same world. Tier 1 parity and deterministic replay need this.

- Simulation code does not iterate over hash maps. It uses ordered maps, or sorts by stable ID.
- Random numbers come from a seeded generator for each entity or chunk. The seed is the world seed, the ID and the tick.
- Tier 1 code matches Java behaviour exactly: `java.util.Random`, float and double rules, the Mth sine table.
- Maths functions come from libm, not from the platform library.
- WebAssembly: relaxed SIMD is off. NaN canonicalisation is off, so the bits of a NaN are those of the processor and only they can differ between machines ([ADR-0570](../adr/ADR-0570-nan-bits-are-the-processors.md)).
- Plugin messages and messages across regions apply in a fixed order.
- The number of workers changes no result: a phase on the pool gives its results in the order of its units ([ADR-0617](../adr/ADR-0617-a-test-shares-small-phases-with-the-workers.md) says how a test checks it for mobs).

Advancements and [statistics](progress.md#statistics) are player data outside the store: advancements in [`orewyn::vanilla::progress`](progress.md), statistics in `orewyn::model::statistics`.

The saved data of a player who is away is not in the store. A plugin with `host:nbt/player-read` or `player-write` reaches it by UUID. The thread that holds the player files, or the claim of the service instance, runs each call in the order asked, and a join waits for the changes or gets them ([ADR-3754](../adr/ADR-3754-plugins-read-and-change-the-data-of-players-who-are-away.md)).

## Data access

- Components are dense arrays sorted by entity ID. Each array has a data version and a layout version. Query rows come from a linear merge-walk over the arrays that the query names.
- A query is static: `read`, `write`, `with` and `without` lists in the manifest. The host defines `host:player/profile` (UUID and name) and `host:player/connection` (protocol, host, port, join time). Reading them needs `host:players/read`.
- The host packs one column for each read component and one list of handles for the rows. A column or the handle list is sent as `unchanged` when nothing changed since that plugin copy's last call. The copy keeps its last bytes (`orewyn_shared::guest::columns::Cache`). After a trap the copy is new, so the host sends everything again.
- A plugin returns write columns, one row for each row that the query had when the call was packed. The host checks each against the manifest and the store as it is then, and applies all writes once at the end of the tick, in plugin-ID order. A row whose entity is gone is left out, and the other rows apply. Writing a component that the plugin defines needs nothing more; writing another plugin's component needs `host:components/write:<component>`.
- A plugin names the entities in a query by handle ([ADR-0030](../adr/ADR-0030-handles-and-no-std-guests.md)), so it cannot forge a reference to an entity that it did not receive.
- Components defined in a manifest must start with the plugin's namespace, and a manifest that reads a component nobody defines is refused.

## Item stacks

An item stack is an item of the registry, a count, its damage and the other changed data components, kept as NBT that only storage and the edge read ([ADR-0174](../adr/ADR-0174-the-item-stack.md)). Inventories, the cursor, the ender chest and crafting grids belong to the kernel ([ADR-0175](../adr/ADR-0175-the-instance-owns-every-inventory.md)). Plugins read and change inventories and containers through `host:inventory`; their writes are compared with what they were shown ([ADR-0339](../adr/ADR-0339-plugins-change-inventories.md)). As in vanilla, a chest under a redstone conductor or a sitting cat does not open, and either half holds a large chest shut; an ender chest asks for the block above only; and a shulker box stays shut while a block, a boat or a shulker is where its lid opens to. No plugin hears `container-open` for one of these, and the click places nothing. A comparator reads nothing from a chest that a conductor or a sitting cat holds shut. A right click with armour or an elytra in a hand swaps it with what is worn, as the vanilla client does by itself; which items go on this way comes from the `equippable` component in the item data. A container's items live in its block entity ([ADR-0176](../adr/ADR-0176-items-in-the-vanilla-format.md)); burning furnaces and campfires with food are also held in memory. The edge converts the components between that NBT and the packets, and a shulker box keeps its contents as an item ([ADR-0220](../adr/ADR-0220-component-codec-on-the-packet-types.md)).

A player's experience is beside the items: level, progress and total, kept in the player data under vanilla's keys `XpLevel`, `XpP` and `XpTotal`. A furnace counts the recipes that it did, and drops them as orbs at the player who takes from its output.

A dropped item and an experience orb are entities with what they hold, their age and their pickup delay. The kernel moves them, merges item stacks that touch and lets players take what is in reach, with vanilla's delays and a lifetime of 5 minutes ([ADR-0260](../adr/ADR-0260-loose-items-and-orbs.md)). As in vanilla, an item with `PickupDelay` 32767 keeps that value: no player picks it up and it merges with nothing. An item with a negative delay keeps it too: no player picks it up, but it merges and a mob may take it. They are not saved yet.

Recipes that read the components of a stack, such as dyeing, repairing and fireworks, sit behind one trait of the model and are implemented where item NBT is read ([ADR-0217](../adr/ADR-0217-recipes-that-read-components.md)).

The recipes of the world's data packs lie over those of vanilla that a plugin turned on, by ID. The tags of both are merged once, at the start, and every reader takes them from that one table ([ADR-0708](../adr/ADR-0708-data-packs-give-what-vanilla-reloads.md), [ADR-0725](../adr/ADR-0725-the-tags-of-packs-are-resolved-once.md)). Climbing, what stops a fall, the immunities and combat traits of mobs and the tags of points of interest follow it, as in vanilla ([ADR-2314](../adr/ADR-2314-core-rules-follow-the-tags-of-packs.md)), and so do the path and spawn data ([ADR-2585](../adr/ADR-2585-path-and-spawn-data-follow-the-tags-of-packs.md)). Plugins add recipes and remove those of vanilla and of packs; the instance then builds the recipes again with every plugin's edits and swaps them in ([ADR-0344](../adr/ADR-0344-plugins-edit-recipes.md)). A plugin turns on vanilla's crafting or stonecutting recipes of the data ([ADR-0709](../adr/ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md)). The smithing table does `smithing_transform`: the base becomes the result and keeps its damage and components. `smithing_trim` sets the base's `trim` component to the recipe's pattern and the material that the addition's `provides_trim_material` component names; a base that has that trim already gives no result. Plugins can remove trim recipes and cannot add them.

## The recipe book

A player's recipe book is beside the items: the unlocked recipes, those not looked at yet, and whether each of the four books is open and filtering. The instance keeps it in the player data as vanilla's `recipeBook` compound, and keeps the names that it cannot show ([ADR-0287](../adr/ADR-0287-the-recipe-book.md)).

A recipe unlocks when a player takes what it crafted or cooked, by `recipe give`, and as the reward of an [advancement](progress.md).

A click in the book is a request. The instance checks that the recipe is unlocked and belongs to the open screen, takes the grid back into the inventory and lays the recipe out from it, or shows a ghost recipe. Plugins see it as a `player/container-click` on the first input slot, so one that cancels clicks in a container stops it too. A plugin that guards single slots of the inventory does not see which of them the recipe takes from.

## Player movement

The Java client simulates its own movement, and the instance checks it ([ADR-0150](../adr/ADR-0150-movement-validation-behind-the-movement-event.md)). Each move packet of a world with physics is checked in the apply phase against the chunks as they are then: its length, and the collision shapes on the way ([ADR-0149](../adr/ADR-0149-collision-shapes-and-vanilla-physics.md)). A refused move leaves the position as it was and teleports the client back. A chunk that is not loaded stops nothing, as in vanilla: the move still counts and its length is still checked ([ADR-0190](../adr/ADR-0190-moves-into-unloaded-chunks-count.md)).

`vanilla:physics` collides and steps up with the game's arithmetic. It also moves a player by one tick under its keys, through water, lava, ladders, ice, slime, honey, soul sand, cobwebs, powder snow, bubble columns and scaffolding, on an elytra and in creative flight, to the same bit as the vanilla game on every recorded course ([ADR-0214](../adr/ADR-0214-player-movement-in-vanilla-physics.md)). The check of a move does not simulate, so it looks at nothing of that beyond speed and collision; that is a plugin's choice. It moves the mobs that walk by one tick too, under what their AI asks of them ([ADR-0274](../adr/ADR-0274-living-entities-on-physics.md)); of those that fly or swim their own way, only the bee, the fish, the axolotl, the dolphin, the drowned, the guardians, the turtle, the frog, the tadpole and the nautiluses are moved yet. A client glides only with a glider in a worn slot that its next damage does not break. The client starts and keeps a glide by itself, so when a glide ends at a landing, or is refused, the instance sends the player its own flags and pose. Player position, rotation and game mode are saved in the vanilla player data format ([ADR-0152](../adr/ADR-0152-player-data-in-the-vanilla-format.md)). On disk, the worlds of the default world's save have vanilla's dimension names; in memory, in the cluster service and for plugins they have their world IDs ([ADR-3761](../adr/ADR-3761-a-player-file-names-the-dimensions-of-its-save.md)). The same holds for the dimension of a map and of a compass's lodestone, in player files and in chunks ([ADR-3852](../adr/ADR-3852-maps-and-compasses-name-the-dimensions-of-their-save.md)).
