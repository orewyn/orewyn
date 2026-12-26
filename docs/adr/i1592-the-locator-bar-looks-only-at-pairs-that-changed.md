# i1592. The locator bar looks only at pairs that changed

Status: accepted

It replaces the cost of [i0416](i0416-waypoints-are-worked-out-each-tick.md). Its rules for what a client is told stay.

## Context

The tracking phase went through every pair of players in each tick, and rebuilt one map keyed by both players. With 200 players who stand still this took 6 ms of a 50 ms tick.

## Decision

The kernel keeps each player as the locator bar saw it in the last tick: world, position, what hides it, spectator, icon, and whether its world has the bar on. A pair is looked at when one of these changed for one of its two players, when a player joined or left, when the view distance changed, or when a plugin changed whom the receiver sees. It is also looked at while the target that was told does not stay: a chunk or a direction of a source whose chunk the receiver has in view. What each client was told is a table indexed by the places of the players.

The state is compared, and nothing hooks into the code that changes it.

## Alternatives

- **A flag that each change sets.** Movement, teleports, stances, equipment, abilities, game modes, game rules and visibility rules would all have to set it. A change that forgets it leaves a client with old data.
- **A table of the pairs that are on a bar only.** It is smaller when players are in many worlds. It costs a search for each pair.

## Consequences

Still players cost a comparison each. `show_waypoints` alone, median of 1,000 ticks on a 4-core cloud machine, players 1,024 blocks apart:

| Players | Before | After |
|---|---|---|
| 200 who stand still | 7,000 µs | 13 µs |
| 100 who each move once a tick | 1,520 µs | 164 µs |

`cargo bench -p orewyn --bench load` prints what the bar adds to a tick.

 A new input of what a client is told must go into the state that is compared, or the bar keeps old data. The table grows with the square of the players of the instance, 16 bytes a pair.
