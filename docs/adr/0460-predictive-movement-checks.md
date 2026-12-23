# 0460. The anti-cheat predicts each move and refuses the impossible ones

Status: accepted

## Context

The movement checks of [ADR 0151](0151-the-anticheat-as-sdk-plugins.md) are ceilings: a player may cover 5 blocks a tick, in any direction. Hovering, a slow climb through the air, a sprint that is a tenth too fast and a walk over water all pass. The owner asked for a predictive anti-cheat as part of the current one.

The vanilla client moves by fixed rules. From its position, its speed, the blocks around it and its keys there is one next position. The instance knows all of that but the keys, the pose at that moment, and what late packets hide. Two ways use this:

1. **Simulate**: try every combination of keys and accept a move that ends where one of them ends. It is exact, needs the physics of the game to the last digit, and costs a collision for each of dozens of combinations. A rule that is missing or a tick that is not sent makes a false flag.
2. **Bound**: work out how far the client can have gone at most on each axis, and accept everything inside. It costs one or two collisions, and what the instance does not know makes the bound wider, not wrong.

A plugin could not do either: it can read blocks, but not collide with them.

## Decision

- **Bound sideways, exact up and down.** Sideways the bound is the carried speed plus the strongest push of the eight key directions, on each axis from zero to that. A wall, a web, an item in use or an edge only slows a player, so none of them needs a rule. Up and down the speed in the air has no input, so there it has to match on both sides: that is what catches a hover. A jump, a step, a ladder, a fluid and a glide are further attempts, and the one that comes closest tells what the player did ([design](../design/anticheat.md#how-the-prediction-works)).
- **What the client claims is never trusted.** The ground comes from collision, not from the `on_ground` of the packet. A claimed wall only counts if one is there. Sprinting is always allowed, so it is not read.
- **Refuse at the source.** The plugin judges each `loam:player/move` in its decide handler and cancels it. The host then sets the client back to the last accepted position, so the cheat never moves the player.
- **An allowance for what is not modelled.** The distance past the prediction adds up, and each move that fits pays back a little. Only past `predict-allowance` (0.3 blocks) is a move refused. A cheat gets that much ahead once, then is set back.
- **Changed blocks and late clients.** A move that does not fit is judged again in the next tick, with the blocks of then: a client lands on a block that it placed before the instance has it. When the blocks under the last good move have changed since, the client may not have seen it yet, and a wrong height is forgiven for one round trip.
- **Two additions to the host**, both useful for more than this, and both callable from decide: `collide` in `host:blocks/read` (how far boxes get, with the physics of the world, at most 65536 swept blocks a call) and `stance` in `host:clients/read` (sneaking, sprinting, swimming, gliding). The numbers of the rules, such as the friction of ice, stay in the plugin.
- **The instance checks a glide as vanilla does**: `start gliding` counts only for a player who wears a glider that is not about to break. Otherwise any client could claim the physics of an elytra.
- **The prediction lives in plugin memory**, not in a component: it is needed while deciding, where a plugin writes no component. After a reload a player starts again from where it stands. The flags of the older checks stay in their component.
- **No prediction** for a player who may fly, in a world without `physics`, in a chunk that is not loaded, and for a move that starts in powder snow, a bubble column, scaffolding or a moving piston. The distance limit stays for the first two. It no longer applies to predicted players: late moves arrive together, and each of them fits.
- **The proof is the vanilla player.** `cargo xtask movement-record --accept-eula` walks a player through the courses in `crates/loam-server/tests/movement/cases` with the movement code of the vanilla server and commits where it was after each tick ([ADR 0133](0133-recorded-vanilla-results-as-test-data.md)). An integration test sends those moves to a real instance with an allowance of zero: not one may be refused. Others send cheats, and each has to be set back.
- Written from the rules of the game and public descriptions of the idea. No code of a GPL anti-cheat was read for it or copied.

## Consequences

- Flying, hovering, speed, high jumps, step, spider and walking on water are refused where they start, with no per-cheat threshold to tune.
- The checks follow a version of the game. A new version means recording the courses again; a rule that changed fails the test by name.
- A server-side push (knockback, an explosion, a speed effect, an attribute) will look like a cheat until the prediction knows of it. The host sends none today. Whoever adds one also tells the plugin, and records a course.
- Not caught: a client that sends more moves than time allows (timer), because the move event has no arrival time and the tick loop drops ticks under load; moving at full speed while sneaking or eating; hanging still inside a web or a fluid; and a client that sends nothing at all.
