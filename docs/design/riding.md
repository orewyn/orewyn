# Riding and boats

[ADR-0500](../adr/ADR-0500-boats-and-riding.md) and [ADR-0521](../adr/ADR-0521-boats-among-others.md) record the decisions.

## Riding

[`kernel::riding`](../../crates/orewyn-kernel/src/riding) keeps who sits on what: the riders of each vehicle in seat order, the first being the one who steers, and where each ridden vehicle is. It names no kind of vehicle, so that minecarts, horses and striders can use it. A vehicle moors itself each tick and takes its riders along.

A rider gets off with the sneak key, or is thrown off when the vehicle has been under water for 60 ticks. A rider also leaves the seat when they die, leave, are teleported or become a spectator, or when the vehicle is gone, and is not moved for it.

## Seats

[`riding/points.rs`](../../crates/orewyn-kernel/src/riding/points.rs) says where the feet of a rider are, from vanilla's attachment points: the seat of the vehicle, less what lowers the rider. A player is lowered by 0.6, a zombie by 0.7, and most animals by nothing. A boat and a camel put the first of two riders ahead and the second behind, and an animal a little further ahead. A sitting camel seats its riders lower. A villager sits lower in a minecart, and a spider higher on a narrow vehicle. Entities that ride an entity are moved with it each tick ([ADR-3720](../adr/ADR-3720-riders-sit-and-get-off-where-vanilla-puts-them.md)).

## Getting off

A player or mob that gets off goes where vanilla's rule for the vehicle puts them ([`riding/spots.rs`](../../crates/orewyn-kernel/src/riding/spots.rs)). In a world without physics, that is on top of it.

| Vehicle | Where |
|---|---|
| Boat | Beside it, on the side the rider looks to, on a floor at its rim or one below. Not into water |
| Minecart | On one of the blocks around it, at its level, one above or one below |
| Horse, donkey, mule, llama, camel | To the side of the main hand, else the other, else where the mount is |
| Strider | On the side the rider looks to, not in lava |
| Other animals | On one of the blocks around it, by the way it faces |
| Everything else, also a happy ghast | On top of it |

A player takes the first of standing, sneaking and swimming that fits.

Players and mobs ride. A mob in a boat or minecart is saved with it, as vanilla's `Passengers`, and sits in it again when the chunk loads, also in a vanilla world ([ADR-3719](../adr/ADR-3719-riders-are-saved-with-their-vehicle.md)). One that the kernel does not run is kept beside the vehicle. ## Leaving while riding

A player who leaves takes the vehicle along, as in vanilla ([ADR-3938](../adr/ADR-3938-a-vehicle-leaves-with-its-only-player.md), [`riding/rejoin.rs`](../../crates/orewyn-kernel/src/riding/rejoin.rs)). The player file keeps it as vanilla's `RootVehicle`: the root vehicle with everything else that sits on it, and `Attach`, what the player sat on. The vehicle leaves the world and no chunk saves it. When the player joins, it comes back and the player gets on, ahead of any mob. A vanilla player file loads the same way.

The vehicle stays in the world, and the player is not seated again, when another player sits on it, when a plugin owns it, and when it is not a boat, a minecart or a mob. A vehicle that cannot be put back stays in the player file.

A mob that turns into another, by shears, by lightning or because the provider of its mobs says so, gives it its seat and its riders (`hand_over_rides`), as vanilla's `convertTo` does.

## Mounts of a plugin's mobs

The provider of a world's mobs says how each type is ridden: a `Mount` in its `MobType` ([ADR-0736](../adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md), [guide](../guides/sdk/mob-providers.md#mounts)). Each mob can have a speed, jump and health of its own, and a mount can be tamed by riding ([ADR-0750](../adr/ADR-0750-each-mob-has-the-attributes-that-its-provider-gives-it.md), [guide](../guides/sdk/mob-providers.md#taming-by-riding)). A player who holds the saddle item and uses a grown mob saddles it. A player with an empty hand, or with the item that steers it, gets on. The mob keeps the saddle and drops it when it dies.

The `Mount` also says what the mob wears in its body slot and how many columns of chest it takes, which `MobAttributes::strength` can set for one mob ([ADR-0754](../adr/ADR-0754-the-provider-of-mobs-says-what-a-mount-wears.md), [guide](../guides/sdk/mob-providers.md#gear-and-chests)). [`entities/outfit.rs`](../../crates/orewyn-kernel/src/entities/outfit.rs) puts them on by hand or from a dispenser. [`inventory/mount.rs`](../../crates/orewyn-kernel/src/inventory/mount.rs) is the screen: a slot for the saddle, one for the body and those of the chest. The mob keeps its gear and the contents of its chest and drops them when it dies.

The client of the rider who steers moves the mount, and the kernel does not move it then. It checks each move against the blocks and against the speed, jump and flight of the mount, and puts the client back when a move breaks them. The mind of the mob still runs: it is told who rides it and can throw them off.

The moves that the kernel accepts are also how a mount falls. A fall that hurts a mob hurts its riders too, each by its own safe distance ([ADR-2872](../adr/ADR-2872-a-fall-that-hurts-a-mount-hurts-its-riders.md)). A mount that flies has no falls.

A mount with `dashes` moves on ahead when its rider lets go of the jump key. The kernel then lets the move check take about 16 blocks more, scaled by the speed and the charge, shows the dash on the camel and allows the next one after 55 ticks ([`riding/dash.rs`](../../crates/orewyn-kernel/src/riding/dash.rs)). A camel sits down and gets up by the `sitting` of its looks, and while it sits, the move check takes no walk ([ADR-2874](../adr/ADR-2874-a-camel-sits-by-its-looks-and-dashes-by-its-mount.md)).

## Floating

With `allow-flight` off, a rider who steers a vehicle into the air and does not let it fall is sent away with `multiplayer.disconnect.flying`, as in vanilla. The kernel looks at each move that it accepts ([`flight.rs`](../../crates/orewyn-kernel/src/flight.rs)): the vehicle floats when the move does not fall and every block around and just below it is air. The right of the player to fly does not count. A mob may float for 80 ticks and a boat for 160, because the pull on a boat is half as strong, and a mob with a weaker `gravity` for longer. A mount that flies and a vehicle without gravity may stay. Only the rider who steers is counted, and the count ends when they stop steering.

## What plugins see

`ctx.riding(player)` reads what a player sits on: the ID of the vehicle's type, its UUID, its place and whether the player steers it. `orewyn:player/mount` and `orewyn:player/dismount` tell of getting on and off, with why (`sneak`, `submerged`, `thrown`, `teleport`, `vehicle-gone`, `death`, `spectator` or `world-change`); a player that leaves raises only `orewyn:player/leave`. `orewyn:player/vehicle-move` is one move that the client of the rider who steers sends, with the place the instance has the vehicle at, the client's place and rotation, whether it is on the ground, and its arrival. A cancel puts the client's vehicle back and nobody else sees the refused place; the driver's moves then count for nothing until the client is back there ([ADR-0569](../adr/ADR-0569-plugins-see-rides.md)). The checks of the instance itself run after the decisions, as for `orewyn:player/move`.

## Boats

[`kernel::boat`](../../crates/orewyn-kernel/src/boat) holds the boats and rafts of each world. As minecarts, they belong to their chunks: they are saved in the chunk's `entities` as vanilla writes them, with `Items` or `LootTable` for a chest boat, and structures and schematics carry them. The two share the fleet, the wobble of a hit and the container in [`kernel::vehicle`](../../crates/orewyn-kernel/src/vehicle).

A dispenser places one on the water in front of it ([redstone](redstone.md#droppers-and-dispensers)). A player places a boat on water or on a block within reach, gets in by using it, and opens a chest boat's chest by using it while sneaking, when its seats are taken, or with the inventory key while seated. Enough hits break a boat into its item, and a chest boat spills what it holds. The game rule `entity_drops` turns both off.

### What acts on a boat

- Blows of players, arrows, tridents, thrown things, fire charges, wind charges, explosions and lightning hit it, and so do fire, lava and cactus that its box reaches into. A shooter cannot hit the boat that they sit in.
- A player, a mob or another boat that touches it pushes it while nobody sits in it, and it pushes mobs away.
- A mob that is narrower than the boat and does not live in water gets into a free seat, unless a player steers or the boat is under water. A player who gets in after it takes the first seat.
- A lily pad that it reaches into breaks into its drops. A fall harms neither the boat nor its riders, as in vanilla ([ADR-2871](../adr/ADR-2871-boats-break-lily-pads-and-take-no-fall-damage.md)).
- A bubble column moves it after 60 ticks: down, which throws the riders off, or up.
- A hopper or hopper cart takes from and fills a chest boat that reaches into the block it reads or writes, when no block container or cart is there.
- A lead ties it to a player or a fence, a plugin also to a mob or a boat, and the leash pulls it while no player steers. A tie to a fence or a mob is saved as vanilla's `leash` ([ADR-3147](../adr/ADR-3147-mobs-and-boats-hold-leashes.md)). A plugin reads every leash, and gives one other lengths or stops the straight pull so that it can pull itself ([ADR-4088](../adr/ADR-4088-plugins-read-leashes-and-set-their-lengths.md)).
- Plugins hear of it as they do of entities: `orewyn:world/entity-spawned` and `entity-removed`, with its type, UUID and place.

### Who moves a boat

The client of the rider who steers moves their boat, as in vanilla, and sends where it is. The kernel accepts the move unless it is more than 10 blocks from where the tick began, or the blocks do not allow it; then it puts the client's boat back. A boat that no player steers floats, falls and slides in the kernel, with vanilla's order of operations.

## Not built

- A camel that sits down or gets up seats its riders as if it were already there.
- A vehicle that its rider holds in the air is not sent away, whatever `allow-flight` says ([#3718](https://github.com/orewyn/orewyn/issues/3718)).
- The move check of boats is tested with rides that a vanilla client made, that of mounts is not ([#3721](https://github.com/orewyn/orewyn/issues/3721)).
- A storage plugin and Polar worlds keep no boats.
