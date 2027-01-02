# Redstone in parity mode

`orewyn::vanilla::redstone` is the engine of the `vanilla:redstone` plugin. It is Tier 1
([parity](parity.md)): update order, tick timing and quirks are those of vanilla 26.4.1 with the
experimental redstone variant off.

It runs in every world that loads chunks ([ADR-0279](../adr/ADR-0279-redstone-runs-inside-the-kernel-writer.md)); `[plugins] "vanilla:redstone" = false` turns it off. In a running world, players place, break and click dust, torches, repeaters, comparators, levers, buttons, lamps, doors, trapdoors, gates, pressure plates, tripwires,
targets, observers, hoppers, droppers, dispensers, the crafter, pistons and sticky pistons, the four rails, note blocks, bells, copper bulbs, trapped chests, big dripleaves, daylight detectors, lecterns, playing jukeboxes, comparators read containers and blocks with a signal of their own, and comparator
outputs are saved. Arrows and tridents hold wooden buttons down, press plates and hit targets, and other thrown things hit targets too ([ADR-0390](../adr/ADR-0390-arrows-reach-blocks-through-the-flight-and-the-touch-list.md)).
Not yet in a running world: item frames. A powered TNT is
primed and [explodes](worlds.md#explosions-and-tnt); in a world without physics it stays a block.

## Hoppers

A plugin that claims `block-entity-tick` of hoppers runs them in place of this ([ADR-0820](../adr/ADR-0820-plugins-run-block-entities.md)).

Hoppers move items as vanilla's do: one item each 8 ticks, out first and then in, from the
container above or the item entities that lie on them, and not while a signal holds them. A
full block above keeps item entities from them, except a beehive or bee nest. They use every
container, a jukebox among them, which plays the disc that goes in, whether a hopper or a player put it there
([ADR-0401](../adr/ADR-0401-a-playing-jukebox-is-kept-in-the-world.md)).
Comparators read them. The code is `kernel::inventory::transfer`
([ADR-0393](../adr/ADR-0393-one-item-transfer-module.md), which lists what it leaves out).

The cases in `tests/vanilla/transfer` are recorded like circuit cases and also watch the slots of
containers. The item sorter matches vanilla on each of 1,000 ticks.

## Droppers and dispensers

A signal at the block or above it makes a dropper or dispenser give out one item 4 ticks later,
from one of its filled slots. A dropper puts it into the container that it faces, or throws it
out. Players hear and see vanilla's level events.

A dispenser does what vanilla's behaviour of the item does, and throws out every item whose
behaviour is not built:

| Item | What happens | Where it cannot |
|---|---|---|
| Water and lava buckets, empty bucket | Pours or fills | Thrown out |
| Powder snow bucket | Places powder snow in the air in front | Thrown out |
| Glass bottle | Takes the honey of a full beehive or bee nest, else fills from any water in front, which stays | Thrown out |
| Water bottle | Turns dirt, coarse dirt and rooted dirt into mud, without splash particles; the bottle stays | Thrown out, as is every other potion |
| Shears | Cuts the combs out of a full beehive or bee nest. Else cuts the leashes of whoever is in front, else shears the mob there: wool of its colour from a sheep, the pumpkin of a snow golem, mushrooms from a bogged or from a mooshroom, which turns into a cow. They lose 1 durability | Stays, with the click of an empty one |
| Brush | Takes an armadillo scute from the grown armadillo in front and loses 16 durability | Stays, with the click of an empty one |
| Flint and steel | Lights | Stays, with the click of an empty one |
| Bone meal | Given to a block that a plugin claims it for | Kept, where no plugin claims it |
| Honeycomb | Nothing of its own: a plugin waxes the copper in front, as `fallow:copper` does | Thrown out |
| Glowstone | Nothing of its own: a plugin charges a respawn anchor, as `fallow:daylight` does | Thrown out |
| Shulker box | Is placed in front with its contents: up from a floor, else the way the dispenser faces | Stays |
| Armour stand | Stands in front, turned as the dispenser faces, with the name and `entity_data` of the item, and falls | Stays |
| Armour, elytra, mob heads, shield | Is put on the player in front whose slot for it is free, else on such an armour stand; others see it and hear it. A shield needs a stand with arms | Thrown out |
| Carved pumpkin | Where a plugin's `build` takes the head, it builds ([building](#the-wither)), as `fallow:mobs` does with golems. Else it is put on as armour | Stays |
| Wither skeleton skull | Is set on the soul sand or soil of a wither's body in front, and as the third skull makes the wither. Else it is put on as armour. A peaceful world builds none | Stays |
| Saddle, horse, wolf and nautilus armour, carpet, harness | Is put on the mob in front that takes it, as in vanilla: see below. It drops whole when that mob dies, and the mob no longer despawns | Thrown out |
| Chest | Goes onto the tamed donkey, mule or llama in front that has none | Thrown out |
| Boat or raft, with or without chest | Appears on the water in front, or in the air over water, turned as the dispenser faces | Thrown out |
| Spawn egg | Its mob appears in front, with the name, type and looks that the item gives. A named mob never despawns | Stays |
| Minecart: plain, chest, furnace, hopper, TNT, command block | Appears on the rail in front, or over the rail one block below if there is air in front | Thrown out |
| TNT | Primed TNT appears in front, unless `tnt_explodes` is off | Stays |
| Arrows, snowball, ice ball, eggs | Flies out, with vanilla's speed and scatter | Always flies |
| Splash and lingering potions, bottle o' enchanting | Flies out and bursts as a thrown one | Always flies |
| Wind charge | Flies straight out and bursts as a thrown one | Always flies |
| Fire charge | Flies out as a small fireball that speeds up. It does 5 damage to a player and sets them alight for 5 seconds. On a block it lights TNT, a campfire or a candle, and the air at the face it met; it sets off a TNT minecart | Always flies |
| Firework rocket | Flies straight the way the dispenser faces and bursts when its time is over | Always flies |

The table of items is `kernel::inventory::transfer::dispense::behaviour`, and a test holds it to
the item report of the vanilla data. A stand keeps a slot shut that its `DisabledSlots` names. The
recorded cases have no entities, so tests on a running instance cover what a dispenser puts on.
Blocks are changed by the block providers
(`BlockProvider::dispense`). A plugin that claims `dispense` of the block in front comes first, for every item ([ADR-2748](../adr/ADR-2748-plugins-say-what-a-dispenser-does-to-a-block.md)) and may refuse the dispense ([ADR-3489](../adr/ADR-3489-plugins-refuse-a-dispense.md)); entities through the store that items move by, so the simulation of
the recorded cases has none. A plugin that runs a dispenser asks the same claims with `level.ask_dispense` and `level.ask_build` ([ADR-4071](../adr/ADR-4071-a-plugin-asks-what-a-claim-does-to-its-dispenser.md)), and uses shears and a brush on the mob in front with `level.ask_mob_tool` ([ADR-4093](../adr/ADR-4093-a-plugin-asks-for-shears-and-a-brush-on-a-mob.md)). A projectile has no owner, and a cart takes no name or data from its
item ([#2105](https://github.com/orewyn/orewyn/issues/2105)). Of the `entity_data` of a spawn egg, a mob runs the type, name, looks and `NoAI` only; the rest is
kept and saved with it. A blue egg hatches cold chicks and a brown one warm ones, shot or thrown.
A saddle goes on a pig or strider that is grown, a camel, a tamed horse, donkey or mule, and a
tamed nautilus. Horse armour goes on a tamed horse or zombie horse, a carpet on a tamed llama, a
harness on a grown happy ghast and nautilus armour on a tamed nautilus. As in vanilla, a wolf, and
any mob that wears a helmet or armour, takes from a dispenser only when its `CanPickUpLoot` is
set. A chest on a mule holds nothing yet, and donkeys, mules and llamas cannot be hurt yet, so
none drops it ([issue 1298](https://github.com/orewyn/orewyn/issues/1298)).
A shorn sheep grows its wool back when it [eats grass](ai.md#grazing). A shorn bogged stays
shorn. Shears take the poppy of a copper golem and the block of a sulfur cube, by hand or from a
dispenser. A player with an empty bucket takes a sulfur cube up with its block.
In a world whose mobs are a plugin's, its rules say what shears and a brush take from each
type ([ADR-3410](../adr/ADR-3410-the-mob-rules-say-what-shears-and-a-brush-take.md)).
A mob that the spawn cycle knows despawns like any other; the rest stay. A peaceful world keeps
the egg of a monster.

Bows, crossbows and dispensers shoot tipped and spectral arrows as vanilla does. A player whom a
tipped arrow hurts gets the effects of its potion for an eighth of their time, and one whom a
spectral arrow hurts glows for 10 seconds. A tipped arrow that sticks in a block for 30 seconds
becomes a plain one. Infinity keeps only plain arrows. Mobs take no effects from arrows yet.

Every behaviour of the vanilla data is built, and a test lists them. Cases: `tests/vanilla/transfer`.

## The wither

A player who sets the third skull, or a dispenser, builds the wither of three wither skeleton
skulls on a T of soul sand or soil, turned any way that vanilla's pattern is turned in. The blocks
go with vanilla's break effects and the wither appears. No wither is built in a peaceful world,
and a player builds nothing out of blocks that they may not change. Commands, pistons and plugins
that set the last block build nothing. The wither has no invulnerable start. The code is
`vanilla::blocks::families::wither`, behind `Builds` of the block providers, until
[fallow#309](https://github.com/orewyn/fallow/issues/309) takes it. Orewyn builds no golem: a
plugin does, with the claim `build` of the head
([ADR-1536](../adr/ADR-1536-plugins-alone-run-the-mobs.md)). A plugin that claims `build` of a head
is asked first and may build something else
([ADR-3055](../adr/ADR-3055-plugins-build-mobs-of-blocks.md)).

## The crafter

A signal at the block itself, not above it, makes a crafter craft 4 ticks later. It makes what its
nine slots hold, with the recipes of the crafting table, and takes one of each. The result and what
stays, such as buckets, go into the container that it faces, one item at a time, and what does not
fit is thrown out. It shows the craft for 6 ticks. Its comparator signal is the number of slots that
are filled or disabled. A hopper fills the enabled slots evenly. Its screen shows the switches, the
signal and the result. Cases: `tests/vanilla/transfer`.

## Entities

Players, mobs, item entities, experience orbs and falling blocks press plates and tripwires
([ADR-0280](../adr/ADR-0280-the-kernel-notes-which-entities-touch-a-block.md)), whether a plugin,
a spawn egg or the spawn cycle made the mob. A mob has the size of an adult of its type.
Spectators, bats and entities that do not tick press nothing.

## Rails

The engine also owns the rails, as `BaseRailBlock` and `RailState` do: a placed rail takes its
shape from the rails around it, climbs to one a block higher and turns its neighbours towards
itself; a signal switches a junction of three; powered and activator rails pass a signal along
eight rails of their own kind; a rail needs a rigid top below it, which a hopper has, and breaks
when it loses that block or the one that it climbs on. A detector rail is pressed by minecarts
only and looks again every 20 ticks. While pressed, its comparator signal is that of the first
chest or hopper minecart on it, and 0 without one. With `vanilla:redstone` off, a rail keeps the
straight shape of the way the player looked.

## Minecarts

`orewyn::kernel::minecart` runs the plain, chest, hopper, furnace, TNT, command block and spawner minecarts with vanilla's old
minecart physics ([ADR-0395](../adr/ADR-0395-minecarts.md),
[ADR-0396](../adr/ADR-0396-minecart-kinds.md)). Their items put them on a rail. A cart rides slopes
and curves, is sped up and braked by powered rails, presses detector rails, is pushed by players
and other carts, and stops a moving cart that runs into it. Carts are saved in their chunk, as
vanilla saves them.

Hits, arrows, tridents, explosions, fire and lava damage a cart, and enough damage breaks it into
its item unless `doEntityDrops` is off ([ADR-0421](../adr/ADR-0421-minecart-damage.md)). A hit or a
projectile of a player in creative takes it away without the item. A snowball, egg or ender pearl
only wobbles it. An explosion also pushes it. A wind burst
pushes it and does not harm it.

- A plain minecart shakes on a powered activator rail.
- A spawner minecart keeps the data of a monster spawner and spawns nothing by itself. A plugin
  reads and writes that data with `host:nbt`, decides when and what to spawn, and spawns in a
  visit of the block that the cart is in
  ([ADR-3642](../adr/ADR-3642-a-plugin-asks-for-a-call-with-the-blocks-of-a-world.md)). No item places
  one, and a broken one leaves a plain minecart.
- A chest minecart has 27 slots and a hopper minecart 5. A use opens the screen. A cart that
  breaks drops what it holds, also in creative, unless `doEntityDrops` is off. The fuller a cart
  is, the sooner it stops.
- A hopper minecart moves one item a tick from the container above it, or picks up items around
  it. A powered activator rail switches it off.
- Hoppers and droppers put into and take from a chest or hopper minecart where no block holds
  items.
- A furnace minecart burns coal and charcoal. A use with fuel makes it drive away from the player.
- A TNT minecart is lit by a powered activator rail and explodes four seconds later. It explodes
  at once when it falls three blocks or more, when it runs into a wall fast enough with speed left
  along the wall, and when a burning arrow hits it. Fire, lava, an explosion, and damage that
  would break it while it moves light it with a short, random fuse of at most 38 ticks. The faster it goes, the stronger the explosion, and
  a lit cart leaves rails and what they lie on. With `tnt_explodes` off it is not lit, and one that
  would explode stays, or goes without a trace if it was lit
  ([ADR-0416](../adr/ADR-0416-tnt-minecart.md)).

Rides are cases in `tests/vanilla/minecart`, recorded from vanilla like
the circuits. Sixteen cases match vanilla in position, speed and direction on every tick. Items that
move between carts and blocks are a case in `tests/vanilla/transfer`.

Not built: riding
([issue 635](https://github.com/orewyn/orewyn/issues/635)), the push of flowing water, lava,
cobweb and slime bounce on a cart, and plugin events for carts. A cart waits at the edge of the
loaded chunks, where vanilla's goes on into a chunk that does not tick. As in vanilla, nothing
limits how many carts stand in one place. A storage plugin and Polar worlds keep no carts, as they
keep no falling blocks.

## Engine and host

The engine holds only tables decoded from the block registry, so every hook takes `&self` and may
run inside another hook, as in vanilla. It owns no world. The host does two things.

It calls the hooks:

| Hook of `Redstone` | Vanilla | When |
|---|---|---|
| `placement_state`, `placed_by` | `getStateForPlacement`, `setPlacedBy` | a player or a plugin places a block |
| `placed` | `onPlace` | after each state change |
| `removed` | `affectNeighborsAfterRemoval` | the block changed, and the change sends neighbour updates or a piston moved it |
| `neighbor_changed` | `neighborChanged` | a neighbour update reaches the block |
| `tick` | `tick` | a scheduled tick is due and the block is still the same |
| `update_shape` | `updateShape` | a shape update reaches the block; air means destroy it |
| `indirect_shape_updates` | `updateIndirectNeighbourShapes` | before and after the shape updates of a change |
| `use_block` | `useWithoutItem` | a player uses the block |
| `entity_inside` | `entityInside` | an entity touches a plate, button, tripwire, detector rail or big dripleaf |
| `block_event` | `triggerEvent` | a queued block event of a piston, note block or bell runs |
| `attack` | `attack` | a survival player starts to break a block |
| `hit_bell` | `BellBlock.onHit` | a player clicks a bell |
| `openers_changed` | `ContainerOpenersCounter` | a player opens or closes a trapped chest |
| `tick_moving` | `PistonMovingBlockEntity.tick` | each tick of a moving block |
| `will_destroy` | `playerWillDestroy` | a player is about to break a block |

And it implements `Host`, whose method docs name the vanilla contract of each. The rules that the
engine relies on:

- `set_state` runs the hooks, then the updates, before it returns. A plugin gets this with
  `Level::in_order` ([ADR-3572](../adr/ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).
- Neighbour updates run depth first, in the order they were made, as vanilla's
  `CollectingNeighborUpdater` does. A chain stops after `max-chained-neighbor-updates`
  (1,000,000 by default, `worlds.max-chained-neighbor-updates`). The queue and the limit are the host's, shared with every other block
  behaviour: the engine has no update queue of its own.
- Scheduled ticks run in order of time, priority and scheduling. A second tick for the same
  position and block is ignored. The game time advances before the ticks run.
- `torch_toggles` and the comparator outputs live with the world, not in the engine
  ([ADR-0130](../adr/ADR-0130-redstone-state-belongs-to-the-region.md)).

`crates/orewyn/tests/it/vanilla/redstone/common/` is a complete host in memory. The host of a
running world is `vanilla::redstone::RedstoneLive` over the kernel's `BlockLevel`.

## Order

Vanilla notifies the seven positions around a dust whose power changed in the iteration order of
a Java `HashSet`. The engine computes that order from the positions
([ADR-0131](../adr/ADR-0131-dust-notifications-follow-the-java-set-order.md)). No order comes from a
Rust hash map.

## Quasi-connectivity

Doors read a second position, their other half. A piston is also powered by what would power the
block above it. Droppers and dispensers (pistons and minecarts milestone) will use `has_quasi_signal`.

## Note blocks, bells, copper bulbs and trapped chests

A note block takes its instrument from the head above it or else the block below, when it is
placed or one of the two changes; vanilla's ordinal of it is in the block report. It plays when it
gets power, is used or is hit, unless a block other than a head is right above it. A bell rings
when it gets power or is clicked on a side that it swings to. A copper bulb turns over on each new
signal, and comparators read 15 from a lit one. A trapped chest gives one signal for each player
who has it open, up to 15, and closes the screen of one who leaves its reach. The engine names a
sound ([`Noise`](../../crates/orewyn/src/vanilla/redstone/host.rs)); the running world turns it into
the effect ([ADR-0283](../adr/ADR-0283-the-engine-names-its-sounds.md)).

A projectile rings a bell as a click on the face and at the height that it met. Not built: explosions that ring a bell, the glow of raiders near a ringing bell, the
sound of a custom head on a note block, and the game events that sculk sensors hear.

## Lecterns

A lectern keeps one book and the page at which it lies open in its block entity (`Book` and `Page`,
as vanilla). Turning to another page powers it for 2 ticks, and it powers the block below it
strongly. A comparator reads 1 on the first page to 15 on the last, or 15 for a book of one page.
Its screen is a menu with the book alone: the kernel refuses every click on a slot, the edge sends
only the book, and the buttons turn pages or take the book. A lectern is not a container, so
hoppers and droppers leave the book. The case is
`crates/orewyn/tests/vanilla/redstone/cases/lectern_pages.json`; only the running world's test runs
it, because the engine's own test host has no block entities.

## Daylight detectors

A detector gives the sky light above it less the darkening of the hour and the weather. By day
the angle of the sun dims it towards morning and evening; a click by a player who may build
inverts it, to 15 less that sky light. As vanilla's block entity, it reads the sky every 20
ticks, in a dimension with sky light and in loaded chunks that a player keeps active
([ADR-0434](../adr/ADR-0434-the-kernel-clocks-daylight-detectors.md)). The case is in
`crates/orewyn/tests/vanilla/daylight/`.

## Big dripleaves

A leaf that an entity stands on turns unstable, then partial after 10 ticks and full after 10 more, when it has no collision. It comes back up 100 ticks later. A projectile tilts it all the way at once, and a redstone signal levels it and holds it level. A tick that already waits stays as it is, so a hit on an unstable leaf brings it back up with that tick. The entities that count are on the ground: players, mobs, items, experience orbs and minecarts. `"vanilla:redstone" = false` leaves every leaf level. The cases are in `crates/orewyn/tests/vanilla/dripleaf/`.

## Pistons

A piston checks its signal when a neighbour changes and queues a block event. The events run
after the scheduled ticks; clients get each event and move the arm themselves. The blocks that
move are `moving_piston` blocks with a `minecraft:piston` block entity, saved as vanilla saves it,
and arrive after two ticks. The block entity
that travels with a moved block, a chest's items or loot table, is never sent to clients. Slime and honey blocks stick as in vanilla, the two not to each
other, and a piston moves at most twelve blocks
([ADR-0282](../adr/ADR-0282-pistons-run-as-block-events-in-the-kernel.md)). A plugin that claims the piston moves blocks with the same moving blocks and block events
([ADR-0785](../adr/ADR-0785-plugins-move-blocks-over-ticks.md)), and asks before a move, so that
`orewyn:block/piston` names it too ([ADR-2548](../adr/ADR-2548-a-claimed-piston-asks-before-it-moves.md)). Water stays behind
when a waterlogged block is pushed. A block never moves into a chunk that is not loaded.

Moving blocks push mobs, loose items and experience orbs, slime throws them and honey carries them.
Not yet: other entities, the world border for entities, and breaking a moving block by hand.

## Active sections

A section that holds a loaded redstone block, and chains to a player's footprint through such
sections, is active. So a loaded circuit runs as a whole, also where no player is near
([ADR-0281](../adr/ADR-0281-circuit-sections-are-active.md)). The kernel ticks the blocks of a
world on one thread, so a circuit behaves the same with any number of workers.

## Circuit cases

A case in `crates/orewyn/tests/vanilla/redstone/cases` states the blocks, the inputs of each
tick, what to watch and how many ticks to run. The recordings are committed; no task records new ones. The tests in `tests/it/vanilla/redstone` run each case on an in-memory host and on the kernel's
block writer, and fail at the first tick and watch that differ. After a change to a case, record again.

The cases in `tests/vanilla/arrows` also shoot arrows and throw snowballs (`shoot`), and run only on the kernel's block writer.

## What is verified

53 circuits and 2 arrow cases match the vanilla server on every tick
([ADR-0129](../adr/ADR-0129-circuit-cases-are-data-and-vanilla-records-them.md)): dust (also across
a chunk section border), torches and burnout, repeater delay, lock and priority, comparator
compare, subtract and containers, latches, clocks, zero-tick pulses, doors, lamps, trapdoors,
gates, TNT, buttons, plates, tripwires (also disarmed and broken lines), targets, pistons (the limit of twelve, slime and honey branches, immovable and popped blocks, quasi-connectivity, short and zero-tick pulses, two flying machines), rails (shapes,
slopes, a switched junction, powered and activator reach, a detector under a cart), observers
(pulses from placed, replaced, broken and powered blocks, and two that face each other), note block
instruments and power, copper bulbs, a powered bell and lost support.

Not verified against vanilla:

- The `HashSet` order is checked by a unit test against a real Java run; no circuit depends on it.
- Using a repeater, comparator, door, trapdoor or gate by hand, and toggling a dust dot.
53 circuits and 2 arrow cases match the vanilla server on every tick
- The neighbour update limit, which the test host implements and no case reaches.

Not built in the engine: sculk sensor output, which is a plugin's: it hears through
[vibrations](worlds.md#vibrations). Not built either: the sound of water that a waterlogged
trapdoor schedules.

## Performance

`cargo bench -p orewyn --bench redstone`, on 4 shared cores, against the same circuits on
a full vanilla 26.4.1 server (measured once, with a program that is not committed). The Orewyn
figures include the test host and no kernel.

Lines of 15 dust with a lever and a lamp, switched on and off:

| Active components | Orewyn | Vanilla | Ratio |
|---|---|---|---|
| 100 | 0.40 ms | 2.97 ms | 7.4x |
| 1,000 | 5.5 ms | 27.9 ms | 5.1x |
| 10,000 | 66 ms | 311 ms | 4.7x |
| 100,000 | 0.5 to 1.0 s | not measured | |

Comparator clocks, two ticks:

| Active components | Orewyn | Vanilla | Ratio |
|---|---|---|---|
| 100 | 0.75 ms | 2.1 ms | 2.8x |
| 1,000 | 9.3 ms | 24 ms | 2.6x |
| 10,000 | 110 ms | 246 ms | 2.2x |
| 100,000 | 0.7 to 1.9 s | not measured | |

The cost per component grows from about 4 to 8 µs (lines) and 8 to 13 µs (clocks) between 100 and
100,000, which fits caches and the ordered maps of the test host. Most of the time goes into
block reads, so the store of the host decides the result.
