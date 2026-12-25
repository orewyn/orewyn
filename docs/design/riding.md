# Riding and boats

[ADR i1263](../adr/i1263-boats-and-riding.md) records the decisions.

## Riding

[`kernel::riding`](../../crates/orewyn/src/kernel/riding) keeps who sits on what: the riders of each vehicle in seat order, the first being the one who steers, and where each ridden vehicle is. It names no kind of vehicle, so that minecarts, horses and striders can use it. A vehicle moors itself each tick and takes its riders along.

A rider gets off with the sneak key, or is thrown off when the vehicle has been under water for 60 ticks. They are then put beside the vehicle, on the side they look to, or on top of it where there is no floor beside it or only water. A rider also leaves the seat when they die, leave, are teleported or become a spectator, or when the vehicle is gone, and is not moved for it.

Only players ride. Riders are not saved: a player who leaves a boat and joins again stands where they sat.

## Boats

[`kernel::boat`](../../crates/orewyn/src/kernel/boat) holds the boats and rafts of each world. As minecarts, they belong to their chunks: they are saved in the chunk's `entities` as vanilla writes them, with `Items` or `LootTable` for a chest boat, and structures and schematics carry them. The two share the fleet, the wobble of a hit and the container in [`kernel::vehicle`](../../crates/orewyn/src/kernel/vehicle).

A dispenser places one on the water in front of it ([redstone](redstone.md#droppers-and-dispensers)). A player places a boat on water or on a block within reach, gets in by using it, and opens a chest boat's chest by using it while sneaking, when its seats are taken, or with the inventory key while seated. Enough hits break a boat into its item, and a chest boat spills what it holds. The game rule `entity_drops` turns both off.

### Who moves a boat

The client of the rider who steers moves their boat, as in vanilla, and sends where it is. The kernel accepts the move unless it is more than 10 blocks from where the tick began, or the blocks do not allow it; then it puts the client's boat back. An empty boat floats, falls and slides in the kernel, with vanilla's order of operations.

## Not built

- Mobs ride nothing, nothing pushes a boat, and a boat has no leashes.
- Only blows of players hurt a boat: not arrows, explosions, fire or cactus.
- Bubble columns do not move or sink a boat, and hoppers do not reach a chest boat.
- A boat takes no fall damage and breaks no lily pads.
- Plugins do not see boats. A storage plugin and Polar worlds keep none.
