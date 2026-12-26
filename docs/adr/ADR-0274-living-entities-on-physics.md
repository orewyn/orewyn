# ADR-0274. Mobs that walk move on vanilla:physics, steered as their AI steers them

## Context

Goals and paths decide where a mob wants to go; physics says where it gets. Vanilla runs one `travel` for players and mobs, with differences in what feeds it.

## Decision

- `Physics::live` moves a body that is no player by one tick. What steers it is a `Drive`: the inputs, the speed, jumping and whether its AI can float. It holds until it is changed; without one the mob stands.
- `vanilla:physics` runs the code of the player with vanilla's differences for a mob: small speed is dropped axis by axis, the speed in the air is 0.02, a current pushes with its direction only, and a mob whose AI cannot float leaps 0.3 up in a fluid instead of swimming up.
- The kernel moves every mob of a type that walks through vanilla's shared `travel`, in the order of the entity IDs, after blocks and before tracking, where a player keeps its chunk active. A move or a push from a plugin is where the next tick starts.
- A type with a movement of its own, such as flying or swimming, is not moved by that walking `travel`.

## Consequences

Goals and pathfinding only have to produce a `Drive` and a yaw (`EntityOp::Drive`). Mobs move on the tick thread.
