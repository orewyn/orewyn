# i0206. Mobs that walk move on vanilla:physics, steered as their AI steers them

Status: accepted

## Context

The [mob AI milestone](../milestones/mob-ai.md) asks for mobs that move as vanilla's living entities do ([issue 206](https://github.com/orewyn/orewyn/issues/206)). Goals and paths decide where a mob wants to go; physics says where it gets. Vanilla runs one `travel` for players and mobs, with differences in what feeds it.

## Decision

- `Physics::live` moves a body that is no player by one tick. What steers it is a `Drive`: the inputs, the speed, jumping and whether its AI can float, which is what a mob's controls set in vanilla before a tick. It holds until it is changed; without one the mob stands.
- `vanilla:physics` runs the code of the player with vanilla's differences for a mob: small speed is dropped axis by axis, the speed in the air is 0.02, a current pushes with its direction only, and a mob whose AI cannot float leaps 0.3 up in a fluid instead of swimming up.
- The kernel moves every mob of a type that walks through vanilla's shared `travel`, in the order of the entity IDs, after blocks and before tracking, where a player keeps its chunk active. A move or a push from a plugin is where the next tick starts.
- Types with their own movement (flying, swimming, lava walking, slow fall, slimes) stay where they are put until their mobs bring that movement.
- Proof: `cargo xtask movement-record` walks mob cases too (`tests/movement/living`), with a vanilla mob that has no goals, and the physics matches each tick to the last digit.

## Consequences

- Goals and pathfinding only have to produce a `Drive` and a yaw (`EntityOp::Drive`).
- `ponytail:` the tick runs on the tick thread and is in no replay; mobs do not push each other, take no fall damage and are adults. A table in the kernel holds their sizes, copied from the server jar.
